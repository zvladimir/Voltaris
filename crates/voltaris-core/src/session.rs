//! The open project with its history, file, calculation results and caches.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;

use voltaris_analysis::Finding;
use voltaris_engine::runs::{CaseError, CaseErrorCode, CaseState, RunInfo, RunResult};
use voltaris_engine::{EngineKind, OpResult};
use voltaris_jobs::Manager;
use voltaris_model::{resolve_values, Document, FormulaDiag, Project, Touched, Uuid};

use crate::{CalcResult, DocPatch, DocState, DocUpdate, Formulas};

/// Quick calculations kept per session.
pub(crate) const OP_CACHE: usize = 16;

/// The open project with its history, file path and unsaved-changes flag.
#[derive(Default)]
pub(crate) struct Session {
    pub doc: Document,
    pub path: Option<PathBuf>,
    pub dirty: bool,
    /// The engine that calculates; a machine setting, so opening another project keeps it.
    pub engine: EngineKind,
    /// Bumped on every model change; a result is stale when computed for an older revision.
    pub revision: u64,
    /// Bumped when the project is replaced (new / open); results never cross epochs.
    pub epoch: u64,
    /// The last quick calculation with its analysis findings.
    pub result: Option<(u64, OpResult, Vec<Finding>)>,
    /// Scenario the calculations run on; `None` is the nominal case. Not saved in the project.
    pub active_scenario: Option<Uuid>,
    /// Runs read from the project file. Runs of this session live in the job manager.
    pub loaded_runs: Vec<RunResult>,
    /// What `state` derives from the model, for the revision it was computed at. Edits that only
    /// change the layout keep the revision, so they reuse it.
    pub derived: Option<(u64, Derived)>,
    /// Recent quick calculations by model hash, newest last: undo, redo and switching scenarios
    /// back get their result without running ngspice again.
    pub op_cache: VecDeque<(String, OpResult, Vec<Finding>)>,
    /// Number of the last update sent to the frontend; kept when the project is replaced, so that
    /// an update still on its way from the previous project is recognised as old.
    pub seq: u32,
    /// What the model edits changed since the last update.
    pub pending: Touched,
    /// The quick calculation changed since the last update.
    pub result_changed: bool,
    /// Formula values or errors changed since the last update.
    pub formulas_changed: bool,
}

/// Values computed from the model (formulas on the project as edited; hash and horizon on the
/// project with the active scenario applied).
#[derive(Clone)]
pub(crate) struct Derived {
    pub formula_values: BTreeMap<Uuid, BTreeMap<String, f64>>,
    pub variable_values: BTreeMap<String, f64>,
    pub formula_errors: Vec<FormulaDiag>,
    pub model_hash: String,
    pub suggested_horizon: Option<f64>,
}

impl Session {
    /// The project with the active scenario applied: what calculations and sweeps work on.
    pub fn effective_project(&self) -> Project {
        let base = self.doc.project();
        self.active_scenario
            .and_then(|id| base.scenarios.iter().find(|s| s.id == id))
            .map_or_else(|| base.clone(), |s| base.with_scenario(s))
    }

    /// Runs `f` on the effective project; copies the project only when a scenario is active.
    pub fn with_effective<R>(&self, f: impl FnOnce(&Project) -> R) -> R {
        let base = self.doc.project();
        match self
            .active_scenario
            .and_then(|id| base.scenarios.iter().find(|s| s.id == id))
        {
            Some(s) => f(&base.with_scenario(s)),
            None => f(base),
        }
    }

    /// Records a model change.
    pub fn touch(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }

    /// Derived values for the current revision, computed when the model changed since last time.
    pub fn derived(&mut self) -> &Derived {
        if self
            .derived
            .as_ref()
            .is_none_or(|(rev, _)| *rev != self.revision)
        {
            let (formula_values, variable_values, formula_errors) =
                match resolve_values(self.doc.project()) {
                    Ok(values) => (values.parameters, values.variables, Vec::new()),
                    Err(errors) => (BTreeMap::new(), BTreeMap::new(), errors),
                };
            let (model_hash, suggested_horizon) =
                self.with_effective(|p| (p.calc_fingerprint(), p.suggested_horizon()));
            self.formulas_changed |= self.derived.as_ref().is_none_or(|(_, old)| {
                old.formula_values != formula_values
                    || old.variable_values != variable_values
                    || old.formula_errors != formula_errors
            });
            let derived = Derived {
                formula_values,
                variable_values,
                formula_errors,
                model_hash,
                suggested_horizon,
            };
            self.derived = Some((self.revision, derived));
        }
        &self.derived.as_ref().expect("just computed").1
    }

