//! Project serialization (RON), format versions, migrations.

use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use ron::ser::PrettyConfig;
use serde::{Deserialize, Serialize};
use voltaris_engine::runs::RunResult;
use voltaris_model::Project;

/// Version written to new files. Bump it together with a migration for the previous one.
pub const FORMAT_VERSION: u32 = 2;

/// Everything a project file holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Loaded {
    pub project: Project,
    pub runs: Vec<RunResult>,
    /// Blocks of a version 1 file that had a SPICE subcircuit: it is dropped, the block keeps
    /// its behavioural model. Names, in file order.
    pub dropped_models: Vec<String>,
}

/// Results come last, so that the schematic stays easy to diff and to read without them.
#[derive(Serialize)]
struct FileRef<'a> {
    format_version: u32,
    project: &'a Project,
    #[serde(skip_serializing_if = "<[RunResult]>::is_empty")]
    results: &'a [RunResult],
}

#[derive(Deserialize)]
struct File {
    #[allow(dead_code)]
    format_version: u32,
    project: Project,
    /// Optional: a project without results is valid.
    #[serde(default)]
    results: Vec<RunResult>,
}

/// Read first, so that a file from a newer version is reported as such
/// instead of failing on fields this build does not know.
#[derive(Deserialize)]
struct Header {
    format_version: u32,
}

/// What a version 1 file had that version 2 does not: only blocks with a subcircuit matter.
#[derive(Deserialize)]
struct LegacyFile {
    project: LegacyProject,
}

#[derive(Deserialize)]
struct LegacyProject {
    #[serde(default)]
    blocks: Vec<LegacyBlock>,
}

#[derive(Deserialize)]
struct LegacyBlock {
    #[serde(default)]
    name: String,
    #[serde(default)]
    detail: Option<ron::Value>,
}

#[derive(Debug)]
pub enum ProjectError {
    Io(io::Error),
    Parse(String),
    /// The file was written by a newer Voltaris.
    UnsupportedVersion(u32),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Parse(e) => write!(f, "invalid project file: {e}"),
            Self::UnsupportedVersion(v) => write!(
                f,
                "project format version {v} is newer than supported ({FORMAT_VERSION})"
            ),
        }
    }
}

impl std::error::Error for ProjectError {}

impl From<io::Error> for ProjectError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Serializes the project, with `runs` when non-empty.
pub fn to_string(project: &Project, runs: &[RunResult]) -> Result<String, ProjectError> {
    let file = FileRef {
        format_version: FORMAT_VERSION,
        project,
        results: runs,
    };
    let config = PrettyConfig::new().indentor("  ".to_owned());
    ron::ser::to_string_pretty(&file, config).map_err(|e| ProjectError::Parse(e.to_string()))
}

pub fn from_str(text: &str) -> Result<Loaded, ProjectError> {
    let header: Header = ron::from_str(text).map_err(|e| ProjectError::Parse(e.to_string()))?;
    let parse =
        |text: &str| ron::from_str::<File>(text).map_err(|e| ProjectError::Parse(e.to_string()));
    let (file, dropped_models) = match header.format_version {
        // Version 1 had SPICE subcircuits (`detail`); the fields are ignored when reading.
        1 => {
            let legacy: LegacyFile =
                ron::from_str(text).map_err(|e| ProjectError::Parse(e.to_string()))?;
            let dropped = legacy
                .project
                .blocks
                .into_iter()
                .filter(|b| b.detail.is_some())
                .map(|b| b.name)
                .collect();
            (parse(text)?, dropped)
        }
        FORMAT_VERSION => (parse(text)?, Vec::new()),
        v => return Err(ProjectError::UnsupportedVersion(v)),
    };
    let mut project = file.project;
    project.normalize();
    let mut runs = file.results;
    migrate_hashes(&project, &mut runs);
    Ok(Loaded {
        project,
        runs,
        dropped_models,
    })
}

/// The hash files written before 0.1 (FNV-1a over RON text, slow on big projects).
fn legacy_model_hash(project: &Project) -> String {
    let logic = (&project.blocks, &project.wires, &project.variables);
    let text = ron::ser::to_string(&logic).unwrap_or_default();
    voltaris_model::fnv1a_hex(text.as_bytes())
}

