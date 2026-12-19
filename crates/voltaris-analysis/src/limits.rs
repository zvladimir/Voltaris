//! Rule: values against the limits of a block (`Block::limits`).

use voltaris_engine::{BlockResult, OpResult};
use voltaris_model::Project;

use crate::{AnalysisConfig, Finding, FindingCode, FindingSeverity};

/// Limit key → (value of the result it bounds, is it an upper bound, is it a voltage).
fn bound(key: &str, r: &BlockResult) -> Option<(f64, bool, bool)> {
    Some(match key {
        "i_in_max" => (r.i_in?.abs(), true, false),
        "i_out_max" => (r.i_out?.abs(), true, false),
        "p_in_max" => (r.p_in?, true, false),
        "p_out_max" => (r.p_out?, true, false),
        "p_loss_max" => (r.p_loss?, true, false),
        "v_in_min" => (r.v_in?, false, true),
        "v_in_max" => (r.v_in?, true, true),
        "v_out_min" => (r.v_out?, false, true),
        "v_out_max" => (r.v_out?, true, true),
        _ => return None,
    })
}

pub fn check(project: &Project, result: &OpResult, cfg: &AnalysisConfig) -> Vec<Finding> {
    let mut out = Vec::new();
    for block in &project.blocks {
        let Some(r) = result.blocks.get(&block.id) else {
            continue;
        };
        // A switched-off block has nothing to exceed.
        if r.off {
            continue;
        }
        for (key, &limit) in &block.limits {
            let Some((mut value, upper, voltage)) = bound(key, r) else {
                continue;
            };
            // A load's limits are for one load; the block's result is the whole parallel group.
            if key.starts_with("i_") || key.starts_with("p_") {
                value /= block.parallel_count();
            };
            if limit <= 0.0 {
                continue;
            }
            let margin = if upper {
                (limit - value) / limit
            } else {
                (value - limit) / limit
            };
            let warn = if voltage {
                cfg.voltage_margin_warn
            } else {
                cfg.margin_warn
            };
            let (severity, code, values) = if margin < 0.0 {
                (
                    FindingSeverity::Error,
                    FindingCode::LimitExceeded,
                    vec![value, limit],
                )
            } else if margin < warn {
                (
                    FindingSeverity::Warning,
                    FindingCode::LowMargin,
                    vec![value, limit, margin],
                )
            } else {
                continue;
            };
            out.push(Finding {
                severity,
                code,
                block: Some(block.id),
                key: Some(key.clone()),
                values,
            });
        }
    }
    out
}

#[cfg(test)]
mod vocabulary_tests {
    use super::*;

    #[test]
    fn every_limit_key_of_the_model_is_one_this_rule_checks() {
        let full = BlockResult {
            v_in: Some(1.0),
            v_out: Some(1.0),
            i_in: Some(1.0),
            i_out: Some(1.0),
            p_in: Some(1.0),
            p_out: Some(1.0),
            p_loss: Some(1.0),
            ..BlockResult::default()
        };
        for key in voltaris_model::LIMIT_KEYS {
            assert!(bound(key, &full).is_some(), "{key} bounds nothing");
        }
    }
}