    pub fn cached_op(&self, hash: &str) -> Option<(OpResult, Vec<Finding>)> {
        self.op_cache
            .iter()
            .find(|(h, ..)| h == hash)
            .map(|(_, r, f)| (r.clone(), f.clone()))
    }

    pub fn remember_op(&mut self, hash: String, result: &OpResult, findings: &[Finding]) {
        self.op_cache.retain(|(h, ..)| *h != hash);
        if self.op_cache.len() == OP_CACHE {
            self.op_cache.pop_front();
        }
        self.op_cache
            .push_back((hash, result.clone(), findings.to_vec()));
    }

    /// Records what a model edit changed, for the next update.
    pub fn edited(&mut self, touched: Touched) {
        self.pending.merge(touched);
        self.touch();
    }

    /// Sets the quick calculation shown with the model at `revision`.
    pub fn set_result(&mut self, revision: u64, result: OpResult, findings: Vec<Finding>) {
        self.result = Some((revision, result, findings));
        self.result_changed = true;
    }

    /// Replaces the project (new / open): the epoch moves on and the update numbers go on, so that
    /// nothing computed for the old project is taken for the new one. `runs` are the ones read
    /// from the file; a run saved while cases were still pending has no way to finish, so those
    /// cases are marked cancelled.
    pub fn restart(&mut self, doc: Document, path: Option<PathBuf>, mut runs: Vec<RunResult>) {
        for case in runs.iter_mut().flat_map(|r| r.cases.iter_mut()) {
            if !case.state.is_finished() {
                case.state = CaseState::Cancelled;
                case.error = Some(CaseError::new(CaseErrorCode::Interrupted));
            }
        }
        *self = Session {
            doc,
            path,
            epoch: self.epoch + 1,
            seq: self.seq,
            loaded_runs: runs,
            ..Session::default()
        };
    }

    /// Every run of the project: the ones read from the file and the ones of this session.
    pub fn all_runs(&self, jobs: &Manager) -> Vec<RunResult> {
        let mut runs = self.loaded_runs.clone();
        runs.extend(jobs.runs());
        runs
    }

    /// One run in full, also while it is still running.
    pub fn run(&self, jobs: &Manager, id: Uuid) -> Option<RunResult> {
        jobs.run(id)
            .or_else(|| self.loaded_runs.iter().find(|r| r.id == id).cloned())
    }

    /// Forgets a run, whichever way it came.
    pub fn remove_run(&mut self, jobs: &Manager, id: Uuid) {
        jobs.remove_batch(id);
        self.loaded_runs.retain(|r| r.id != id);
    }

    /// The runs of the project, each marked stale when it was calculated for another model or by
    /// another engine than the current ones: the one rule of freshness for runs.
    fn runs(&self, jobs: &Manager, model_hash: &str) -> Vec<RunInfo> {
        let mut runs: Vec<RunInfo> = self.loaded_runs.iter().map(RunResult::info).collect();
        runs.extend(jobs.infos());
        for run in &mut runs {
            run.stale = run.model_hash != model_hash || run.engine != self.engine.name();
        }
        runs
    }

    fn result_stale(&self) -> bool {
        self.result
            .as_ref()
            .is_some_and(|(rev, _, _)| *rev != self.revision)
    }

    /// The quick calculation with its findings, as the frontend gets them.
    fn calc_result(&self) -> CalcResult {
        CalcResult {
            result: self.result.as_ref().map(|(_, r, _)| r.clone()),
            findings: self
                .result
                .as_ref()
                .map_or_else(Vec::new, |(_, _, f)| f.clone()),
        }
    }

