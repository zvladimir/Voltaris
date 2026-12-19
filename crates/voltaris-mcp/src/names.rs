//! Blocks and ports by name. An agent holds names well and UUIDs badly, so every tool takes a
//! name (or an id) and every answer says the name.

use std::collections::HashMap;

use serde_json::Value;
use voltaris_model::{Block, PortDirection, PortRef, Project, Uuid};

use crate::tools::ToolError;

/// The block a text means: an id, a name, or a name that differs only in case.
pub fn block<'a>(project: &'a Project, text: &str) -> Result<&'a Block, ToolError> {
    let text = text.trim();
    if let Ok(id) = Uuid::parse_str(text) {
        return project
            .block(id)
            .map_err(|_| ToolError::new(format!("no block with the id {text}")));
    }
    let by = |same: fn(&str, &str) -> bool| -> Vec<&Block> {
        project
            .blocks
            .iter()
            .filter(|b| same(&b.name, text))
            .collect()
    };
    for found in [by(|a, b| a == b), by(|a, b| a.eq_ignore_ascii_case(b))] {
        match found.as_slice() {
            [] => {}
            [one] => return Ok(one),
            many => {
                let ids: Vec<String> = many.iter().map(|b| b.id.to_string()).collect();
                return Err(ToolError::new(format!(
                    "{} blocks are named \"{text}\"; use an id: {}",
                    many.len(),
                    ids.join(", ")
                )));
            }
        }
    }
    let names: Vec<&str> = project.blocks.iter().map(|b| b.name.as_str()).collect();
    Err(ToolError::new(format!(
        "no block named \"{text}\"; blocks: {}",
        names.join(", ")
    )))
}

/// A port from `"Block.port"`, or `"Block"` alone when the block has one port of the wanted
/// direction.
pub fn port(project: &Project, text: &str, want: PortDirection) -> Result<PortRef, ToolError> {
    // The block name may contain dots; the port is what follows the last one, if it is a port.
    let (block_text, port_text) = match text.rsplit_once('.') {
        Some((b, p))
            if block(project, b).is_ok_and(|blk| blk.ports.iter().any(|q| q.name == p)) =>
        {
            (b, Some(p))
        }
        _ => (text, None),
    };
    let blk = block(project, block_text)?;
    let name = match port_text {
        Some(p) => p.to_owned(),
        None => {
            let ports: Vec<&str> = blk
                .ports
                .iter()
                .filter(|p| p.direction == want)
                .map(|p| p.name.as_str())
                .collect();
            match ports.as_slice() {
                [one] => (*one).to_owned(),
                [] => {
                    return Err(ToolError::new(format!(
                        "block \"{}\" has no {want:?} port",
                        blk.name
                    )))
                }
                many => {
                    return Err(ToolError::new(format!(
                        "block \"{}\" has several {want:?} ports ({}); write Block.port",
                        blk.name,
                        many.join(", ")
                    )))
                }
            }
        }
    };
    Ok(PortRef {
        block: blk.id,
        port: name,
    })
}

/// `"Block.port"` for a port reference.
pub fn port_text(project: &Project, r: &PortRef) -> String {
    let name = project.block(r.block).map_or("?", |b| b.name.as_str());
    format!("{name}.{}", r.port)
}

/// Names of the blocks by id, as text.
pub fn name_map(project: &Project) -> HashMap<String, String> {
    project
        .blocks
        .iter()
        .map(|b| (b.id.to_string(), b.name.clone()))
        .collect()
}

/// Makes a serialized answer readable: an object keyed by block ids is keyed by names, and a
/// `"block": "<id>"` gets a `"block_name"` next to it.
pub fn annotate(value: &mut Value, names: &HashMap<String, String>) {
    match value {
        Value::Object(map) => {
            let keyed = !map.is_empty() && map.keys().all(|k| names.contains_key(k));
            if keyed {
                let old = std::mem::take(map);
                for (k, v) in old {
                    map.insert(names[&k].clone(), v);
                }
            }
            if let Some(name) = map
                .get("block")
                .and_then(Value::as_str)
                .and_then(|id| names.get(id))
                .cloned()
            {
                map.insert("block_name".into(), Value::String(name));
            }
            for v in map.values_mut() {
                annotate(v, names);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| annotate(v, names)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use voltaris_model::BlockKind;

    use super::*;

    fn project() -> Project {
        let mut p = Project::default();
        p.blocks.push(Block::new(BlockKind::Source, "Battery"));
        p.blocks.push(Block::new(BlockKind::Converter, "Buck 1"));
        p.blocks.push(Block::new(BlockKind::Converter, "Buck 2"));
        // Lookups by id are binary searches in the list sorted by id.
        p.normalize();
        p
    }

    #[test]
    fn a_block_by_name_by_case_and_by_id() {
        let p = project();
        assert_eq!(block(&p, "Battery").unwrap().name, "Battery");
        assert_eq!(block(&p, "battery").unwrap().name, "Battery");
        let id = p
            .blocks
            .iter()
            .find(|b| b.name == "Buck 1")
            .unwrap()
            .id
            .to_string();
        assert_eq!(block(&p, &id).unwrap().name, "Buck 1");
        assert!(block(&p, "Nothing")
            .unwrap_err()
            .message
            .contains("Battery"));
    }

    #[test]
    fn two_blocks_of_one_name_are_ambiguous() {
        let mut p = project();
        p.blocks.push(Block::new(BlockKind::Load, "Battery"));
        p.normalize();
        assert!(block(&p, "Battery")
            .unwrap_err()
            .message
            .contains("use an id"));
    }

    #[test]
    fn ports_with_and_without_the_port_name() {
        let p = project();
        let r = port(&p, "Buck 1.out", PortDirection::Out).unwrap();
        assert_eq!(r.port, "out");
        let r = port(&p, "Buck 1", PortDirection::In).unwrap();
        assert_eq!(r.port, "in");
        assert!(port(&p, "Battery", PortDirection::In).is_err());
    }

    #[test]
    fn answers_are_keyed_by_names() {
        let p = project();
        let names = name_map(&p);
        let id = p
            .blocks
            .iter()
            .find(|b| b.name == "Battery")
            .unwrap()
            .id
            .to_string();
        let mut v =
            json!({ "blocks": { id.clone(): { "v_in": 1.0 } }, "findings": [{ "block": id }] });
        annotate(&mut v, &names);
        assert_eq!(v["blocks"]["Battery"]["v_in"], 1.0);
        assert_eq!(v["findings"][0]["block_name"], "Battery");
    }
}
