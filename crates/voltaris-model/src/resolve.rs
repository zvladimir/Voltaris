//! Resolving formulas: every parameter with a formula gets a number, so that the rest of the
//! program (netlist, analysis) only sees plain parameters.
//!
//! Names in a formula are looked up in this order: parameters of the same block, then project
//! variables. `Block.param` refers to a parameter of another block (by block name).
//! A converter's `efficiency` formula may also use `Vin`, `Vout` and `Iout`; it depends on the
//! operating point, so it is not evaluated here but kept (with all other names replaced by
//! numbers) in `formulas["efficiency"]` for the SPICE translation.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use crate::formula::{self, EvalError, Expr};
use crate::{Block, BlockKind, Project, Uuid, Variable};

/// What is wrong with a formula. Reported as codes; the frontend translates them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum FormulaCode {
    Parse,
    /// A name or reference that does not exist (`detail`: the name).
    UnknownName,
    /// Two blocks share the referenced name.
    AmbiguousBlock,
    /// The formula depends on itself.
    Cycle,
    /// Division by zero, square root of a negative number, …
    Domain,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct FormulaDiag {
    /// The block, or `None` for a project variable (`key` is its name then).
    pub block: Option<Uuid>,
    pub key: String,
    pub code: FormulaCode,
    pub detail: Option<String>,
}

pub struct Resolved {
    /// The project with formulas applied.
    pub project: Project,
    /// Computed value of every parameter that has a static formula.
    pub values: BTreeMap<Uuid, BTreeMap<String, f64>>,
    /// Computed value of every project variable (a plain number when it has no formula).
    pub variables: BTreeMap<String, f64>,
}

/// What formulas resolve to, without the project copy.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedValues {
    pub parameters: BTreeMap<Uuid, BTreeMap<String, f64>>,
    pub variables: BTreeMap<String, f64>,
}

/// State of one `(block, parameter)` during resolution.
#[derive(Clone)]
enum Slot {
    Visiting,
    Value(f64),
    /// Depends on the operating point; has no single value.
    Dynamic(Expr),
    Failed,
}

struct Resolver<'a> {
    project: &'a Project,
    by_name: BTreeMap<&'a str, Vec<usize>>,
    memo: RefCell<BTreeMap<(Uuid, String), Slot>>,
    diags: RefCell<Vec<FormulaDiag>>,
}

impl Resolver<'_> {
    fn report(&self, block: Uuid, key: &str, code: FormulaCode, detail: Option<String>) {
        self.diags.borrow_mut().push(FormulaDiag {
            block: Some(block),
            key: key.into(),
            code,
            detail,
        });
    }

    /// Value of `key` on block `index`: its formula if it has one, else the number.
    fn param(&self, index: usize, key: &str) -> Result<f64, EvalError> {
        match self.slot(index, key) {
            Slot::Value(v) => Ok(v),
            Slot::Failed | Slot::Visiting => Err(EvalError::Failed),
            Slot::Dynamic(_) => Err(EvalError::Domain("depends on the operating point")),
        }
    }

    fn slot(&self, index: usize, key: &str) -> Slot {
        let block = &self.project.blocks[index];
        let memo_key = (block.id, key.to_owned());
        if let Some(slot) = self.memo.borrow().get(&memo_key) {
            return slot.clone();
        }
        let Some(text) = block
            .formulas
            .get(key)
            .or_else(|| block.limit_formulas.get(key))
        else {
            return Slot::Value(block.params.get(key).copied().unwrap_or(0.0));
        };
        self.memo
            .borrow_mut()
            .insert(memo_key.clone(), Slot::Visiting);
        let slot = self.evaluate(index, block, key, text);
        self.memo.borrow_mut().insert(memo_key, slot.clone());
        slot
    }

    fn evaluate(&self, index: usize, block: &Block, key: &str, text: &str) -> Slot {
        let expr = match formula::parse(text) {
            Ok(e) => e,
            Err(e) => {
                self.report(block.id, key, FormulaCode::Parse, Some(e.to_string()));
                return Slot::Failed;
            }
        };
        let dynamic = block.kind == BlockKind::Converter && key == "efficiency";
        let env = Ctx {
            r: self,
            index,
            key,
            block,
        };
        if dynamic {
            // Replace everything but Vin / Vout / Iout by numbers.
            let result = formula::substitute(&expr, &mut |e| match e {
                Expr::Var(n) if matches!(n.as_str(), "Vin" | "Vout" | "Iout") => Ok(None),
                Expr::Var(n) => formula::Env::var(&env, n).map(Some),
                Expr::Ref { block, param } => formula::Env::reference(&env, block, param).map(Some),
                _ => Ok(None),
            });
            return match result {
                Ok(e) => Slot::Dynamic(e),
                Err(e) => self.fail(block.id, key, &e),
            };
        }
        match formula::eval(&expr, &env) {
            Ok(v) => {
                if key == "count" && !crate::is_valid_count(v) {
                    self.report(
                        block.id,
                        key,
                        FormulaCode::Domain,
                        Some("count must be a whole number of at least 1".into()),
                    );
                    Slot::Failed
                } else {
                    Slot::Value(v)
                }
            }
            Err(e) => self.fail(block.id, key, &e),
        }
    }

    fn fail(&self, block: Uuid, key: &str, e: &EvalError) -> Slot {
        match e {
            EvalError::Failed => {}
            EvalError::UnknownVariable(n) => {
                self.report(block, key, FormulaCode::UnknownName, Some(n.clone()));
            }
            EvalError::UnknownReference { block: b, param } => {
                self.report(
                    block,
                    key,
                    FormulaCode::UnknownName,
                    Some(format!("{b}.{param}")),
                );
            }
            EvalError::Domain(m) => self.report(block, key, FormulaCode::Domain, Some((*m).into())),
        }
        Slot::Failed
    }
}

