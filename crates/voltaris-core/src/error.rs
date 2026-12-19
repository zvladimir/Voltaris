//! Errors the core reports to the frontend: a code and named parameters, no text, so that the
//! frontend says them in the user's language (see `ui/src/errors.ts`).

use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;
use voltaris_engine::runs::SweepError;
use voltaris_model::ModelError;
use voltaris_project::ProjectError;

/// What went wrong. The parameters each code carries are listed next to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ErrorCode {
    // Edits of the model (`ModelError`).
    /// `id`
    UnknownBlock,
    /// `id`
    UnknownWire,
    /// `block`, `port`
    UnknownPort,
    /// `key`
    UnknownParam,
    /// `id`
    DuplicateId,
    BadDirection,
    SelfLoop,
    DuplicateWire,
    InvalidValue,
    InvalidCurves,
    /// `detail`: what the parser says
    BadFormula,
    /// `key`
    UnknownLimit,
    BadRange,
    /// `name`
    BadVariable,
    /// `id`
    UnknownScenario,
    BadComponent,
    BadProfile,
    /// `id`
    UnknownProfile,
    BadChart,
    /// `id`
    UnknownChart,
    BadTable,
    /// `id`
    UnknownTable,
    BadText,
    /// `id`
    UnknownText,
    BadPage,
    /// `id`
    UnknownPage,
    BadGroup,
    BadName,
    /// `id`
    UnknownGroup,
    /// `id`: the block is in a group already.
    BlockInGroup,
    /// `id`: the group has no blocks.
    EmptyGroup,
    BadGeometry,
    ResistanceFromGeometry,
    /// The model of a custom block is wrong (`detail`: what).
    BadCustom,
    NothingToUndo,
    NothingToRedo,

    // Project files (`ProjectError`).
    /// `detail`: the system's message
    FileIo,
    /// `detail`: where the file is broken
    FileParse,
    /// `version`, `supported`
    UnsupportedVersion,

    // Library components.
    /// `detail`: which rule the component breaks
    InvalidComponent,

    // Sweeps and timelines (`SweepError`).
    NoAxes,
    NoProfiles,
    /// `axis` (from 1)
    BadAxis,
    /// `axis` (from 1)
    DuplicateAxis,
    /// `max`
    TooManyCases,

    // Requests of the frontend.
    NoSuchScenario,
    NoSuchComponent,
    NoSuchRun,
    NotATimeline,
    NoFilePath,
    /// `count`: formulas that cannot be evaluated
    NetlistFormulas,
    /// `detail`: a bug or a crashed thread; not something the user did
    Internal,
}

/// An error with its parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct CoreError {
    pub code: ErrorCode,
    pub params: BTreeMap<String, String>,
}

impl CoreError {
    pub fn new(code: ErrorCode) -> Self {
        Self {
            code,
            params: BTreeMap::new(),
        }
    }

    pub fn with(mut self, key: &str, value: impl ToString) -> Self {
        self.params.insert(key.to_owned(), value.to_string());
        self
    }

    pub fn internal(detail: impl ToString) -> Self {
        Self::new(ErrorCode::Internal).with("detail", detail)
    }
}

/// For logs and tests; the frontend shows its own text.
impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.code)?;
        for (k, v) in &self.params {
            write!(f, " {k}={v}")?;
        }
        Ok(())
    }
}

impl std::error::Error for CoreError {}

