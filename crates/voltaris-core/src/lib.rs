//! The application core without a user interface: the open project, its history and file, the
//! calculations and their caches, behind one [`Core`] whose methods are what the frontend can
//! ask for. The Tauri app only forwards its commands here, so everything below can be tested
//! (and scripted) without a window.
//!
//! Methods that simulate (`calculate`, `compare_scenarios`, `run_transient`) block; callers run
//! them off the UI thread. They do not hold the session lock while ngspice runs, so editing goes
//! on meanwhile.

mod compare;
mod edit;
mod error;
mod reports;
mod session;
mod types;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};

use voltaris_analysis::{analyze, AnalysisConfig, FaultMode, Finding, FindingCode, Timeline};
use voltaris_engine::runs::{RunResult, Sweep};
use voltaris_engine::{engine, EngineKind, OpResult, RunControl, TranConfig};
use voltaris_jobs::Manager;
use voltaris_model::{
    is_reserved_name, is_valid_name, parse_formula, rename_vars, resolve, BlockKind, Component,
    ComponentRef, Document, LoadProfile, Op, Pos, Project, Scenario, ScenarioSwitch, Uuid,
    Variable,
};

pub use edit::{
    free_place, new_block_ops, rename_with_references, NewBlock, NewBlockOps, NewBlockSource,
};
pub use error::{CoreError, ErrorCode};
pub use reports::{write_export, BugReport, BUG_LOG_LINES};
use session::Session;
pub use types::*;

/// A timeline longer than this many calculations is refused.
const MAX_TIMELINE_SAMPLES: usize = 1_500;

/// The application core: one open project and the calculations around it.
pub struct Core {
    session: Mutex<Session>,
    jobs: Manager,
    /// Cancel handle of the transient simulation that is running, if any.
    transient: Mutex<Option<Arc<RunControl>>>,
}

/// Runs analysis rules on a result of `project` (formulas resolved first).
fn findings_for(project: &Project, result: &OpResult) -> Vec<Finding> {
    match resolve(project) {
        Ok(r) if !result.blocks.is_empty() => {
            analyze(&r.project, result, &AnalysisConfig::default())
        }
        _ => Vec::new(),
    }
}

/// Loads that the result says are taking power.
fn powered_loads(project: &Project, result: &OpResult) -> Vec<Uuid> {
    project
        .blocks
        .iter()
        .filter(|b| b.kind == BlockKind::Load)
        .filter(|b| {
            result.blocks.get(&b.id).is_some_and(|r| {
                !r.off && (r.p_in.unwrap_or(0.0).abs() > 1e-9 || r.i_in.unwrap_or(0.0).abs() > 1e-9)
            })
        })
        .map(|b| b.id)
        .collect()
}

/// Shortest wire distance of every block from a source; unreachable blocks are absent.
fn block_depths(project: &Project) -> BTreeMap<Uuid, usize> {
    let mut next: BTreeMap<Uuid, Vec<Uuid>> = BTreeMap::new();
    for w in &project.wires {
        let (from, to) = (w.from.block, w.to.block);
        if project
            .blocks
            .iter()
            .any(|b| b.id == from && b.is_enabled())
            && project.blocks.iter().any(|b| b.id == to && b.is_enabled())
        {
            next.entry(from).or_default().push(to);
        }
    }
    let mut depth = BTreeMap::new();
    let mut queue = VecDeque::new();
    for b in project
        .blocks
        .iter()
        .filter(|b| b.is_enabled() && b.gives_energy())
    {
        depth.insert(b.id, 0);
        queue.push_back(b.id);
    }
    while let Some(id) = queue.pop_front() {
        let d = depth[&id] + 1;
        for &to in next.get(&id).into_iter().flatten() {
            if let std::collections::btree_map::Entry::Vacant(e) = depth.entry(to) {
                e.insert(d);
                queue.push_back(to);
            }
        }
    }
    depth
}

