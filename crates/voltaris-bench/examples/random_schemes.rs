//! Writes random power trees, to compare two builds of the calculation on the same schemes:
//! `cargo run -p voltaris-bench --example random_schemes -- 300 dir/`, then `op_report` on `dir`
//! with each build and a diff of the two reports.
//!
//! Sources (some in parallel), cables, hot-swaps, OR-ing diodes, converters, and loads from light
//! to far beyond what the sources can give, so that limits, brownouts and collapses all occur.

use voltaris_model::{Block, BlockKind, Op, PortRef, Pos, Project, Uuid, Wire};

struct Builder {
    project: Project,
    state: u64,
    next_id: u128,
}

impl Builder {
    fn rand(&mut self, lo: f64, hi: f64) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        lo + (hi - lo) * (self.state % 10_000) as f64 / 10_000.0
    }

    fn add(&mut self, kind: BlockKind, name: String, params: &[(&str, f64)]) -> Uuid {
        let mut block = Block::new(kind, name);
        self.next_id += 1;
        block.id = Uuid::from_u128(self.next_id);
        for (k, v) in params {
            block.params.insert((*k).into(), *v);
        }
        let id = block.id;
        self.project
            .apply(Op::AddBlock {
                block,
                pos: Pos { x: 0.0, y: 0.0 },
            })
            .expect("a new block");
        id
    }

    fn wire(&mut self, from: Uuid, to: Uuid) {
        self.next_id += 1;
        let wire = Wire {
            id: Uuid::from_u128(self.next_id),
            bend: None,
            from: PortRef {
                block: from,
                port: "out".into(),
            },
            to: PortRef {
                block: to,
                port: "in".into(),
            },
        };
        self.project.apply(Op::Connect { wire }).expect("a wire");
    }
}

fn scheme(seed: u64) -> Project {
    let mut b = Builder {
        project: Project::default(),
        state: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
        next_id: 0,
    };
    let r = b.rand(0.001, 0.2);
    let bus = b.add(BlockKind::Cable, "Bus".into(), &[("resistance", r)]);
    let v = b.rand(5.0, 48.0);
    for k in 0..1 + b.rand(0.0, 2.99) as usize {
        let params = [
            ("voltage", v * b.rand(0.95, 1.05)),
            ("resistance", b.rand(0.01, 2.0)),
        ];
        let src = b.add(BlockKind::Source, format!("S{k}"), &params);
        b.wire(src, bus);
    }
    // Outputs new blocks can hang from, with the voltage they carry.
    let mut feeds = vec![(bus, v)];
    for k in 0..3 + b.rand(0.0, 9.99) as usize {
        let (from, vf) = feeds[(b.rand(0.0, 0.999) * feeds.len() as f64) as usize];
        let roll = b.rand(0.0, 1.0);
        let (id, carries) = if roll < 0.2 {
            let p = [("resistance", b.rand(0.01, 1.0))];
            (b.add(BlockKind::Cable, format!("C{k}"), &p), Some(vf))
        } else if roll < 0.35 {
            let p = [
                ("ilimit", b.rand(0.5, 20.0)),
                ("uvlo", vf * b.rand(0.3, 0.9)),
                ("ramp", 0.0),
            ];
            (b.add(BlockKind::HotSwap, format!("H{k}"), &p), Some(vf))
        } else if roll < 0.45 {
            (b.add(BlockKind::Oring, format!("D{k}"), &[]), Some(vf))
        } else if roll < 0.65 {
            let vout = (vf * b.rand(0.2, 0.9)).max(1.0);
            let p = [("vout", vout), ("efficiency", b.rand(0.6, 0.97))];
            (b.add(BlockKind::Converter, format!("K{k}"), &p), Some(vout))
        } else {
            // Mostly modest loads; one in eight asks for far more than a source can give.
            let power = if b.rand(0.0, 1.0) < 0.125 {
                b.rand(20.0, 200.0)
            } else {
                b.rand(0.1, 8.0)
            };
            let p = [("power", power), ("current", b.rand(0.0, 0.3))];
            (b.add(BlockKind::Load, format!("L{k}"), &p), None)
        };
        b.wire(from, id);
        if let Some(v) = carries {
            feeds.push((id, v));
        }
    }
    b.project
}

fn main() {
    let mut args = std::env::args().skip(1);
    let usage = "usage: random_schemes <count> <dir>";
    let count: u64 = args.next().and_then(|n| n.parse().ok()).expect(usage);
    let dir = std::path::PathBuf::from(args.next().expect(usage));
    std::fs::create_dir_all(&dir).expect("cannot create the directory");
    for seed in 0..count {
        let path = dir.join(format!("scheme-{seed:04}.voltaris"));
        voltaris_project::save(&scheme(seed), &[], &path).expect("cannot write");
    }
}