    /// Starts the next update: its number, and nothing pending any more.
    fn next(&mut self) -> u32 {
        self.seq = self.seq.wrapping_add(1);
        self.pending = Touched::default();
        self.result_changed = false;
        self.formulas_changed = false;
        self.seq
    }

    /// The whole state, for a frontend that starts over (or a project just opened).
    pub fn full(&mut self, jobs: &Manager) -> DocUpdate {
        let mut state = self.state(jobs);
        state.seq = self.next();
        DocUpdate::Full(state)
    }

    /// What changed since the previous update.
    pub fn update(&mut self, jobs: &Manager) -> DocUpdate {
        let Derived {
            formula_values,
            variable_values,
            formula_errors,
            model_hash,
            suggested_horizon,
        } = self.derived().clone();
        let project = self.doc.project().patch(&self.pending);
        let result = self.result_changed.then(|| self.calc_result());
        let formulas = self.formulas_changed.then_some(Formulas {
            values: formula_values,
            variable_values,
            errors: formula_errors,
        });
        let base = self.seq;
        let patch = DocPatch {
            base,
            seq: 0,
            project,
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            path: self.path.as_ref().map(|p| p.display().to_string()),
            dirty: self.dirty,
            active_scenario: self.active_scenario,
            result_stale: self.result_stale(),
            runs: self.runs(jobs, &model_hash),
            model_hash,
            suggested_horizon,
            result,
            formulas,
        };
        DocUpdate::Patch(DocPatch {
            seq: self.next(),
            ..patch
        })
    }

    pub fn state(&mut self, jobs: &Manager) -> DocState {
        let calc = self.calc_result();
        let Derived {
            formula_values,
            variable_values,
            formula_errors,
            model_hash,
            suggested_horizon,
        } = self.derived().clone();
        let runs = self.runs(jobs, &model_hash);
        DocState {
            project: self.doc.project().clone(),
            can_undo: self.doc.can_undo(),
            can_redo: self.doc.can_redo(),
            path: self.path.as_ref().map(|p| p.display().to_string()),
            dirty: self.dirty,
            result: calc.result,
            findings: calc.findings,
            active_scenario: self.active_scenario,
            formula_values,
            variable_values,
            formula_errors,
            result_stale: self.result_stale(),
            runs,
            model_hash,
            suggested_horizon,
            seq: self.seq,
        }
    }
}

#[cfg(test)]
mod tests {
    use voltaris_model::{Block, BlockKind, Op, Pos};

    use super::*;

