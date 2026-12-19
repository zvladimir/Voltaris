//! The formulas of a custom block as circuit expressions.

use std::collections::BTreeMap;

use voltaris_model::{parse_formula_with, Block, CustomModel, Table};

use voltaris_solver::{call, max, min, num, v, Expr};

use crate::expr_from_formula;

/// Linear interpolation of `values` over `xs` at `x`; the end values hold outside the data
/// (`pwl` alone would extrapolate).
fn curve(x: Expr, xs: &[f64], values: &[f64]) -> Expr {
    if xs.len() == 1 {
        return num(values[0]);
    }
    let mut args = vec![min(max(x, num(xs[0])), num(xs[xs.len() - 1]))];
    for (a, b) in xs.iter().zip(values) {
        args.push(num(*a));
        args.push(num(*b));
    }
    call("pwl", args)
}

/// A table at `args`: a curve, or for a surface the curves along `ys` blended by "hat" weights
/// over `xs` (every weight lists its value at all `xs`, as `pwl` extrapolates its end segments).
fn lookup(table: &Table, mut args: Vec<Expr>) -> Expr {
    if table.ys.is_empty() {
        return curve(args.remove(0), &table.xs, &table.values);
    }
    let (y, x) = (args.remove(1), args.remove(0));
    let nx = table.xs.len();
    let column = |k: usize| -> Vec<f64> {
        (0..table.ys.len())
            .map(|j| table.values[j * nx + k])
            .collect()
    };
    if nx == 1 {
        return curve(y, &table.ys, &column(0));
    }
    let clamped = min(max(x, num(table.xs[0])), num(table.xs[nx - 1]));
    (0..nx)
        .map(|k| {
            let mut hat = vec![clamped.clone()];
            for (i, xi) in table.xs.iter().enumerate() {
                hat.push(num(*xi));
                hat.push(num(if i == k { 1.0 } else { 0.0 }));
            }
            curve(y.clone(), &table.ys, &column(k)) * call("pwl", hat)
        })
        .reduce(|a, b| a + b)
        .expect("a table has data")
}

/// Replaces the calls of tables by their interpolation.
fn expand(e: Expr, tables: &BTreeMap<String, Table>) -> Expr {
    let again = |x: Expr| expand(x, tables);
    match e {
        Expr::Neg(a) => Expr::Neg(Box::new(again(*a))),
        Expr::Bin(op, a, b) => Expr::Bin(op, Box::new(again(*a)), Box::new(again(*b))),
        Expr::Cond(c, a, b) => Expr::Cond(
            Box::new(again(*c)),
            Box::new(again(*a)),
            Box::new(again(*b)),
        ),
        Expr::Call(name, args) => {
            let args: Vec<Expr> = args.into_iter().map(again).collect();
            match tables.get(&name) {
                Some(t) => lookup(t, args),
                None => Expr::Call(name, args),
            }
        }
        other => other,
    }
}

/// The current into the block at every port that has a formula. `net` gives the net of a port.
/// A formula that does not read is left out (the model is checked when it is edited).
pub(crate) fn port_currents(
    block: &Block,
    model: &CustomModel,
    net: &dyn Fn(&str) -> Option<String>,
) -> BTreeMap<String, Expr> {
    let functions = model.functions();
    let mut known: BTreeMap<String, Expr> = block
        .params
        .iter()
        .map(|(k, x)| (k.clone(), num(*x)))
        .collect();
    for p in &block.ports {
        if let Some(n) = net(&p.name) {
            known.insert(voltaris_model::port_voltage_name(&p.name), v(n));
        }
    }
    let read = |text: &str, known: &BTreeMap<String, Expr>| -> Option<Expr> {
        let parsed = parse_formula_with(text, &functions).ok()?;
        let e = expr_from_formula(&parsed, &|n| known.get(n).cloned()).ok()?;
        Some(expand(e, &model.tables))
    };
    for d in &model.defs {
        let e = read(&d.formula, &known).unwrap_or(num(0.0));
        known.insert(d.name.clone(), e);
    }
    model
        .currents
        .iter()
        .filter_map(|(port, text)| Some((port.clone(), read(text, &known)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface() -> Table {
        Table {
            xs: vec![0.0, 10.0],
            ys: vec![0.0, 1.0],
            values: vec![1.0, 2.0, 3.0, 4.0],
        }
    }

    #[test]
    fn a_curve_holds_its_end_values() {
        let t = Table {
            xs: vec![1.0, 2.0],
            ys: vec![],
            values: vec![5.0, 7.0],
        };
        assert_eq!(
            lookup(&t, vec![v("a")]).to_string(),
            "pwl(min(max(v(a),1),2),1,5,2,7)"
        );
        let one = Table {
            xs: vec![1.0],
            ys: vec![],
            values: vec![9.0],
        };
        assert_eq!(lookup(&one, vec![v("a")]).to_string(), "9");
    }

    #[test]
    fn a_surface_blends_its_columns() {
        let text = lookup(&surface(), vec![v("x"), v("y")]).to_string();
        assert!(text.contains("pwl(min(max(v(x),0),10),0,1,10,0)"), "{text}");
        assert!(text.contains("pwl(min(max(v(y),0),1),0,2,1,4)"), "{text}");
    }
}