struct Ctx<'a, 'p> {
    r: &'a Resolver<'p>,
    index: usize,
    key: &'a str,
    block: &'a Block,
}

impl Ctx<'_, '_> {
    /// Marks a cycle: the parameter being resolved is needed by its own formula.
    fn visit(&self, index: usize, param: &str) -> Result<f64, EvalError> {
        let target = &self.r.project.blocks[index];
        let in_progress = matches!(
            self.r.memo.borrow().get(&(target.id, param.to_owned())),
            Some(Slot::Visiting)
        );
        if in_progress {
            // Report once, at the parameter where the loop closes.
            let closes = target.id == self.block.id && param == self.key;
            let (b, k) = if closes {
                (self.block.id, self.key)
            } else {
                (target.id, param)
            };
            let already = self
                .r
                .diags
                .borrow()
                .iter()
                .any(|d| d.code == FormulaCode::Cycle && d.block == Some(b) && d.key == k);
            if !already {
                self.r.report(b, k, FormulaCode::Cycle, None);
            }
            return Err(EvalError::Failed);
        }
        self.r.param(index, param)
    }
}

impl formula::Env for Ctx<'_, '_> {
    fn var(&self, name: &str) -> Result<f64, EvalError> {
        if self.block.params.contains_key(name) {
            return self.visit(self.index, name);
        }
        if let Some(v) = self.r.project.variables.iter().find(|v| v.name == name) {
            return Ok(v.value);
        }
        Err(EvalError::UnknownVariable(name.into()))
    }

    fn reference(&self, block: &str, param: &str) -> Result<f64, EvalError> {
        let unknown = || EvalError::UnknownReference {
            block: block.into(),
            param: param.into(),
        };
        let found = self.r.by_name.get(block).ok_or_else(unknown)?;
        let [index] = found.as_slice() else {
            self.r.report(
                self.block.id,
                self.key,
                FormulaCode::AmbiguousBlock,
                Some(block.into()),
            );
            return Err(EvalError::Failed);
        };
        if !self.r.project.blocks[*index].params.contains_key(param) {
            return Err(unknown());
        }
        self.visit(*index, param)
    }
}

/// State of one variable while its formula is resolved.
#[derive(Clone)]
enum VarSlot {
    Visiting,
    Value(f64),
    Failed,
}

/// Resolves the formulas of the project's variables, which may use each other by name.
struct VariableResolver<'a> {
    variables: &'a [Variable],
    memo: RefCell<BTreeMap<String, VarSlot>>,
    diags: RefCell<Vec<FormulaDiag>>,
}