/// Faults that are calculated one by one: enough to be useful, few enough to stay quick when
/// the reliability is recalculated with every automatic calculation.
const MAX_FAULT_RUNS: usize = 32;
/// How many fuses a fault may open before the cascade is called unstable.
const MAX_TRIPS: usize = 8;

impl Core {
    /// A core with an empty project; sweeps and timelines go to `jobs`.
    pub fn new(jobs: Manager) -> Self {
        Self {
            session: Mutex::default(),
            jobs,
            transient: Mutex::default(),
        }
    }

    fn lock(&self) -> Result<MutexGuard<'_, Session>> {
        self.session
            .lock()
            .map_err(|_| CoreError::internal("session lock poisoned"))
    }

    /// The whole state; the frontend starts over from it.
    pub fn state(&self) -> Result<DocUpdate> {
        Ok(self.lock()?.full(&self.jobs))
    }

    /// The whole state as it is now, without starting a new update. For readers that are not the
    /// window (the MCP server): [`Core::state`] would renumber the updates and the window would
    /// have to start over.
    pub fn snapshot(&self) -> Result<DocState> {
        Ok(self.lock()?.state(&self.jobs))
    }

    /// Reads the project as it is, without copying it and without computing the derived values:
    /// for readers that need a name or an id and nothing else.
    pub fn with_project<R>(&self, f: impl FnOnce(&Project) -> R) -> Result<R> {
        Ok(f(self.lock()?.doc.project()))
    }

    /// Whether there is something to undo and something to redo.
    pub fn history(&self) -> Result<(bool, bool)> {
        let s = self.lock()?;
        Ok((s.doc.can_undo(), s.doc.can_redo()))
    }

    /// The file the project is saved to, if it has one.
    pub fn path(&self) -> Result<Option<String>> {
        Ok(self.lock()?.path.as_ref().map(|p| p.display().to_string()))
    }

    /// What changed since the last update (for refreshing after a sweep event).
    pub fn changes(&self) -> Result<DocUpdate> {
        Ok(self.lock()?.update(&self.jobs))
    }

    /// Applies an edit as one undo step.
    pub fn apply_op(&self, op: Op) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        let layout_only = op.is_layout_only();
        let op = rename_with_references(s.doc.project(), op);
        let touched = s.doc.apply(op)?;
        if layout_only {
            s.pending.merge(touched);
            s.dirty = true;
        } else {
            s.edited(touched);
        }
        Ok(s.update(&self.jobs))
    }

    /// Renames a variable and points every formula that uses it (variables, block parameters,
    /// limits) at the new name, as one undo step.
    pub fn rename_variable(&self, from: &str, to: &str) -> Result<DocUpdate> {
        let to = to.trim();
        if from == to || !is_valid_name(to) || is_reserved_name(to) {
            return Err(voltaris_model::ModelError::BadVariable(to.into()).into());
        }
        let mut s = self.lock()?;
        let project = s.doc.project().clone();
        if project.variables.iter().any(|v| v.name == to) {
            return Err(voltaris_model::ModelError::BadVariable(to.into()).into());
        }
        let old = project
            .variables
            .iter()
            .find(|v| v.name == from)
            .cloned()
            .ok_or_else(|| voltaris_model::ModelError::BadVariable(from.to_owned()))?;

        let mut ops = Vec::new();
        let renamed = |text: &str| -> Option<String> {
            let expr = parse_formula(text).ok()?;
            rename_vars(&expr, from, to).map(|e| e.to_string())
        };
        // Formulas of the other variables and of the blocks follow the new name.
        for v in &project.variables {
            if v.name == from {
                continue;
            }
            if let Some(text) = &v.formula {
                if let Some(formula) = renamed(text) {
                    ops.push(Op::SetVariable {
                        name: v.name.clone(),
                        var: Some(Variable {
                            formula: Some(formula),
                            ..v.clone()
                        }),
                    });
                }
            }
        }
        for b in &project.blocks {
            for (key, text) in &b.formulas {
                if let Some(formula) = renamed(text) {
                    ops.push(Op::SetFormula {
                        id: b.id,
                        key: key.clone(),
                        formula: Some(formula),
                    });
                }
            }
            for (key, text) in &b.limit_formulas {
                if let Some(formula) = renamed(text) {
                    ops.push(Op::SetLimitFormula {
                        id: b.id,
                        key: key.clone(),
                        formula: Some(formula),
                    });
                }
            }
        }
        // Remove the old name, then add the new one (with its own formula rewritten).
        ops.push(Op::SetVariable {
            name: from.into(),
            var: None,
        });
        let mut var = old;
        var.name = to.into();
        if let Some(text) = &var.formula {
            if let Some(formula) = renamed(text) {
                var.formula = Some(formula);
            }
        }
        ops.push(Op::SetVariable {
            name: to.into(),
            var: Some(var),
        });

        let touched = s.doc.apply(Op::Batch { ops })?;
        s.edited(touched);
        Ok(s.update(&self.jobs))
    }

    /// The op that puts `blocks` into a new group (an empty `name` takes the next free "Group N")
    /// and the id of the group. Nothing is applied: the caller applies the op.
    pub fn plan_group(&self, blocks: &[Uuid], name: &str) -> Result<(Op, Uuid)> {
        let s = self.lock()?;
        Ok(voltaris_model::group_blocks(s.doc.project(), blocks, name)?)
    }

    /// The op for a clone of a group, with the new blocks (to select them). Not applied.
    pub fn plan_clone_group(&self, group: Uuid) -> Result<voltaris_model::CloneOps> {
        let s = self.lock()?;
        Ok(voltaris_model::clone_group(s.doc.project(), group)?)
    }

    /// The op that splits `wire` at a new junction block at `top_left` and joins the dragged
    /// port to it, if any. Not applied.
    pub fn plan_split_wire(
        &self,
        wire: Uuid,
        top_left: Pos,
        dragged: Option<voltaris_model::DraggedPort>,
    ) -> Result<Op> {
        let s = self.lock()?;
        Ok(voltaris_model::split_wire(
            s.doc.project(),
            wire,
            top_left,
            dragged.as_ref(),
        )?)
    }

    /// The op that takes a group apart. Not applied.
    pub fn plan_ungroup(&self, group: Uuid) -> Result<Op> {
        let s = self.lock()?;
        Ok(voltaris_model::ungroup(s.doc.project(), group)?)
    }

    /// The op that renames a group; an empty batch when the name does not change. Not applied.
    pub fn plan_rename_group(&self, group: Uuid, name: &str) -> Result<Op> {
        let s = self.lock()?;
        let op = voltaris_model::rename_group(s.doc.project(), group, name)?;
        Ok(op.unwrap_or(Op::Batch { ops: Vec::new() }))
    }

    /// Adds a block of `kind` with default ports and parameters at `pos`. The same path as
    /// [`Core::insert_block`]: one name rule, one undo step.
    pub fn add_block(&self, kind: BlockKind, pos: Pos) -> Result<DocUpdate> {
        self.insert_block(InsertBlock {
            source: BlockSource::Kind(kind),
            name: None,
            x: Some(pos.x),
            y: Some(pos.y),
            connect_from: None,
        })
        .map(|inserted| inserted.update)
    }

    pub fn undo(&self) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        let touched = s.doc.undo()?;
        s.edited(touched);
        Ok(s.update(&self.jobs))
    }

    pub fn redo(&self) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        let touched = s.doc.redo()?;
        s.edited(touched);
        Ok(s.update(&self.jobs))
    }

    pub fn new_project(&self) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        // Sweeps belong to the project being replaced.
        self.jobs.clear();
        s.restart(Document::default(), None, Vec::new());
        Ok(s.full(&self.jobs))
    }

    /// Opens a file. Next to the update comes the names of the blocks that lost their SPICE
    /// subcircuit in the file (a version 1 file); the caller tells the user.
    pub fn open_project(&self, path: PathBuf) -> Result<(DocUpdate, Vec<String>)> {
        let loaded = voltaris_project::load(&path)?;
        let dropped = loaded.dropped_models;
        let update = self.replace(loaded.project, Some(path), loaded.runs)?;
        Ok((update, dropped))
    }

    /// Opens a project that is not in a file (scripts, tests, benchmarks); saving asks for a path.
    pub fn load(&self, project: Project) -> Result<DocUpdate> {
        self.replace(project, None, Vec::new())
    }

    fn replace(
        &self,
        project: Project,
        path: Option<PathBuf>,
        runs: Vec<RunResult>,
    ) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        self.jobs.clear();
        s.restart(Document::new(project), path, runs);
        Ok(s.full(&self.jobs))
    }

    /// Saves to `path`, or to the current file when `path` is `None`. Sweep results are saved as
    /// they are right now: finished cases are included, unfinished ones keep their state.
    pub fn save_project(&self, path: Option<PathBuf>) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        let path = path
            .or_else(|| s.path.clone())
            .ok_or(CoreError::new(ErrorCode::NoFilePath))?;
        voltaris_project::save(s.doc.project(), &s.all_runs(&self.jobs), &path)?;
        s.path = Some(path);
        s.dirty = false;
        Ok(s.update(&self.jobs))
    }

    /// Writes a copy of the project to `path` as it is now, without making `path` the current
    /// file and without clearing the unsaved mark (used to keep a project with a bug report).
    pub fn save_copy(&self, path: &std::path::Path) -> Result<()> {
        let s = self.lock()?;
        voltaris_project::save(s.doc.project(), &s.all_runs(&self.jobs), path)?;
        Ok(())
    }

    /// Runs the static (`.op`) calculation of the current project in ngspice, in the active
    /// scenario, and analyses the result; a model calculated recently comes from the cache.
    ///
    /// Blocks while ngspice runs, without holding the session lock; if the model changed in the
    /// meantime the result is marked stale.
    pub fn calculate(&self) -> Result<DocUpdate> {
        let kind = self.engine()?;
        let (epoch, revision, hash, project) = {
            let mut s = self.lock()?;
            // A result of the other engine is another result for the same model.
            let hash = format!("{}:{}", kind.name(), s.derived().model_hash);
            if let Some((result, findings)) = s.cached_op(&hash) {
                let revision = s.revision;
                s.set_result(revision, result, findings);
                return Ok(s.update(&self.jobs));
            }
            (s.epoch, s.revision, hash, s.effective_project())
        };
        let result = engine(kind).op(&project, &RunControl::default());
        let findings = findings_for(&project, &result);
        let mut s = self.lock()?;
        if s.epoch != epoch {
            return Ok(s.update(&self.jobs));
        }
        if !result.is_incidental() {
            s.remember_op(hash, &result, &findings);
        }
        if s.result.as_ref().is_none_or(|(r, _, _)| *r <= revision) {
            s.set_result(revision, result, findings);
        }
        Ok(s.update(&self.jobs))
    }

    /// The SPICE netlist of the current project (active scenario applied), as sent to ngspice.
    pub fn netlist(&self) -> Result<String> {
        let project = self.lock()?.effective_project();
        voltaris_engine::netlist_text(&project)
            .map_err(|d| CoreError::new(ErrorCode::NetlistFormulas).with("count", d.len()))
    }

    /// Calculates the nominal case and every scenario, for side-by-side comparison. Blocks.
    pub fn compare_scenarios(&self) -> Result<Vec<ScenarioRow>> {
        let kind = self.engine()?;
        let project = self.lock()?.doc.project().clone();
        let cases = std::iter::once((None, project.clone())).chain(
            project
                .scenarios
                .iter()
                .map(|s| (Some(s.id), project.with_scenario(s))),
        );
        Ok(cases
            .map(|(scenario, p)| {
                let result = engine(kind).op(&p, &RunControl::default());
                let findings = findings_for(&p, &result);
                ScenarioRow {
                    scenario,
                    result,
                    findings,
                }
            })
            .collect())
    }

    /// The engine that calculates. A machine setting: it survives opening another project.
    pub fn engine(&self) -> Result<EngineKind> {
        Ok(self.lock()?.engine)
    }

    /// Minimal cut sets and injected faults of the current project (active scenario applied).
    ///
    /// For every fault that matters, the scheme is calculated again: a block failing open is
    /// switched off, a short is applied as in a scenario. At most [`MAX_FAULT_RUNS`] faults are
    /// calculated; the rest stay structural. Blocks while the engine runs.
    pub fn fault_analysis(&self, max_cut_size: usize) -> Result<FaultReport> {
        let start = std::time::Instant::now();
        let kind = self.engine()?;
        let project = self.lock()?.effective_project();
        let control = RunControl::default();
        let base = engine(kind).op(&project, &control);
        let base_findings = findings_for(&project, &base);
        let base_loads = powered_loads(&project, &base);
        // A fuse already over its limit in the base case is the base case's problem, not the
        // fault's: opening it here would analyse a different scheme.
        let base_over: BTreeSet<Uuid> = base_findings
            .iter()
            .filter(|f| {
                f.code == FindingCode::LimitExceeded && f.key.as_deref() == Some("i_in_max")
            })
            .filter_map(|f| f.block)
            .collect();
        let structural = voltaris_analysis::structural_faults(&project, max_cut_size);
        let mut truncated = structural.truncated;
        let mut faults = Vec::new();
        let mut runs = 0;
        for impact in structural.impacts {
            // An open block that cuts nothing is not worth a solver run; a short of a block
            // that carries nothing changes nothing either.
            let worth = match impact.mode {
                FaultMode::Open => !impact.lost_loads.is_empty(),
                FaultMode::Short => base.blocks.get(&impact.block).is_some_and(|r| {
                    !r.off
                        && (r.i_in.unwrap_or(0.0).abs() > 1e-9
                            || r.i_out.unwrap_or(0.0).abs() > 1e-9
                            || r.p_loss.unwrap_or(0.0).abs() > 1e-9)
                }),
            };
            if !worth {
                continue;
            }
            if runs >= MAX_FAULT_RUNS {
                truncated = true;
                break;
            }
            let scenario = Scenario {
                id: Uuid::new_v4(),
                name: String::new(),
                picks: Vec::new(),
                profiles: Vec::new(),
                switches: vec![ScenarioSwitch {
                    block: impact.block,
                    on: impact.mode == FaultMode::Short,
                    short: impact.mode == FaultMode::Short,
                }],
            };
            let mut faulted = project.with_scenario(&scenario);
            let mut result = engine(kind).op(&faulted, &control);
            runs += 1;
            let mut calculated = !result.is_incidental();
            let mut tripped = Vec::new();
            // A fuse over its current limit opens: the scheme is recalculated with the branch
            // behind it gone. This is the simple model, not a time-current selectivity check.
            if impact.mode == FaultMode::Short {
                for _ in 0..MAX_TRIPS {
                    if !calculated {
                        break;
                    }
                    let over: BTreeSet<Uuid> = findings_for(&faulted, &result)
                        .into_iter()
                        .filter(|f| {
                            f.code == FindingCode::LimitExceeded
                                && f.key.as_deref() == Some("i_in_max")
                        })
                        .filter_map(|f| f.block)
                        .filter(|id| !base_over.contains(id))
                        .filter(|id| {
                            faulted
                                .blocks
                                .iter()
                                .any(|b| b.id == *id && b.kind == BlockKind::Fuse && b.is_enabled())
                        })
                        .collect();
                    if over.is_empty() {
                        break;
                    }
                    // Selectivity: the furthest downstream fuse opens first; the upstream ones
                    // are checked again after the recalculation, when the fault is gone.
                    let depth = block_depths(&faulted);
                    let deepest = over
                        .iter()
                        .filter_map(|id| depth.get(id))
                        .max()
                        .copied()
                        .unwrap_or(0);
                    for id in over {
                        if depth.get(&id).copied().unwrap_or(0) != deepest {
                            continue;
                        }
                        if let Some(b) = faulted.blocks.iter_mut().find(|b| b.id == id) {
                            b.enabled = false;
                        }
                        tripped.push(id);
                    }
                    result = engine(kind).op(&faulted, &control);
                    calculated = !result.is_incidental();
                }
            }
            // The shorted load itself is expected to lose power when its fuse opens.
            let tapped = (impact.mode == FaultMode::Short
                && project
                    .blocks
                    .iter()
                    .any(|b| b.id == impact.block && b.kind == BlockKind::Load))
            .then_some(impact.block);
            let electrical_lost_loads = if calculated {
                let after = powered_loads(&faulted, &result);
                base_loads
                    .iter()
                    .copied()
                    .filter(|l| Some(*l) != tapped && !after.contains(l))
                    .collect()
            } else {
                Vec::new()
            };
            let new_findings = if calculated {
                findings_for(&faulted, &result)
                    .into_iter()
                    .filter(|f| {
                        matches!(f.code, FindingCode::LimitExceeded)
                            && !base_findings
                                .iter()
                                .any(|b| b.code == f.code && b.block == f.block && b.key == f.key)
                    })
                    .collect()
            } else {
                Vec::new()
            };
            faults.push(FaultCase {
                block: impact.block,
                mode: impact.mode,
                lost_loads: impact.lost_loads,
                calculated,
                electrical_lost_loads,
                tripped,
                new_findings,
            });
        }
        Ok(FaultReport {
            cut_sets: structural.cut_sets,
            faults,
            truncated,
            elapsed_ms: start.elapsed().as_secs_f64() * 1e3,
        })
    }

    /// Selects the engine for calculations and for sweeps started from now on. The shown result
    /// becomes out of date; results of the other engine stay in the cache.
    pub fn set_engine(&self, kind: EngineKind) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        s.engine = kind;
        s.revision += 1;
        Ok(s.update(&self.jobs))
    }

    /// Calculates the current project (active scenario) with both engines and lists where the
    /// block voltages and currents differ. Blocks while ngspice runs.
    pub fn compare_engines(&self) -> Result<EngineComparison> {
        let project = self.lock()?.effective_project();
        let control = RunControl::default();
        let timed = |kind| {
            let start = std::time::Instant::now();
            let result = engine(kind).op(&project, &control);
            (result, start.elapsed().as_secs_f64() * 1e3)
        };
        let (ng, ngspice_ms) = timed(EngineKind::Ngspice);
        let (own, voltaris_ms) = timed(EngineKind::Voltaris);
        let codes = |r: &OpResult| r.diagnostics.iter().map(|d| d.code).collect::<Vec<_>>();
        let (blocks, differences) = compare::differences(&project, &ng, &own);
        Ok(EngineComparison {
            blocks,
            differences,
            ngspice_codes: codes(&ng),
            voltaris_codes: codes(&own),
            ngspice_ms,
            voltaris_ms,
        })
    }

    /// The engines and whether each can calculate now.
    pub fn engines(&self) -> Vec<EngineInfo> {
        [EngineKind::Voltaris, EngineKind::Ngspice]
            .into_iter()
            .map(|kind| EngineInfo {
                kind,
                available: engine(kind).available(),
            })
            .collect()
    }

    /// Selects the scenario that calculations and sweeps use (`None`: nominal values).
    pub fn set_active_scenario(&self, id: Option<Uuid>) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        if id.is_some_and(|id| !s.doc.project().scenarios.iter().any(|sc| sc.id == id)) {
            return Err(CoreError::new(ErrorCode::NoSuchScenario));
        }
        s.active_scenario = id;
        // The calculation is out of date, but the file is not.
        s.revision += 1;
        Ok(s.update(&self.jobs))
    }

    /// Simulates the current project in time (`.tran`) in the active scenario. Blocks;
    /// [`Core::cancel_transient`] stops it, and a second run cancels the first.
    pub fn run_transient(&self, config: TranConfig) -> Result<TransientOutput> {
        let (kind, project, model_hash) = {
            let mut s = self.lock()?;
            (
                s.engine,
                s.effective_project(),
                s.derived().model_hash.clone(),
            )
        };
        let control = Arc::new(RunControl::default());
        if let Some(previous) = self
            .transient
            .lock()
            .map_err(|_| CoreError::internal("transient lock poisoned"))?
            .replace(Arc::clone(&control))
        {
            previous.cancel();
        }
        let result = engine(kind).tran(&project, &config, &control);
        let timeline = voltaris_analysis::transient_timeline(&result);
        let metrics = voltaris_analysis::metrics(&timeline);
        Ok(TransientOutput {
            timeline,
            metrics,
            diagnostics: result.diagnostics,
            elapsed_ms: result.elapsed_ms,
            model_hash,
        })
    }

    /// Stops the running transient simulation.
    pub fn cancel_transient(&self) -> Result<()> {
        if let Some(control) = self
            .transient
            .lock()
            .map_err(|_| CoreError::internal("transient lock poisoned"))?
            .as_ref()
        {
            control.cancel();
        }
        Ok(())
    }

    /// Built-in components and the project's own.
    pub fn library(&self) -> Result<Vec<LibraryEntry>> {
        let s = self.lock()?;
        let mine = s.doc.project().components.iter().map(|c| LibraryEntry {
            component: c.clone(),
            origin: Origin::Project,
        });
        let builtin = voltaris_library::builtin().iter().map(|c| LibraryEntry {
            component: c.clone(),
            origin: Origin::Builtin,
        });
        Ok(builtin.chain(mine).collect())
    }

    /// Adds a block made from a library component; with `connect_from`, also wires it to that
    /// block. The same path as [`Core::insert_block`], for one exact version of the component.
    pub fn add_component(
        &self,
        component: ComponentRef,
        pos: Pos,
        connect_from: Option<Uuid>,
    ) -> Result<DocUpdate> {
        self.insert_block(InsertBlock {
            source: BlockSource::Component {
                id: component.id,
                version: Some(component.version),
            },
            name: None,
            x: Some(pos.x),
            y: Some(pos.y),
            connect_from,
        })
        .map(|inserted| inserted.update)
    }

    /// The parameters (with units) and limits of the block kinds, for the window.
    pub fn vocabulary(&self) -> voltaris_model::Vocabulary {
        voltaris_model::vocabulary()
    }

    /// Where a new block or widget goes: right of `from` (or right of everything), a given `x` or
    /// `y` kept, moved down while the spot is taken. The one placement rule, also for the window.
    pub fn free_place(&self, from: Option<Uuid>, x: Option<f64>, y: Option<f64>) -> Result<Pos> {
        Ok(free_place(self.lock()?.doc.project(), from, x, y))
    }

    /// Adds a block, names it and wires it to `connect_from`, all in one step: one lock and one
    /// undo step. Without a place, the block goes next to `connect_from` or on a free spot.
    pub fn insert_block(&self, spec: InsertBlock) -> Result<Inserted> {
        let mut s = self.lock()?;
        let project = s.doc.project();
        let component;
        let source = match spec.source {
            BlockSource::Kind(kind) => NewBlockSource::Kind(kind),
            BlockSource::Component { id, version } => {
                component = match version {
                    Some(version) => {
                        voltaris_library::find(&project.components, &ComponentRef { id, version })
                    }
                    None => project
                        .components
                        .iter()
                        .chain(voltaris_library::builtin())
                        .filter(|c| c.id == id)
                        .max_by_key(|c| c.version),
                }
                .ok_or(CoreError::new(ErrorCode::NoSuchComponent))?;
                NewBlockSource::Component(component)
            }
        };
        let pos = match (spec.x, spec.y) {
            (Some(x), Some(y)) => Pos { x, y },
            (x, y) => free_place(project, spec.connect_from, x, y),
        };
        let new = new_block_ops(
            project,
            &NewBlock {
                source,
                name: spec.name.as_deref(),
                pos,
                connect_from: spec.connect_from,
            },
        );
        let touched = s.doc.apply(new.op)?;
        s.edited(touched);
        Ok(Inserted {
            update: s.update(&self.jobs),
            id: new.id,
            wired: new.wired,
        })
    }

    /// Saves a block's data as a component of the project (`names` needs an `en` entry).
    pub fn save_component(
        &self,
        block: Uuid,
        names: BTreeMap<String, String>,
        category: String,
    ) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        let b = s.doc.project().block(block)?.clone();
        let id = format!("user.{}", &Uuid::new_v4().simple().to_string()[..8]);
        let component = Component::from_block(&b, id, names, category);
        component
            .validate()
            .map_err(|e| CoreError::new(ErrorCode::InvalidComponent).with("detail", e))?;
        let touched = s.doc.apply(Op::SetComponent { component })?;
        s.edited(touched);
        Ok(s.update(&self.jobs))
    }

    /// Queues a parameter sweep; every point is simulated in its own worker process. Returns
    /// the id of the new run with the update, so callers need not guess which run is theirs.
    pub fn start_sweep(&self, sweep: Sweep) -> Result<(Uuid, DocUpdate)> {
        let mut s = self.lock()?;
        let project = s.effective_project();
        // The same hash the state reports, so that the new run is not shown as stale.
        let hash = s.derived().model_hash.clone();
        let id = self.jobs.start_batch(&project, s.engine, sweep, hash)?;
        s.dirty = true;
        Ok((id, s.update(&self.jobs)))
    }

    /// Queues a quasi-static timeline of the active scenario: one calculation per instant of the
    /// load profiles over `horizon` seconds (the suggested horizon when `None`).
    pub fn start_timeline(&self, horizon: Option<f64>) -> Result<(Uuid, DocUpdate)> {
        let mut s = self.lock()?;
        let project = s.effective_project();
        let horizon = horizon
            .or_else(|| project.suggested_horizon())
            .ok_or(CoreError::new(ErrorCode::NoProfiles))?;
        let hash = s.derived().model_hash.clone();
        let id =
            self.jobs
                .start_timeline(&project, s.engine, horizon, MAX_TIMELINE_SAMPLES, hash)?;
        s.dirty = true;
        Ok((id, s.update(&self.jobs)))
    }

    /// Full results of one sweep, including cases that are still running.
    pub fn run(&self, id: Uuid) -> Result<RunResult> {
        self.lock()?
            .run(&self.jobs, id)
            .ok_or(CoreError::new(ErrorCode::NoSuchRun))
    }

    /// Curves, energy and peaks of a timeline run (also while it is still running).
    pub fn timeline(&self, id: Uuid) -> Result<Timeline> {
        voltaris_analysis::timeline(&self.run(id)?).ok_or(CoreError::new(ErrorCode::NotATimeline))
    }

    /// Cancels the unfinished cases of a sweep; finished ones keep their results.
    pub fn cancel_run(&self, id: Uuid) -> Result<DocUpdate> {
        self.jobs.cancel_batch(id);
        self.changes()
    }

    pub fn delete_run(&self, id: Uuid) -> Result<DocUpdate> {
        let mut s = self.lock()?;
        s.remove_run(&self.jobs, id);
        s.dirty = true;
        Ok(s.update(&self.jobs))
    }

    /// Stops the workers; call when the application exits.
    pub fn shutdown(&self) {
        self.jobs.shutdown();
    }
}

/// The points of a profile over `[0, horizon]`, for drawing it while it is edited.
pub fn profile_waveform(profile: &LoadProfile, horizon: f64) -> Result<Vec<(f64, f64)>> {
    Ok(profile.waveform(horizon)?.points)
}