    #[test]
    fn derived_values_follow_the_revision_and_match_a_fresh_computation() {
        let mut s = Session::default();
        let src = Block::new(BlockKind::Source, "Battery");
        let id = src.id;
        s.doc
            .apply(Op::AddBlock {
                block: src,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .unwrap();
        s.touch();
        let fresh = |s: &Session| s.effective_project().calc_fingerprint();
        let first = s.derived().model_hash.clone();
        assert_eq!(first, fresh(&s));

        // A layout edit keeps the revision and the cached values.
        s.doc
            .apply(Op::MoveBlock {
                id,
                pos: Pos { x: 5.0, y: 5.0 },
            })
            .unwrap();
        assert!(s
            .derived
            .as_ref()
            .is_some_and(|(rev, _)| *rev == s.revision));

        // A model edit bumps the revision: the values are computed again.
        s.doc
            .apply(Op::SetParam {
                id,
                key: "voltage".into(),
                value: 24.0,
            })
            .unwrap();
        s.touch();
        let second = s.derived().model_hash.clone();
        assert_ne!(second, first);
        assert_eq!(second, fresh(&s));
    }

    /// The patch protocol keeps a frontend that applies every update equal to the whole state:
    /// a field that `update` forgets to send, or `DocState::apply` forgets to read, shows here.
    #[test]
    fn applying_the_updates_gives_the_whole_state() {
        let jobs = Manager::new(
            voltaris_jobs::Config::new(voltaris_jobs::WorkerSpec::new("unused")),
            |_| {},
        );
        let mut s = Session::default();
        let mut mirror = match s.full(&jobs) {
            DocUpdate::Full(state) => state,
            DocUpdate::Patch(_) => unreachable!("`full` is a whole state"),
        };
        let same = |mirror: &DocState, s: &mut Session| {
            let whole = s.state(&jobs);
            assert_eq!(
                serde_json::to_value(mirror).unwrap(),
                serde_json::to_value(&whole).unwrap()
            );
        };
        let block = Block::new(BlockKind::Source, "Battery");
        let id = block.id;
        for op in [
            Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            },
            Op::SetParam {
                id,
                key: "voltage".into(),
                value: 24.0,
            },
            Op::MoveBlock {
                id,
                pos: Pos { x: 5.0, y: 5.0 },
            },
        ] {
            let touched = s.doc.apply(op).unwrap();
            s.edited(touched);
            mirror.apply(s.update(&jobs)).unwrap();
            same(&mirror, &mut s);
        }
    }

    #[test]
    fn the_calculation_cache_keeps_the_newest_results() {
        let mut s = Session::default();
        let result = OpResult::default();
        for i in 0..OP_CACHE + 2 {
            s.remember_op(format!("{i}"), &result, &[]);
        }
        assert_eq!(s.op_cache.len(), OP_CACHE);
        assert!(s.cached_op("0").is_none() && s.cached_op("1").is_none());
        assert!(s.cached_op(&format!("{}", OP_CACHE + 1)).is_some());
        // Remembering a hash again moves it to the newest end instead of adding a copy.
        s.remember_op("2".into(), &result, &[]);
        assert_eq!(s.op_cache.len(), OP_CACHE);
        assert_eq!(s.op_cache.back().map(|(h, ..)| h.as_str()), Some("2"));
    }

    /// A run is stale when the model or the engine is not the one it was calculated with.
    #[test]
    fn a_run_is_stale_for_another_model_or_another_engine() {
        let jobs = Manager::new(
            voltaris_jobs::Config::new(voltaris_jobs::WorkerSpec::new("unused")),
            |_| {},
        );
        let mut s = Session::default();
        s.loaded_runs.push(RunResult {
            model_hash: "h".into(),
            ..run_with(CaseState::Done)
        });
        // "voltaris" is the engine of the run and the default one.
        assert!(!s.runs(&jobs, "h")[0].stale);
        assert!(s.runs(&jobs, "other")[0].stale, "another model");
        s.engine = EngineKind::Ngspice;
        assert!(s.runs(&jobs, "h")[0].stale, "another engine");
    }

    fn run_with(state: CaseState) -> RunResult {
        use voltaris_engine::runs::{CaseResult, Sweep};
        RunResult {
            id: Uuid::new_v4(),
            created: 0.0,
            engine: "voltaris".into(),
            model_hash: "h".into(),
            sweep: Sweep::default(),
            times: Vec::new(),
            cases: vec![CaseResult {
                values: vec![1.0],
                state,
                attempts: 0,
                error: None,
                result: None,
            }],
        }
    }

    #[test]
    fn a_restart_moves_the_epoch_on_and_settles_runs_that_cannot_finish() {
        let jobs = Manager::new(
            voltaris_jobs::Config::new(voltaris_jobs::WorkerSpec::new("unused")),
            |_| {},
        );
        let mut s = Session {
            epoch: 3,
            seq: 7,
            ..Session::default()
        };
        let pending = run_with(CaseState::Queued);
        let done = run_with(CaseState::Done);
        let (pending_id, done_id) = (pending.id, done.id);
        s.restart(Document::default(), None, vec![pending, done]);
        assert_eq!((s.epoch, s.seq), (4, 7));
        let pending = s.run(&jobs, pending_id).unwrap();
        assert_eq!(pending.cases[0].state, CaseState::Cancelled);
        assert!(pending.cases[0].error.is_some());
        assert_eq!(
            s.run(&jobs, done_id).unwrap().cases[0].state,
            CaseState::Done
        );
        assert_eq!(s.all_runs(&jobs).len(), 2);
        s.remove_run(&jobs, pending_id);
        assert!(s.run(&jobs, pending_id).is_none());
        assert_eq!(s.all_runs(&jobs).len(), 1);
    }
}
