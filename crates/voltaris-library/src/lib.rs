//! Component library: the built-in components and finding a component. The rules a component
//! must keep are `Component::validate` in the model.
//!
//! The built-in components are JSON files embedded in the binary. User components live in the
//! project (`Project::components`), which keeps a project self-contained.

mod builtin_files;

use std::sync::OnceLock;

use voltaris_model::{Component, ComponentRef};

/// The built-in components, sorted by category order then name.
pub fn builtin() -> &'static [Component] {
    static LIB: OnceLock<Vec<Component>> = OnceLock::new();
    LIB.get_or_init(|| {
        let mut all: Vec<Component> = builtin_files::FILES
            .iter()
            .map(|text| serde_json::from_str(text).expect("built-in component is valid JSON"))
            .collect();
        all.sort_by(|a, b| {
            (category_rank(&a.category), &a.id).cmp(&(category_rank(&b.category), &b.id))
        });
        all
    })
}

fn category_rank(category: &str) -> usize {
    ["Sources", "Converters", "Loads", "Passive"]
        .iter()
        .position(|c| *c == category)
        .unwrap_or(usize::MAX)
}

/// A component by reference: the project's own first, then the built-in ones.
pub fn find<'a>(project_components: &'a [Component], r: &ComponentRef) -> Option<&'a Component> {
    project_components
        .iter()
        .chain(builtin())
        .find(|c| c.id == r.id && c.version == r.version)
}

#[cfg(test)]
mod tests;