/// Runs saved with the legacy hash of the project (nominal or in one of its scenarios) get the
/// current hash of the same case, so that they do not look stale only because the hash changed.
fn migrate_hashes(project: &Project, runs: &mut [RunResult]) {
    if runs.is_empty() {
        return;
    }
    let cases = std::iter::once(project.clone())
        .chain(project.scenarios.iter().map(|s| project.with_scenario(s)));
    let renamed: std::collections::BTreeMap<String, String> = cases
        .map(|p| (legacy_model_hash(&p), p.calc_fingerprint()))
        .collect();
    for run in runs {
        if let Some(new) = renamed.get(&run.model_hash) {
            run.model_hash.clone_from(new);
        }
    }
}

/// Writes atomically: a unique temporary file next to the target, flushed to disk, then renamed.
pub fn save(project: &Project, runs: &[RunResult], path: &Path) -> Result<(), ProjectError> {
    use std::io::Write;
    let text = to_string(project, runs)?;
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(text.as_bytes())?;
    // A temporary file is private (mode 0600); an existing project keeps its own permissions.
    if let Ok(meta) = fs::metadata(path) {
        tmp.as_file().set_permissions(meta.permissions())?;
    }
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn load(path: &Path) -> Result<Loaded, ProjectError> {
    from_str(&fs::read_to_string(path)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voltaris_engine::runs::{CaseResult, CaseState};
    use voltaris_engine::{BlockResult, OpResult};
    use voltaris_model::{Block, BlockKind, Document, Op, PortRef, Pos, Uuid, Wire};

    fn sample() -> Project {
        let src = Block::new(BlockKind::Source, "Battery");
        let load = Block::new(BlockKind::Load, "MCU");
        let wire = Wire {
            id: Uuid::new_v4(),
            bend: None,
            from: PortRef {
                block: src.id,
                port: "out".into(),
            },
            to: PortRef {
                block: load.id,
                port: "in".into(),
            },
        };
        let mut doc = Document::default();
        doc.apply(Op::Batch {
            ops: vec![
                Op::AddBlock {
                    block: src,
                    pos: Pos { x: 1.5, y: -2.0 },
                },
                Op::AddBlock {
                    block: load,
                    pos: Pos { x: 300.0, y: 40.0 },
                },
                Op::Connect { wire },
            ],
        })
        .unwrap();
        doc.project().clone()
    }

    fn run_for(project: &Project) -> RunResult {
        let mut result = OpResult::default();
        result.blocks.insert(
            project.blocks[0].id,
            BlockResult {
                v_out: Some(11.9),
                i_out: Some(0.84),
                ..BlockResult::default()
            },
        );
        RunResult {
            id: Uuid::new_v4(),
            created: 1_700_000_000.5,
            engine: "ngspice".into(),
            model_hash: project.calc_fingerprint(),
            sweep: voltaris_engine::runs::Sweep::default(),
            times: Vec::new(),
            cases: vec![
                CaseResult {
                    values: vec![12.0],
                    state: CaseState::Done,
                    attempts: 1,
                    error: None,
                    result: Some(result),
                },
                CaseResult {
                    values: vec![13.0],
                    state: CaseState::Timeout,
                    attempts: 6,
                    error: Some(
                        voltaris_engine::runs::CaseError::new(
                            voltaris_engine::runs::CaseErrorCode::Hung,
                        )
                        .with("no heartbeat for 5 s"),
                    ),
                    result: None,
                },
            ],
        }
    }

    #[test]
    fn roundtrip() {
        let p = sample();
        let loaded = from_str(&to_string(&p, &[]).unwrap()).unwrap();
        assert_eq!(loaded.project, p);
        assert!(loaded.runs.is_empty());
    }

    #[test]
    fn partial_results_roundtrip_with_the_project() {
        let p = sample();
        let runs = vec![run_for(&p)];
        let text = to_string(&p, &runs).unwrap();
        // Results come after the schematic.
        assert!(text.find("project").unwrap() < text.find("results").unwrap());
        let loaded = from_str(&text).unwrap();
        assert_eq!(loaded.project, p);
        assert_eq!(loaded.runs, runs);
    }

    #[test]
    fn m3_data_roundtrips_and_old_files_still_load() {
        use voltaris_model::{Component, Pick, Range, Scenario, ScenarioPick, Variable};
        let mut p = sample();
        let id = p.blocks[0].id;
        p.blocks[0]
            .formulas
            .insert("voltage".into(), "vbat * 2".into());
        p.blocks[0].limits.insert("i_out_max".into(), 5.0);
        p.blocks[0].ranges.insert(
            "voltage".into(),
            Range {
                min: 10.0,
                max: 14.0,
            },
        );
        p.variables.push(Variable {
            name: "vbat".into(),
            value: 6.0,
            unit: "V".into(),
            formula: None,
        });
        p.scenarios.push(Scenario {
            profiles: Vec::new(),
            switches: Vec::new(),
            id: Uuid::new_v4(),
            name: "Low".into(),
            picks: vec![ScenarioPick {
                block: id,
                key: "voltage".into(),
                pick: Pick::Min,
            }],
        });
        let mut c = p.blocks[0].clone();
        c.name = "x".into();
        p.components.push(Component {
            id: "user.x".into(),
            version: 1,
            name: [("en".to_owned(), "X".to_owned())].into(),
            category: "Custom".into(),
            kind: c.kind,
            params: c.params.clone(),
            formulas: Default::default(),
            limits: Default::default(),
            limit_formulas: Default::default(),
            ranges: Default::default(),
            curves: Vec::new(),
            diode_points: Vec::new(),
            custom: None,
            ports: Vec::new(),
            geometry: None,
            datasheet: None,
            note: Some([("en".to_owned(), "n".to_owned())].into()),
        });
        // A chart widget with its position and curves.
        let chart = voltaris_model::ChartWidget {
            id: Uuid::new_v4(),
            title: "Rail".into(),
            source: voltaris_model::ChartSource::Transient,
            unit: voltaris_model::ChartUnit::V,
            series: vec![voltaris_model::ChartSeriesRef {
                block: Some(id),
                quantity: voltaris_model::Quantity::VOut,
            }],
            width: 360.0,
            height: 220.0,
        };
        p.layout.insert(chart.id, Pos { x: 10.0, y: 20.0 });
        p.charts.push(chart);
        let table = voltaris_model::TableWidget {
            id: Uuid::new_v4(),
            title: "Rails".into(),
            blocks: vec![id],
            system: true,
            columns: vec![
                voltaris_model::TableColumn::VIn,
                voltaris_model::TableColumn::Eta,
            ],
            width: 400.0,
            height: 200.0,
        };
        p.layout.insert(table.id, Pos { x: 30.0, y: 40.0 });
        p.tables.push(table);
        let note = voltaris_model::TextWidget {
            id: Uuid::new_v4(),
            text: "# Rail\n**{vbat}** and \"quotes\"".into(),
            font_size: 16.0,
            width: 240.0,
            height: 90.0,
        };
        p.layout.insert(note.id, Pos { x: 50.0, y: 60.0 });
        p.texts.push(note);
        let text = to_string(&p, &[]).unwrap();
        assert_eq!(from_str(&text).unwrap().project, p);

        // A file written before these fields existed has none of them.
        let old =
            "(format_version: 1, project: (name: \"Old\", blocks: [], wires: [], layout: {}))";
        let loaded = from_str(old).unwrap().project;
        assert_eq!(loaded.name, "Old");
        assert!(
            loaded.variables.is_empty()
                && loaded.scenarios.is_empty()
                && loaded.components.is_empty()
        );
    }

    #[test]
    fn a_version_1_file_loses_its_subcircuits_and_says_which() {
        let block = |name: &str, detail: &str| {
            format!(
                "(id: \"{}\", kind: Cable, name: \"{name}\", ports: [], params: {{}}, detail: {detail})",
                Uuid::new_v4()
            )
        };
        let text = format!(
            "(format_version: 1, project: (name: \"Old\", blocks: [{}, {}], wires: [], layout: {{}}))",
            block("Plain", "None"),
            block("Cable X", "Some((netlist: \".subckt c in out\\n.ends\"))"),
        );
        let loaded = from_str(&text).unwrap();
        assert_eq!(loaded.dropped_models, ["Cable X"]);
        assert_eq!(loaded.project.blocks.len(), 2);
        // Saved again, it is a version 2 file without the field.
        let saved = to_string(&loaded.project, &[]).unwrap();
        assert!(saved.contains("format_version: 2") && !saved.contains("detail"));
        assert!(from_str(&saved).unwrap().dropped_models.is_empty());
    }

    #[test]
    fn a_cable_size_roundtrips_and_files_without_one_still_load() {
        use voltaris_model::{CrossSection, Geometry, Material};
        let mut p = sample();
        let cable = Block::new(BlockKind::Cable, "Bus");
        let id = cable.id;
        p.apply(Op::AddBlock {
            block: cable,
            pos: Pos { x: 0.0, y: 0.0 },
        })
        .unwrap();
        let g = Geometry {
            shape: CrossSection::Rect,
            material: Material::Aluminium,
            length: 0.75,
            ..Geometry::default()
        };
        p.apply(Op::SetGeometry {
            id,
            geometry: Some(g.clone()),
        })
        .unwrap();
        let text = to_string(&p, &[]).unwrap();
        let loaded = from_str(&text).unwrap().project;
        let block = loaded.block(id).unwrap();
        assert_eq!(block.geometry.as_ref(), Some(&g));
        assert_eq!(block.params["resistance"], g.resistance());

        // Blocks without a size (and files from before sizes existed) stay without one.
        let none = to_string(&sample(), &[]).unwrap();
        assert!(from_str(&none)
            .unwrap()
            .project
            .blocks
            .iter()
            .all(|b| b.geometry.is_none()));
    }

    #[test]
    fn a_file_without_results_is_valid() {
        let p = sample();
        let text = to_string(&p, &[]).unwrap();
        assert!(!text.contains("results"));
        assert!(from_str(&text).is_ok());
    }

    #[test]
    fn output_is_stable() {
        let p = sample();
        let runs = vec![run_for(&p)];
        assert_eq!(to_string(&p, &runs).unwrap(), to_string(&p, &runs).unwrap());
    }

    #[test]
    fn model_hash_ignores_layout_but_not_parameters() {
        let p = sample();
        let h = p.calc_fingerprint();
        let mut moved = p.clone();
        moved.layout.values_mut().for_each(|pos| pos.x += 10.0);
        moved.name = "renamed".into();
        assert_eq!(moved.calc_fingerprint(), h);
        let mut changed = p.clone();
        changed.blocks[0].params.insert("voltage".into(), 24.0);
        assert_ne!(changed.calc_fingerprint(), h);
        let mut with_var = p.clone();
        with_var.variables.push(voltaris_model::Variable {
            name: "k".into(),
            value: 1.0,
            unit: String::new(),
            formula: None,
        });
        assert_ne!(with_var.calc_fingerprint(), h);
        assert_eq!(h.len(), 16);
    }

    #[test]
    fn runs_saved_with_the_legacy_hash_are_not_stale_after_loading() {
        let p = sample();
        let mut current = run_for(&p);
        let mut legacy = run_for(&p);
        legacy.model_hash = legacy_model_hash(&p);
        let mut other = run_for(&p);
        other.model_hash = "0123456789abcdef".into();
        current.id = Uuid::new_v4();
        let text = to_string(&p, &[current, legacy, other]).unwrap();
        let runs = from_str(&text).unwrap().runs;
        let hashes: Vec<&str> = runs.iter().map(|r| r.model_hash.as_str()).collect();
        let now = p.calc_fingerprint();
        assert_eq!(hashes, [now.as_str(), now.as_str(), "0123456789abcdef"]);
    }

    #[test]
    fn lists_in_a_file_are_put_in_order_on_loading() {
        let mut p = sample();
        p.blocks.reverse();
        let text = to_string(&p, &[]).unwrap();
        let loaded = from_str(&text).unwrap().project;
        assert!(loaded.blocks.windows(2).all(|w| w[0].id < w[1].id));
        // Lookups by id rely on that order.
        assert!(p.blocks.iter().all(|b| loaded.block(b.id).is_ok()));
    }

    #[test]
    fn rejects_newer_version() {
        let text = "(format_version: 99, project: (surprise: true))";
        assert!(matches!(
            from_str(text),
            Err(ProjectError::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn rejects_garbage() {
        assert!(matches!(from_str("not ron"), Err(ProjectError::Parse(_))));
    }

    #[test]
    fn save_and_load_through_a_file() {
        let dir = std::env::temp_dir().join(format!("voltaris-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.voltaris");
        let p = sample();
        let runs = vec![run_for(&p)];
        save(&p, &runs, &path).unwrap();
        let loaded = load(&path).unwrap();
        assert_eq!((loaded.project, loaded.runs), (p, runs));
        assert!(!dir.join("a.voltaris.tmp").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
