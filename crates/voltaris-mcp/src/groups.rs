//! Finds a group by id or name. The recipes (group, clone, ungroup, rename) live in the model.

use voltaris_model::{Group, Project, Uuid};

use crate::tools::ToolError;

/// The group a text means: an id or a name.
pub fn group<'a>(project: &'a Project, text: &str) -> Result<&'a Group, ToolError> {
    let text = text.trim();
    if let Ok(id) = Uuid::parse_str(text) {
        if let Some(g) = project.groups.iter().find(|g| g.id == id) {
            return Ok(g);
        }
    }
    let found: Vec<&Group> = project.groups.iter().filter(|g| g.name == text).collect();
    match found.as_slice() {
        [one] => Ok(one),
        [] => {
            let all: Vec<&str> = project.groups.iter().map(|g| g.name.as_str()).collect();
            Err(ToolError::new(format!(
                "no group named \"{text}\"; groups: {}",
                all.join(", ")
            )))
        }
        _ => Err(ToolError::new(format!(
            "several groups are named \"{text}\"; use an id"
        ))),
    }
}