impl VariableResolver<'_> {
    fn report(&self, name: &str, code: FormulaCode, detail: Option<String>) {
        self.diags.borrow_mut().push(FormulaDiag {
            block: None,
            key: name.into(),
            code,
            detail,
        });
    }

    fn slot(&self, name: &str) -> VarSlot {
        if let Some(slot) = self.memo.borrow().get(name) {
            return slot.clone();
        }
        let Some(var) = self.variables.iter().find(|v| v.name == name) else {
            return VarSlot::Failed;
        };
        let Some(text) = &var.formula else {
            return VarSlot::Value(var.value);
        };
        self.memo
            .borrow_mut()
            .insert(name.into(), VarSlot::Visiting);
        let slot = self.evaluate(name, text);
        self.memo.borrow_mut().insert(name.into(), slot.clone());
        slot
    }

    fn evaluate(&self, name: &str, text: &str) -> VarSlot {
        let expr = match formula::parse(text) {
            Ok(e) => e,
            Err(e) => {
                self.report(name, FormulaCode::Parse, Some(e.to_string()));
                return VarSlot::Failed;
            }
        };
        match formula::eval(
            &expr,
            &VarCtx {
                r: self,
                from: name,
            },
        ) {
            Ok(v) => VarSlot::Value(v),
            Err(e) => {
                match e {
                    EvalError::UnknownVariable(n) => {
                        self.report(name, FormulaCode::UnknownName, Some(n));
                    }
                    EvalError::UnknownReference { block, param } => {
                        self.report(
                            name,
                            FormulaCode::UnknownName,
                            Some(format!("{block}.{param}")),
                        );
                    }
                    EvalError::Domain(m) => {
                        self.report(name, FormulaCode::Domain, Some(m.into()));
                    }
                    EvalError::Failed => {}
                }
                VarSlot::Failed
            }
        }
    }
}

struct VarCtx<'a, 'b> {
    r: &'a VariableResolver<'b>,
    /// The variable whose formula is being evaluated, for the diagnostics.
    from: &'a str,
}

impl formula::Env for VarCtx<'_, '_> {
    fn var(&self, name: &str) -> Result<f64, EvalError> {
        if !self.r.variables.iter().any(|v| v.name == name) {
            return Err(EvalError::UnknownVariable(name.into()));
        }
        match self.r.slot(name) {
            VarSlot::Value(v) => Ok(v),
            VarSlot::Visiting => {
                self.r
                    .report(self.from, FormulaCode::Cycle, Some(name.into()));
                Err(EvalError::Failed)
            }
            VarSlot::Failed => Err(EvalError::Failed),
        }
    }

    fn reference(&self, block: &str, param: &str) -> Result<f64, EvalError> {
        Err(EvalError::UnknownReference {
            block: block.into(),
            param: param.into(),
        })
    }
}

/// The project with the variables' formulas resolved and removed, their values, and what was
/// wrong.
fn resolve_variables(project: &Project) -> (Project, BTreeMap<String, f64>, Vec<FormulaDiag>) {
    let r = VariableResolver {
        variables: &project.variables,
        memo: RefCell::new(BTreeMap::new()),
        diags: RefCell::new(Vec::new()),
    };
    let mut out = project.clone();
    let mut values = BTreeMap::new();
    for var in &mut out.variables {
        if let VarSlot::Value(v) = r.slot(&var.name) {
            var.value = v;
        }
        values.insert(var.name.clone(), var.value);
        var.formula = None;
    }
    let mut diags = r.diags.into_inner();
    let mut seen = std::collections::BTreeSet::new();
    diags.retain(|d| seen.insert((d.block, d.key.clone(), format!("{:?}", d.code))));
    diags.sort_by(|a, b| (a.block, &a.key).cmp(&(b.block, &b.key)));
    (out, values, diags)
}

/// Evaluates all formulas of the project. On success every parameter is a plain number;
/// otherwise the list of problems (each broken formula is reported once).
pub fn resolve(project: &Project) -> Result<Resolved, Vec<FormulaDiag>> {
    let (base, variable_values, mut variables) = resolve_variables(project);
    let mut out = base.clone();
    match evaluate(&base, Some(&mut out)) {
        Ok(values) if variables.is_empty() => Ok(Resolved {
            project: out,
            values,
            variables: variable_values,
        }),
        Ok(_) => Err(variables),
        Err(mut diags) => {
            variables.append(&mut diags);
            Err(variables)
        }
    }
}

