//! Rules: low converter efficiency and blocks that dominate the system's losses.

use voltaris_engine::OpResult;
use voltaris_model::{BlockKind, Project};

use crate::{AnalysisConfig, Finding, FindingCode, FindingSeverity};

pub fn check(project: &Project, result: &OpResult, cfg: &AnalysisConfig) -> Vec<Finding> {
    let mut out = Vec::new();
    let total = result.summary.p_loss;
    for block in &project.blocks {
        let Some(r) = result.blocks.get(&block.id) else {
            continue;
        };
        let loss = r.p_loss.unwrap_or(0.0);
        if block.kind == BlockKind::Converter {
            if let Some(eta) = r.eta {
                if eta < cfg.eta_warn && loss > cfg.min_loss {
                    out.push(Finding {
                        severity: FindingSeverity::Warning,
                        code: FindingCode::LowEfficiency,
                        block: Some(block.id),
                        key: None,
                        values: vec![eta, loss],
                    });
                }
            }
        }
        if total >= cfg.dominant_min_total && loss / total > cfg.dominant_share {
            out.push(Finding {
                severity: FindingSeverity::Info,
                code: FindingCode::DominantLoss,
                block: Some(block.id),
                key: None,
                values: vec![loss / total, loss],
            });
        }
    }
    out
}