impl From<ModelError> for CoreError {
    fn from(e: ModelError) -> Self {
        use ErrorCode as C;
        let id = |code, id: &voltaris_model::Uuid| Self::new(code).with("id", id);
        match &e {
            ModelError::UnknownBlock(i) => id(C::UnknownBlock, i),
            ModelError::UnknownWire(i) => id(C::UnknownWire, i),
            ModelError::UnknownPort(p) => Self::new(C::UnknownPort)
                .with("block", p.block)
                .with("port", &p.port),
            ModelError::UnknownParam(k) => Self::new(C::UnknownParam).with("key", k),
            ModelError::DuplicateId(i) => id(C::DuplicateId, i),
            ModelError::BadDirection => Self::new(C::BadDirection),
            ModelError::SelfLoop => Self::new(C::SelfLoop),
            ModelError::DuplicateWire => Self::new(C::DuplicateWire),
            ModelError::InvalidValue => Self::new(C::InvalidValue),
            ModelError::InvalidCurves => Self::new(C::InvalidCurves),
            ModelError::BadFormula(m) => Self::new(C::BadFormula).with("detail", m),
            ModelError::UnknownLimit(k) => Self::new(C::UnknownLimit).with("key", k),
            ModelError::BadRange => Self::new(C::BadRange),
            ModelError::BadVariable(n) => Self::new(C::BadVariable).with("name", n),
            ModelError::UnknownScenario(i) => id(C::UnknownScenario, i),
            ModelError::BadComponent => Self::new(C::BadComponent),
            ModelError::BadProfile => Self::new(C::BadProfile),
            ModelError::UnknownProfile(i) => id(C::UnknownProfile, i),
            ModelError::BadChart => Self::new(C::BadChart),
            ModelError::UnknownChart(i) => id(C::UnknownChart, i),
            ModelError::BadTable => Self::new(C::BadTable),
            ModelError::UnknownTable(i) => id(C::UnknownTable, i),
            ModelError::BadText => Self::new(C::BadText),
            ModelError::UnknownText(i) => id(C::UnknownText, i),
            ModelError::BadPage => Self::new(C::BadPage),
            ModelError::UnknownPage(i) => id(C::UnknownPage, i),
            ModelError::BadGroup => Self::new(C::BadGroup),
            ModelError::BadName => Self::new(C::BadName),
            ModelError::UnknownGroup(i) => id(C::UnknownGroup, i),
            ModelError::BlockInGroup(i) => id(C::BlockInGroup, i),
            ModelError::EmptyGroup(i) => id(C::EmptyGroup, i),
            ModelError::BadGeometry => Self::new(C::BadGeometry),
            ModelError::ResistanceFromGeometry => Self::new(C::ResistanceFromGeometry),
            ModelError::BadCustom(m) => Self::new(C::BadCustom).with("detail", m),
            ModelError::NothingToUndo => Self::new(C::NothingToUndo),
            ModelError::NothingToRedo => Self::new(C::NothingToRedo),
        }
    }
}

impl From<ProjectError> for CoreError {
    fn from(e: ProjectError) -> Self {
        match e {
            ProjectError::Io(e) => Self::new(ErrorCode::FileIo).with("detail", e),
            ProjectError::Parse(m) => Self::new(ErrorCode::FileParse).with("detail", m),
            ProjectError::UnsupportedVersion(v) => Self::new(ErrorCode::UnsupportedVersion)
                .with("version", v)
                .with("supported", voltaris_project::FORMAT_VERSION),
        }
    }
}

impl From<SweepError> for CoreError {
    fn from(e: SweepError) -> Self {
        match e {
            SweepError::NoAxes => Self::new(ErrorCode::NoAxes),
            SweepError::NoProfiles => Self::new(ErrorCode::NoProfiles),
            SweepError::BadRange(i) => Self::new(ErrorCode::BadAxis).with("axis", i + 1),
            SweepError::DuplicateAxis(i) => Self::new(ErrorCode::DuplicateAxis).with("axis", i + 1),
            SweepError::TooManyCases => {
                Self::new(ErrorCode::TooManyCases).with("max", voltaris_engine::runs::MAX_CASES)
            }
            SweepError::Model(e) => e.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_carry_a_code_and_named_parameters_but_no_text() {
        let id = voltaris_model::Uuid::nil();
        let e = CoreError::from(ModelError::UnknownBlock(id));
        assert_eq!(e.code, ErrorCode::UnknownBlock);
        assert_eq!(e.params["id"], id.to_string());
        let json = serde_json::to_value(&e).unwrap();
        assert_eq!(json["code"], "UnknownBlock");
        assert_eq!(json["params"]["id"], id.to_string());

        let e = CoreError::from(SweepError::BadRange(0));
        assert_eq!(
            (e.code, e.params["axis"].as_str()),
            (ErrorCode::BadAxis, "1")
        );
        let e = CoreError::from(SweepError::Model(ModelError::SelfLoop));
        assert_eq!(e.code, ErrorCode::SelfLoop);
    }
}