/// The computed values of [`resolve`] without the resolved project, which saves a copy of it:
/// what the editor shows next to the formulas.
pub fn resolve_values(project: &Project) -> Result<ResolvedValues, Vec<FormulaDiag>> {
    let (base, variable_values, mut variables) = resolve_variables(project);
    match evaluate(&base, None) {
        Ok(parameters) if variables.is_empty() => Ok(ResolvedValues {
            parameters,
            variables: variable_values,
        }),
        Ok(_) => Err(variables),
        Err(mut diags) => {
            variables.append(&mut diags);
            Err(variables)
        }
    }
}

/// Evaluates every formula; with `out` (a copy of `project`) also writes the results into it.
fn evaluate(
    project: &Project,
    mut out: Option<&mut Project>,
) -> Result<BTreeMap<Uuid, BTreeMap<String, f64>>, Vec<FormulaDiag>> {
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (i, b) in project.blocks.iter().enumerate() {
        by_name.entry(b.name.as_str()).or_default().push(i);
    }
    let r = Resolver {
        project,
        by_name,
        memo: RefCell::new(BTreeMap::new()),
        diags: RefCell::new(Vec::new()),
    };

    let mut values: BTreeMap<Uuid, BTreeMap<String, f64>> = BTreeMap::new();
    for (i, block) in project.blocks.iter().enumerate() {
        // A plain count must be whole too; a formula one is checked when it is evaluated.
        if !block.formulas.contains_key("count") {
            if let Some(&count) = block.params.get("count") {
                if !crate::is_valid_count(count) {
                    r.report(
                        block.id,
                        "count",
                        FormulaCode::Domain,
                        Some("count must be a whole number of at least 1".into()),
                    );
                }
            }
        }
        let mut out_block = out.as_deref_mut().map(|o| &mut o.blocks[i]);
        if let Some(b) = out_block.as_deref_mut() {
            b.formulas.clear();
            b.limit_formulas.clear();
        }
        for key in block.formulas.keys() {
            match r.slot(i, key) {
                Slot::Value(v) => {
                    if let Some(b) = out_block.as_deref_mut() {
                        b.params.insert(key.clone(), v);
                    }
                    values.entry(block.id).or_default().insert(key.clone(), v);
                }
                Slot::Dynamic(expr) => {
                    if let Some(b) = out_block.as_deref_mut() {
                        b.formulas.insert(key.clone(), expr.to_string());
                    }
                }
                Slot::Failed | Slot::Visiting => {}
            }
        }
        for key in block.limit_formulas.keys() {
            match r.slot(i, key) {
                Slot::Value(v) => {
                    if let Some(b) = out_block.as_deref_mut() {
                        b.limits.insert(key.clone(), v);
                    }
                    values.entry(block.id).or_default().insert(key.clone(), v);
                }
                Slot::Dynamic(_) | Slot::Failed | Slot::Visiting => {}
            }
        }
    }

    let mut diags = r.diags.into_inner();
    if diags.is_empty() {
        Ok(values)
    } else {
        // Stable order, no duplicates.
        let mut seen = BTreeSet::new();
        diags.retain(|d| seen.insert((d.block, d.key.clone(), format!("{:?}", d.code))));
        diags.sort_by(|a, b| (a.block, &a.key).cmp(&(b.block, &b.key)));
        Err(diags)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Op, Pos, Variable};

    fn project_with(blocks: Vec<Block>) -> Project {
        let mut p = Project::default();
        for block in blocks {
            p.apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        }
        p
    }

    fn named(kind: BlockKind, name: &str, formulas: &[(&str, &str)]) -> Block {
        let mut b = Block::new(kind, name);
        for (k, f) in formulas {
            b.formulas.insert((*k).into(), (*f).into());
        }
        b
    }

    fn var(name: &str, value: f64) -> Variable {
        Variable {
            name: name.into(),
            value,
            unit: String::new(),
            formula: None,
        }
    }

    #[test]
    fn variables_own_params_and_references() {
        let mut buck = named(BlockKind::Converter, "Buck", &[("vout", "vbat / 2")]);
        buck.params.insert("efficiency".into(), 0.8);
        let load = named(
            BlockKind::Load,
            "MCU",
            &[("power", "Buck.vout * 0.2 + power_extra")],
        );
        let mut p = project_with(vec![buck, load]);
        p.variables = vec![var("power_extra", 0.5), var("vbat", 12.0)];
        let r = resolve(&p).unwrap();
        let by_name = |n: &str| r.project.blocks.iter().find(|b| b.name == n).unwrap();
        assert_eq!(by_name("Buck").params["vout"], 6.0);
        assert_eq!(by_name("MCU").params["power"], 6.0 * 0.2 + 0.5);
        assert!(by_name("MCU").formulas.is_empty());
        assert_eq!(r.values.len(), 2);
        // The original is untouched.
        assert_eq!(
            p.blocks
                .iter()
                .find(|b| b.name == "MCU")
                .unwrap()
                .formulas
                .len(),
            1
        );
    }

    #[test]
    fn own_parameters_shadow_variables() {
        let b = named(BlockKind::Source, "S", &[("resistance", "voltage / 120")]);
        let mut p = project_with(vec![b]);
        p.variables = vec![var("voltage", 1000.0)];
        let r = resolve(&p).unwrap();
        assert_eq!(r.project.blocks[0].params["resistance"], 12.0 / 120.0);
    }

    #[test]
    fn quoted_names_with_spaces() {
        let a = named(BlockKind::Converter, "Buck 1", &[]);
        let b = named(BlockKind::Load, "L", &[("power", "\"Buck 1\".vout * 2")]);
        let r = resolve(&project_with(vec![a, b])).unwrap();
        let l = r.project.blocks.iter().find(|b| b.name == "L").unwrap();
        assert_eq!(l.params["power"], 10.0);
    }

    #[test]
    fn reports_each_problem_once() {
        let a = named(BlockKind::Source, "A", &[("voltage", "nope * 2")]);
        let b = named(BlockKind::Load, "B", &[("power", "A.voltage + 1")]);
        let c = named(BlockKind::Cable, "C", &[("resistance", "1 +")]);
        let d = named(BlockKind::Oring, "D", &[("ron", "1 / 0")]);
        let e = named(BlockKind::Cable, "E", &[("resistance", "Ghost.x")]);
        let diags = resolve(&project_with(vec![a, b, c, d, e])).err().unwrap();
        let find = |code| diags.iter().filter(move |d| d.code == code).count();
        assert_eq!(find(FormulaCode::UnknownName), 2, "{diags:?}"); // A.voltage and E; B only follows A
        assert_eq!(find(FormulaCode::Parse), 1);
        assert_eq!(find(FormulaCode::Domain), 1);
        assert_eq!(diags.len(), 4);
    }

    #[test]
    fn cycles_are_detected() {
        let a = named(BlockKind::Cable, "A", &[("resistance", "B.resistance")]);
        let b = named(BlockKind::Cable, "B", &[("resistance", "A.resistance + 1")]);
        let s = named(BlockKind::Source, "S", &[("voltage", "voltage * 2")]);
        let diags = resolve(&project_with(vec![a, b, s])).err().unwrap();
        assert!(
            diags.iter().all(|d| d.code == FormulaCode::Cycle),
            "{diags:?}"
        );
        assert!(diags.iter().any(|d| d.key == "voltage"), "self reference");
        assert!(diags.iter().any(|d| d.key == "resistance"), "A <-> B");
    }

    #[test]
    fn ambiguous_block_names_are_reported() {
        let a = named(BlockKind::Cable, "Same", &[]);
        let b = named(BlockKind::Cable, "Same", &[]);
        let c = named(BlockKind::Load, "L", &[("power", "Same.resistance")]);
        let diags = resolve(&project_with(vec![a, b, c])).err().unwrap();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, FormulaCode::AmbiguousBlock);
    }

    #[test]
    fn converter_efficiency_with_operating_point_stays_a_formula() {
        let mut ldo = named(
            BlockKind::Converter,
            "LDO",
            &[("efficiency", "min(1, vout / Vin) * k")],
        );
        ldo.params.insert("vout".into(), 3.3);
        let mut p = project_with(vec![ldo]);
        p.variables = vec![var("k", 0.98)];
        let r = resolve(&p).unwrap();
        let b = &r.project.blocks[0];
        assert_eq!(b.formulas["efficiency"], "(min(1, (3.3 / Vin)) * 0.98)");
        assert!(r.values.is_empty());
    }

    #[test]
    fn dynamic_formula_with_unknown_name_fails() {
        let ldo = named(BlockKind::Converter, "LDO", &[("efficiency", "Vin * nope")]);
        let diags = resolve(&project_with(vec![ldo])).err().unwrap();
        assert_eq!(diags[0].code, FormulaCode::UnknownName);
    }

    #[test]
    fn a_fractional_count_is_reported() {
        // A file may hold a fraction; a formula may compute one.
        let mut plain = Block::new(BlockKind::Load, "L");
        plain.params.insert("count".into(), 2.5);
        let d = resolve(&project_with(vec![plain])).err().unwrap();
        assert_eq!(
            (d[0].key.as_str(), d[0].code),
            ("count", FormulaCode::Domain)
        );
        let mut computed = Block::new(BlockKind::Load, "L");
        computed.formulas.insert("count".into(), "1.5".into());
        let id = computed.id;
        let d = resolve(&project_with(vec![computed])).err().unwrap();
        assert_eq!(d[0].block, Some(id));
        assert_eq!(
            (d[0].key.as_str(), d[0].code),
            ("count", FormulaCode::Domain)
        );
    }

    #[test]
    fn a_project_without_formulas_resolves_to_itself() {
        let p = project_with(vec![Block::new(BlockKind::Source, "S")]);
        assert_eq!(resolve(&p).unwrap().project, p);
    }

    fn var_formula(name: &str, formula: &str) -> Variable {
        Variable {
            name: name.into(),
            value: 0.0,
            unit: String::new(),
            formula: Some(formula.into()),
        }
    }

    #[test]
    fn variable_formulas_see_each_other_in_any_order() {
        let mut p = project_with(vec![Block::new(BlockKind::Source, "S")]);
        // The dependent variable comes first: the order in the list does not matter.
        p.variables = vec![
            var_formula("cur_lim", "rlim * 10 / 1000.5"),
            var("rlim", 15.0),
        ];
        let r = resolve(&p).unwrap();
        let by = |n: &str| r.project.variables.iter().find(|v| v.name == n).unwrap();
        assert!((by("cur_lim").value - 15.0 * 10.0 / 1000.5).abs() < 1e-12);
        assert_eq!(by("rlim").value, 15.0);
        assert!(r.project.variables.iter().all(|v| v.formula.is_none()));
    }

    #[test]
    fn a_cycle_between_variables_is_reported_on_the_variable() {
        let mut p = project_with(vec![Block::new(BlockKind::Source, "S")]);
        p.variables = vec![var_formula("a", "b + 1"), var_formula("b", "a + 1")];
        let diags = resolve(&p).err().unwrap();
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].block, None);
        assert_eq!(diags[0].code, FormulaCode::Cycle);
    }

    #[test]
    fn a_limit_formula_resolves_and_replaces_the_number() {
        let mut b = Block::new(BlockKind::Converter, "C");
        b.limits.insert("i_out_max".into(), 1.0);
        b.limit_formulas
            .insert("i_out_max".into(), "rlim * 0.9".into());
        let mut p = project_with(vec![b]);
        p.variables = vec![var("rlim", 2.0)];
        let r = resolve(&p).unwrap();
        assert_eq!(r.project.blocks[0].limits["i_out_max"], 1.8);
        assert!(r.project.blocks[0].limit_formulas.is_empty());
        assert_eq!(r.values[&r.project.blocks[0].id]["i_out_max"], 1.8);
    }

    #[test]
    fn a_broken_limit_formula_is_reported_on_its_block() {
        let mut b = Block::new(BlockKind::Converter, "C");
        b.limit_formulas.insert("i_out_max".into(), "nope".into());
        let id = b.id;
        let diags = resolve(&project_with(vec![b])).err().unwrap();
        assert_eq!(diags[0].block, Some(id));
        assert_eq!(diags[0].key, "i_out_max");
        assert_eq!(diags[0].code, FormulaCode::UnknownName);
    }
}
