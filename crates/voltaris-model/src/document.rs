//! A project with its undo/redo history.

use crate::{ModelError, Op, Project, Touched};

/// A project with its undo/redo history.
#[derive(Debug, Default)]
pub struct Document {
    project: Project,
    undo: Vec<Op>,
    redo: Vec<Op>,
}

impl Document {
    pub fn new(project: Project) -> Self {
        Self {
            project,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Applies a new edit; clears the redo stack. Returns what changed.
    pub fn apply(&mut self, op: Op) -> Result<Touched, ModelError> {
        let mut touched = Touched::default();
        op.touched(&mut touched);
        let inverse = self.project.apply_synced(op)?;
        inverse.touched(&mut touched);
        self.undo.push(inverse);
        self.redo.clear();
        Ok(touched)
    }

    /// Reverts the last edit. Returns what changed.
    pub fn undo(&mut self) -> Result<Touched, ModelError> {
        let op = self.undo.pop().ok_or(ModelError::NothingToUndo)?;
        let (inverse, touched) = self.replay(op, "undo");
        self.redo.push(inverse);
        Ok(touched)
    }

    /// Applies the last reverted edit again. Returns what changed.
    pub fn redo(&mut self) -> Result<Touched, ModelError> {
        let op = self.redo.pop().ok_or(ModelError::NothingToRedo)?;
        let (inverse, touched) = self.replay(op, "redo");
        self.undo.push(inverse);
        Ok(touched)
    }

    /// Applies a recorded op, which is valid for the state it was recorded against.
    fn replay(&mut self, op: Op, what: &str) -> (Op, Touched) {
        let mut touched = Touched::default();
        op.touched(&mut touched);
        let inverse = self
            .project
            .apply(op)
            .unwrap_or_else(|e| panic!("{what} op is valid for its state: {e}"));
        inverse.touched(&mut touched);
        (inverse, touched)
    }
}
