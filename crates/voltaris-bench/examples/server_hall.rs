//! Writes the example "Server hall 48 V" (1000 blocks) and, with `--report`, calculates it and
//! prints the numbers that the report of the server hall example quotes:
//! `cargo run --release -p voltaris-bench --example server_hall -- examples/server-hall.voltaris [--report]`
//!
//! Two 48 V feeds and a UPS battery meet in one backbone. It feeds 10 racks (clones of one group);
//! a rack has a switch and 12 server nodes. A node is a 48→12 V converter with a CPU and fans, and
//! a 12→3.3 V converter with a board and an SSD. Ids come from a counter, so the file is the same
//! on every run.

use voltaris_model::{
    Block, BlockKind, ChartSeriesRef, ChartSource, ChartUnit, ChartWidget, EfficiencyCurve,
    EfficiencyPoint, Group, Interpolation, LoadProfile, Op, Pick, PortRef, Pos, ProfilePoint,
    ProfileQuantity, ProfileShape, Project, Quantity, Range, Scenario, ScenarioPick, TableColumn,
    TableWidget, TextWidget, Uuid, Variable, Wire,
};

const RACKS: usize = 10;
const NODES: usize = 12;

struct Builder {
    next: u128,
    ops: Vec<Op>,
}

impl Builder {
    fn id(&mut self) -> Uuid {
        self.next += 1;
        Uuid::from_u128(self.next)
    }

    fn add(
        &mut self,
        kind: BlockKind,
        name: &str,
        x: f64,
        y: f64,
        f: impl FnOnce(&mut Block),
    ) -> Uuid {
        let mut b = Block::new(kind, name);
        b.id = self.id();
        f(&mut b);
        let id = b.id;
        self.ops.push(Op::AddBlock {
            block: b,
            pos: Pos { x, y },
        });
        id
    }

    fn wire(&mut self, from: Uuid, to: Uuid) {
        let id = self.id();
        self.ops.push(Op::Connect {
            wire: Wire {
                id,
                bend: None,
                from: PortRef {
                    block: from,
                    port: "out".into(),
                },
                to: PortRef {
                    block: to,
                    port: "in".into(),
                },
            },
        });
    }
}

fn param(b: &mut Block, pairs: &[(&str, f64)]) {
    for (k, v) in pairs {
        b.params.insert((*k).into(), *v);
    }
}

fn limits(b: &mut Block, pairs: &[(&str, f64)]) {
    for (k, v) in pairs {
        b.limits.insert((*k).into(), *v);
    }
}

fn formula(b: &mut Block, key: &str, f: &str) {
    b.formulas.insert(key.into(), f.into());
}

fn range(b: &mut Block, key: &str, min: f64, max: f64) {
    b.ranges.insert(key.into(), Range { min, max });
}

fn curve(vin: f64, pts: &[(f64, f64)]) -> EfficiencyCurve {
    EfficiencyCurve {
        vin,
        points: pts
            .iter()
            .map(|&(iout, eta)| EfficiencyPoint { iout, eta })
            .collect(),
    }
}

/// Efficiency of the 48 → 12 V converter: three input voltages, current up to 18 A.
fn curves_48_12() -> Vec<EfficiencyCurve> {
    vec![
        curve(
            42.0,
            &[
                (0.2, 0.80),
                (1.0, 0.91),
                (4.0, 0.955),
                (10.0, 0.960),
                (18.0, 0.945),
            ],
        ),
        curve(
            48.0,
            &[
                (0.2, 0.78),
                (1.0, 0.90),
                (4.0, 0.950),
                (10.0, 0.955),
                (18.0, 0.940),
            ],
        ),
        curve(
            54.0,
            &[
                (0.2, 0.75),
                (1.0, 0.88),
                (4.0, 0.945),
                (10.0, 0.950),
                (18.0, 0.935),
            ],
        ),
    ]
}

/// Efficiency of the 12 → 3.3 V converter.
fn curves_12_33() -> Vec<EfficiencyCurve> {
    vec![
        curve(
            10.8,
            &[
                (0.05, 0.70),
                (0.5, 0.88),
                (2.0, 0.93),
                (6.0, 0.92),
                (10.0, 0.90),
            ],
        ),
        curve(
            12.0,
            &[
                (0.05, 0.68),
                (0.5, 0.87),
                (2.0, 0.92),
                (6.0, 0.91),
                (10.0, 0.89),
            ],
        ),
        curve(
            13.2,
            &[
                (0.05, 0.66),
                (0.5, 0.85),
                (2.0, 0.91),
                (6.0, 0.90),
                (10.0, 0.88),
            ],
        ),
    ]
}

fn text(b: &mut Builder, x: f64, y: f64, w: f64, h: f64, size: f64, body: &str) {
    let id = b.id();
    b.ops.push(Op::SetText {
        id,
        text: Some(TextWidget {
            id,
            text: body.into(),
            font_size: size,
            width: w,
            height: h,
        }),
        pos: Some(Pos { x, y }),
    });
}

#[allow(clippy::too_many_arguments)]
fn chart(
    b: &mut Builder,
    title: &str,
    unit: ChartUnit,
    series: Vec<(Option<Uuid>, Quantity)>,
    x: f64,
    y: f64,
) {
    let id = b.id();
    b.ops.push(Op::SetChart {
        id,
        chart: Some(ChartWidget {
            id,
            title: title.into(),
            source: ChartSource::Timeline,
            unit,
            series: series
                .into_iter()
                .map(|(block, quantity)| ChartSeriesRef { block, quantity })
                .collect(),
            width: 620.0,
            height: 300.0,
        }),
        pos: Some(Pos { x, y }),
    });
}

fn table(
    b: &mut Builder,
    title: &str,
    blocks: Vec<Uuid>,
    system: bool,
    columns: Vec<TableColumn>,
    x: f64,
    y: f64,
) {
    let id = b.id();
    let height = (90.0 + 26.0 * (blocks.len() + usize::from(system)) as f64).max(160.0);
    b.ops.push(Op::SetTable {
        id,
        table: Some(TableWidget {
            id,
            title: title.into(),
            blocks,
            system,
            columns,
            width: 620.0,
            height,
        }),
        pos: Some(Pos { x, y }),
    });
}

/// The ids a report needs.
struct Ids {
    src_a: Uuid,
    src_b: Uuid,
    ups: Uuid,
    backbone: Uuid,
    rack_tap: Vec<Uuid>,
    /// `[rack][node]`: conv1, cpu, fan, conv2, board, ssd
    nodes: Vec<Vec<[Uuid; 6]>>,
}

fn build() -> (Project, Ids) {
    let mut b = Builder {
        next: 0,
        ops: Vec::new(),
    };

    // Variables: every number that an engineer changes in one place.
    for (name, value, unit) in [
        ("v_bus", 48.0, "V"),
        ("v_ups", 46.0, "V"),
        ("p_cpu", 90.0, "W"),
        ("p_fan", 24.0, "W"),
        ("fan_duty", 0.6, ""),
        ("p_board", 14.0, "W"),
        ("p_ssd", 8.0, "W"),
        ("p_switch", 150.0, "W"),
        ("r_rack", 0.004, "Ohm"),
    ] {
        b.ops.push(Op::SetVariable {
            name: name.into(),
            var: Some(Variable {
                name: name.into(),
                value,
                unit: unit.into(),
                formula: None,
            }),
        });
    }

    // Load profiles: the CPU follows a batch queue or web traffic; the fans follow the heat.
    let batch = b.id();
    let web = b.id();
    let fans = b.id();
    for (id, name, quantity, shape) in [
        (
            batch,
            "Batch queue (CPU)",
            ProfileQuantity::Power,
            ProfileShape::Table {
                points: [
                    (0.0, 35.0),
                    (2.0, 35.0),
                    (3.0, 115.0),
                    (8.0, 115.0),
                    (9.0, 60.0),
                    (12.0, 60.0),
                ]
                .iter()
                .map(|&(t, value)| ProfilePoint { t, value })
                .collect(),
                interpolation: Interpolation::Linear,
            },
        ),
        (
            web,
            "Web traffic (CPU)",
            ProfileQuantity::Power,
            ProfileShape::Periodic {
                period: 4.0,
                duty: 0.5,
                low: 50.0,
                high: 105.0,
                delay: 0.0,
            },
        ),
        (
            fans,
            "Fan ramp",
            ProfileQuantity::Power,
            ProfileShape::Table {
                points: [
                    (0.0, 6.0),
                    (3.5, 6.0),
                    (5.0, 24.0),
                    (9.5, 24.0),
                    (11.0, 10.0),
                    (12.0, 10.0),
                ]
                .iter()
                .map(|&(t, value)| ProfilePoint { t, value })
                .collect(),
                interpolation: Interpolation::Linear,
            },
        ),
    ] {
        b.ops.push(Op::SetProfile {
            id,
            profile: Some(LoadProfile {
                id,
                name: name.into(),
                quantity,
                shape,
            }),
        });
    }

    // Feeds. B is a little lower than A, so A carries more current. The UPS stays idle until the
    // feeds fall below its voltage.
    let src_a = b.add(BlockKind::Source, "Feed A", 0.0, 0.0, |x| {
        param(x, &[("resistance", 0.004)]);
        formula(x, "voltage", "v_bus");
        range(x, "voltage", 42.0, 54.0);
    });
    let src_b = b.add(BlockKind::Source, "Feed B", 0.0, 200.0, |x| {
        param(x, &[("resistance", 0.004)]);
        formula(x, "voltage", "v_bus - 0.05");
        range(x, "voltage", 42.0, 54.0);
    });
    let ups = b.add(BlockKind::Source, "UPS battery", 0.0, 400.0, |x| {
        param(x, &[("resistance", 0.012)]);
        formula(x, "voltage", "v_ups");
        range(x, "voltage", 44.0, 50.0);
    });
    let bus_a = b.add(BlockKind::Cable, "Busbar A", 200.0, 0.0, |x| {
        param(x, &[("resistance", 0.0005)]);
    });
    let bus_b = b.add(BlockKind::Cable, "Busbar B", 200.0, 200.0, |x| {
        param(x, &[("resistance", 0.0005)]);
    });
    let or_a = b.add(BlockKind::Oring, "ORing A", 400.0, 0.0, |x| {
        param(x, &[("ron", 0.001), ("vf", 0.3)]);
        limits(x, &[("i_in_max", 400.0)]);
    });
    let or_b = b.add(BlockKind::Oring, "ORing B", 400.0, 200.0, |x| {
        param(x, &[("ron", 0.001), ("vf", 0.3)]);
        limits(x, &[("i_in_max", 400.0)]);
    });
    let or_u = b.add(BlockKind::Oring, "ORing UPS", 400.0, 400.0, |x| {
        param(x, &[("ron", 0.002), ("vf", 0.3)]);
        limits(x, &[("i_in_max", 200.0)]);
    });
    let backbone = b.add(BlockKind::Cable, "Backbone", 600.0, 200.0, |x| {
        param(x, &[("resistance", 0.0003)]);
    });
    let lights = b.add(
        BlockKind::Load,
        "Hall lighting and BMS",
        800.0,
        -150.0,
        |x| {
            param(x, &[("power", 1800.0)]);
            limits(x, &[("v_in_min", 40.0)]);
        },
    );
    b.wire(src_a, bus_a);
    b.wire(bus_a, or_a);
    b.wire(or_a, backbone);
    b.wire(src_b, bus_b);
    b.wire(bus_b, or_b);
    b.wire(or_b, backbone);
    b.wire(ups, or_u);
    b.wire(or_u, backbone);
    b.wire(backbone, lights);

    let mut rack_tap = Vec::new();
    let mut nodes_all: Vec<Vec<[Uuid; 6]>> = Vec::new();
    let mut groups: Vec<Uuid> = Vec::new();
    // Blocks of rack 0, in a fixed order: the twin of each block in the other racks.
    let mut rack0: Vec<Uuid> = Vec::new();
    let mut ranged_cpu = Vec::new();
    let mut ranged_fan = Vec::new();

    for r in 0..RACKS {
        let name = |s: &str| format!("R{:02} {s}", r + 1);
        let ox = 1000.0;
        let oy = r as f64 * 1500.0;
        let mut members: Vec<Uuid> = Vec::new();

        let rack_cable = b.add(BlockKind::Cable, &name("feed cable"), ox, oy, |x| {
            formula(x, "resistance", &format!("r_rack * {}", r + 1));
        });
        let tap = b.add(BlockKind::Cable, &name("busbar tap"), ox + 200.0, oy, |x| {
            param(x, &[("resistance", 0.001)]);
        });
        let switch = b.add(
            BlockKind::Load,
            &name("network switch"),
            ox + 400.0,
            oy - 120.0,
            |x| {
                formula(x, "power", "p_switch");
                limits(x, &[("v_in_min", 40.0)]);
            },
        );
        b.wire(backbone, rack_cable);
        b.wire(rack_cable, tap);
        b.wire(tap, switch);
        members.extend([rack_cable, tap, switch]);
        rack_tap.push(tap);

        let mut nodes: Vec<[Uuid; 6]> = Vec::new();
        for n in 0..NODES {
            let nm = |s: &str| format!("R{:02} N{:02} {s}", r + 1, n + 1);
            let nx = ox + 600.0 + (n % 4) as f64 * 1300.0;
            let ny = oy + (n / 4) as f64 * 420.0;
            let cable_in = b.add(BlockKind::Cable, &nm("cable"), nx, ny, |x| {
                param(x, &[("resistance", 0.003)]);
            });
            let conv1 = b.add(BlockKind::Converter, &nm("48-12"), nx + 180.0, ny, |x| {
                param(
                    x,
                    &[
                        ("vout", 12.0),
                        ("rout", 0.012),
                        ("cin", 4.7e-5),
                        ("cout", 3.3e-4),
                    ],
                );
                x.curves = curves_48_12();
                limits(
                    x,
                    &[
                        ("i_out_max", 18.0),
                        ("p_loss_max", 12.0),
                        ("v_in_min", 36.0),
                        ("v_in_max", 60.0),
                    ],
                );
            });
            let cable12 = b.add(BlockKind::Cable, &nm("12 V trace"), nx + 360.0, ny, |x| {
                param(x, &[("resistance", 0.002)]);
            });
            let cpu = b.add(BlockKind::Load, &nm("CPU"), nx + 540.0, ny - 100.0, |x| {
                formula(
                    x,
                    "power",
                    &format!("p_cpu * {:.2}", 0.85 + 0.03 * ((r * 3 + n) % 9) as f64),
                );
                range(x, "power", 30.0, 120.0);
                limits(x, &[("v_in_min", 10.8), ("v_in_max", 13.2)]);
                if n % 3 == 0 {
                    x.profile = Some(batch);
                } else if n % 3 == 1 {
                    x.profile = Some(web);
                }
            });
            let fan = b.add(BlockKind::Load, &nm("fans"), nx + 540.0, ny, |x| {
                formula(x, "power", "p_fan * fan_duty");
                range(x, "power", 6.0, 24.0);
                limits(x, &[("v_in_min", 10.8), ("v_in_max", 13.2)]);
                if n % 2 == 0 {
                    x.profile = Some(fans);
                }
            });
            let conv2 = b.add(
                BlockKind::Converter,
                &nm("12-3.3"),
                nx + 540.0,
                ny + 100.0,
                |x| {
                    param(
                        x,
                        &[
                            ("vout", 3.3),
                            ("rout", 0.008),
                            ("cin", 2.2e-5),
                            ("cout", 2.2e-4),
                        ],
                    );
                    x.curves = curves_12_33();
                    limits(
                        x,
                        &[
                            ("i_out_max", 8.0),
                            ("p_loss_max", 4.0),
                            ("v_in_min", 9.0),
                            ("v_in_max", 14.0),
                        ],
                    );
                },
            );
            let board = b.add(BlockKind::Load, &nm("board"), nx + 760.0, ny + 60.0, |x| {
                formula(x, "power", "p_board");
                limits(x, &[("v_in_min", 3.0), ("v_in_max", 3.6)]);
            });
            let ssd = b.add(BlockKind::Load, &nm("SSD"), nx + 760.0, ny + 140.0, |x| {
                formula(x, "power", "p_ssd");
                limits(x, &[("v_in_min", 3.0), ("v_in_max", 3.6)]);
            });
            b.wire(tap, cable_in);
            b.wire(cable_in, conv1);
            b.wire(conv1, cable12);
            b.wire(cable12, cpu);
            b.wire(cable12, fan);
            b.wire(cable12, conv2);
            b.wire(conv2, board);
            b.wire(conv2, ssd);
            members.extend([cable_in, conv1, cable12, cpu, fan, conv2, board, ssd]);
            ranged_cpu.push(cpu);
            ranged_fan.push(fan);
            nodes.push([conv1, cpu, fan, conv2, board, ssd]);
        }
        nodes_all.push(nodes);

        // One group per rack, one family for all racks; the twin is the block of rack 1.
        let g = b.id();
        let family = *groups.first().unwrap_or(&g);
        groups.push(g);
        b.ops.push(Op::SetGroup {
            id: g,
            group: Some(Group {
                id: g,
                name: format!("Rack {}", r + 1),
                family,
            }),
        });
        if r == 0 {
            rack0 = members.clone();
        }
        for (id, twin) in members.iter().zip(&rack0) {
            b.ops.push(Op::SetBlockGroup {
                id: *id,
                group: Some(g),
                twin: Some(*twin),
            });
        }
    }

    // Scenarios.
    let scenario = |b: &mut Builder, name: &str, picks: Vec<ScenarioPick>| {
        let id = b.id();
        b.ops.push(Op::SetScenario {
            id,
            scenario: Some(Scenario {
                id,
                name: name.into(),
                picks,
                profiles: Vec::new(),
                switches: Vec::new(),
            }),
        });
    };
    let pick = |block: Uuid, key: &str, pick: Pick| ScenarioPick {
        block,
        key: key.into(),
        pick,
    };
    let loads_at = |p: Pick| -> Vec<ScenarioPick> {
        ranged_cpu
            .iter()
            .map(|id| pick(*id, "power", p))
            .chain(ranged_fan.iter().map(|id| pick(*id, "power", p)))
            .collect()
    };
    scenario(&mut b, "Peak compute", loads_at(Pick::Max));
    scenario(&mut b, "Night idle", loads_at(Pick::Min));
    scenario(
        &mut b,
        "Feed A sags to 42 V",
        vec![pick(src_a, "voltage", Pick::Min)],
    );
    let mut both = vec![
        pick(src_a, "voltage", Pick::Min),
        pick(src_b, "voltage", Pick::Min),
    ];
    both.extend(loads_at(Pick::Max));
    scenario(&mut b, "Brownout at peak", both);

    // Canvas notes, charts and tables sit left of the racks, in a column.
    let col = -1400.0;
    text(
        &mut b,
        col,
        -400.0,
        900.0,
        520.0,
        15.0,
        "# Server hall 48 V: 1000 blocks\n\
Two feeds (**A** and **B**) and a UPS battery meet in one backbone. The backbone feeds **10 racks**; each rack has a busbar tap, a network switch and **12 server nodes**. The hall also has a lighting and BMS load.\n\
\n\
- A feed is a 48 V source with its own resistance. Feed B is 0.05 V lower. An ORing diode is steep, so a small voltage gap decides how the two feeds share the current.\n\
- An ORing diode on each feed stops one feed from pushing current into the other.\n\
- The UPS is set to {v_ups}. It gives no current until the feeds fall below this level.\n\
- Every rack is a **clone** of rack 1 (one family). Wires and loads out of the rack are separate.\n\
\n\
System: sources {system#p_sources}, loads {system#p_loads}, losses {system#p_loss}, efficiency **{system#eta}**.",
    );
    text(
        &mut b,
        col,
        200.0,
        900.0,
        560.0,
        14.0,
        "## Variables (one place to change)\n\
- `v_bus` = {v_bus}: voltage of feed A; feed B is `v_bus - 0.05`.\n\
- `v_ups` = {v_ups}: voltage of the UPS battery.\n\
- `p_cpu` = {p_cpu}: base power of one CPU. Every CPU has the formula `p_cpu * factor`, the factor is 0.85 to 1.09 and differs from node to node.\n\
- `p_fan` = {p_fan} and `fan_duty` = {fan_duty}: fan power is `p_fan * fan_duty`.\n\
- `p_board` = {p_board}, `p_ssd` = {p_ssd}: loads on the 3.3 V rail.\n\
- `p_switch` = {p_switch}: network switch of a rack.\n\
- `r_rack` = {r_rack}: resistance of the feed cable of rack 1. Rack k has `r_rack * k`, so rack 10 is the farthest.\n\
\n\
Change one value and all 10 racks follow: a CPU in rack 7 uses the same formula as a CPU in rack 1.",
    );
    text(
        &mut b,
        col,
        860.0,
        900.0,
        520.0,
        14.0,
        "## One server node (8 blocks)\n\
1. **cable** (3 mΩ) from the rack busbar tap to the converter.\n\
2. **48-12 converter**: efficiency from a table of 3 curves (42, 48 and 54 V input, 5 points each).\n\
3. **12 V trace** (2 mΩ). CPU and fans are on it, and the second converter.\n\
4. **CPU**: constant power `p_cpu * factor`, with a profile (batch queue, web traffic or none).\n\
5. **fans**: power `p_fan * fan_duty`, half of them with the profile *Fan ramp*.\n\
6. **12-3.3 converter**: its own table of 3 curves.\n\
7. **board** and 8. **SSD** on the 3.3 V rail.\n\
\n\
The first node of rack 1: CPU {\"R01 N01 CPU\".power}, converter loss {\"R01 N01 48-12\"#p_loss}, efficiency {\"R01 N01 48-12\"#eta}.",
    );
    text(
        &mut b,
        col,
        1500.0,
        900.0,
        560.0,
        14.0,
        "## Scenarios\n\
- **Peak compute**: all CPUs and fans at the top of their range (120 W and 24 W).\n\
- **Night idle**: all CPUs and fans at the bottom (30 W and 6 W). The converters work at low load, where the efficiency is lowest.\n\
- **Feed A sags to 42 V**: only feed A is low. Its ORing diode turns off, feed B takes almost all the current and the UPS helps with a little.\n\
- **Brownout at peak**: both feeds at 42 V and peak compute. The UPS (46 V) now gives more than half of the current and goes over the limit of its ORing diode. Rack switches fall below 40 V.\n\
\n\
Run *Timeline* to see the profiles in time (0 to 40 s). The batch queue and the fan ramp work in the first 12 s, and the web traffic repeats every 4 s. The charts on the right show the result.",
    );

    chart(
        &mut b,
        "System power (Timeline)",
        ChartUnit::W,
        vec![
            (None, Quantity::PSources),
            (None, Quantity::PLoads),
            (None, Quantity::PLoss),
        ],
        col + 1000.0,
        -400.0,
    );
    chart(
        &mut b,
        "Current of the feeds and the UPS (Timeline)",
        ChartUnit::A,
        vec![
            (Some(src_a), Quantity::IOut),
            (Some(src_b), Quantity::IOut),
            (Some(ups), Quantity::IOut),
        ],
        col + 1000.0,
        -50.0,
    );
    chart(
        &mut b,
        "Current into each rack (Timeline)",
        ChartUnit::A,
        rack_tap
            .iter()
            .map(|id| (Some(*id), Quantity::IIn))
            .collect(),
        col + 1000.0,
        300.0,
    );
    chart(
        &mut b,
        "12 V rail: near and far (Timeline)",
        ChartUnit::V,
        vec![
            (Some(nodes_all[0][0][0]), Quantity::VOut),
            (Some(nodes_all[RACKS - 1][NODES - 1][0]), Quantity::VOut),
            (Some(nodes_all[0][0][3]), Quantity::VIn),
            (Some(nodes_all[RACKS - 1][NODES - 1][3]), Quantity::VIn),
        ],
        col + 1000.0,
        650.0,
    );
    chart(
        &mut b,
        "Losses of the first and the last node (Timeline)",
        ChartUnit::W,
        vec![
            (Some(nodes_all[0][0][0]), Quantity::PLoss),
            (Some(nodes_all[RACKS - 1][NODES - 1][0]), Quantity::PLoss),
            (Some(nodes_all[0][0][3]), Quantity::PLoss),
            (Some(backbone), Quantity::PLoss),
        ],
        col + 1000.0,
        1000.0,
    );

    let stage_cols = vec![
        TableColumn::VIn,
        TableColumn::IIn,
        TableColumn::PIn,
        TableColumn::PLoss,
        TableColumn::Eta,
    ];
    let mut stages = vec![src_a, src_b, ups, or_a, or_b, or_u, backbone];
    stages.extend(rack_tap.iter().copied());
    table(
        &mut b,
        "Power stages: feeds, backbone, rack taps",
        stages,
        true,
        stage_cols.clone(),
        col + 1700.0,
        -400.0,
    );
    let node_cols = vec![
        TableColumn::VIn,
        TableColumn::VOut,
        TableColumn::IOut,
        TableColumn::PLoss,
        TableColumn::Eta,
    ];
    table(
        &mut b,
        "Rack 1: 48-12 converters",
        nodes_all[0].iter().map(|n| n[0]).collect(),
        false,
        node_cols.clone(),
        col + 1700.0,
        100.0,
    );
    table(
        &mut b,
        "Rack 10: 48-12 converters",
        nodes_all[RACKS - 1].iter().map(|n| n[0]).collect(),
        false,
        node_cols,
        col + 1700.0,
        550.0,
    );
    table(
        &mut b,
        "Node R01 N01: the chain of stages",
        nodes_all[0][0].to_vec(),
        false,
        stage_cols,
        col + 1700.0,
        1000.0,
    );

    let mut project = Project {
        name: "Server hall 48 V".into(),
        ..Project::default()
    };
    project
        .apply(Op::Batch { ops: b.ops })
        .expect("the server hall is valid");
    (
        project,
        Ids {
            src_a,
            src_b,
            ups,
            backbone,
            rack_tap,
            nodes: nodes_all,
        },
    )
}

fn report(project: &Project, ids: &Ids) {
    use voltaris_analysis::{analyze, AnalysisConfig};
    let show = |name: &str, p: &Project| {
        let resolved = voltaris_model::resolve(p)
            .expect("formulas are fine")
            .project;
        let r = voltaris_engine::run_op(p);
        let s = &r.summary;
        println!(
            "== {name}: attempts {} elapsed {:.0} ms, sources {:.1} W, loads {:.1} W, loss {:.1} W, eta {:.4}",
            r.attempts,
            r.elapsed_ms,
            s.p_sources,
            s.p_loads,
            s.p_loss,
            s.eta.unwrap_or(f64::NAN)
        );
        let mut codes: Vec<String> = r
            .diagnostics
            .iter()
            .map(|d| format!("{:?}", d.code))
            .collect();
        codes.sort();
        codes.dedup();
        println!("   diagnostics: {codes:?}");
        let get = |id: Uuid| r.blocks.get(&id).cloned().unwrap_or_default();
        for (label, id) in [
            ("Feed A", ids.src_a),
            ("Feed B", ids.src_b),
            ("UPS", ids.ups),
            ("Backbone", ids.backbone),
        ] {
            let x = get(id);
            println!(
                "   {label}: vin {:?} vout {:?} i_out {:?} p_loss {:?}",
                x.v_in, x.v_out, x.i_out, x.p_loss
            );
        }
        for (i, id) in ids.rack_tap.iter().enumerate() {
            let x = get(*id);
            println!(
                "   rack {:2}: v_in {:.3} i_in {:.2} p_in {:.1} p_loss {:.2}",
                i + 1,
                x.v_in.unwrap_or(f64::NAN),
                x.i_in.unwrap_or(f64::NAN),
                x.p_in.unwrap_or(f64::NAN),
                x.p_loss.unwrap_or(f64::NAN)
            );
        }
        for (label, rack, node) in [("first node", 0, 0), ("last node", RACKS - 1, NODES - 1)] {
            let n = &ids.nodes[rack][node];
            for (i, nm) in ["conv1", "cpu", "fan", "conv2", "board", "ssd"]
                .iter()
                .enumerate()
            {
                let x = get(n[i]);
                println!(
                    "   {label} {nm}: v_in {:.3} v_out {:?} i_in {:.3} p_in {:.2} p_loss {:?} eta {:?}",
                    x.v_in.unwrap_or(f64::NAN),
                    x.v_out.map(|v| (v * 1000.0).round() / 1000.0),
                    x.i_in.unwrap_or(f64::NAN),
                    x.p_in.unwrap_or(f64::NAN),
                    x.p_loss.map(|v| (v * 1000.0).round() / 1000.0),
                    x.eta.map(|v| (v * 10000.0).round() / 10000.0)
                );
            }
        }
        // Where the losses are, by kind of block.
        let mut by_kind: std::collections::BTreeMap<String, (usize, f64)> = Default::default();
        for b in &resolved.blocks {
            if let Some(x) = r.blocks.get(&b.id) {
                let e = by_kind.entry(format!("{:?}", b.kind)).or_default();
                e.0 += 1;
                e.1 += x.p_loss.unwrap_or(0.0);
            }
        }
        println!("   loss by kind: {by_kind:?}");
        let mut by_name: std::collections::BTreeMap<String, (usize, f64)> = Default::default();
        for b in &resolved.blocks {
            if let Some(x) = r.blocks.get(&b.id) {
                let tail = if b.name.starts_with('R') && b.name.len() > 4 {
                    b.name[4..]
                        .trim_start_matches(|c: char| c == 'N' || c.is_ascii_digit())
                        .trim()
                        .to_string()
                } else {
                    b.name.clone()
                };
                let e = by_name.entry(tail).or_default();
                e.0 += 1;
                e.1 += x.p_loss.unwrap_or(0.0);
            }
        }
        println!("   loss by stage: {by_name:?}");
        let findings = analyze(&resolved, &r, &AnalysisConfig::default());
        let mut counts: std::collections::BTreeMap<String, usize> = Default::default();
        for f in &findings {
            *counts
                .entry(format!("{:?}/{:?}", f.severity, f.code))
                .or_default() += 1;
        }
        println!("   findings: {counts:?}");
        for f in findings.iter().take(6) {
            let name = f
                .block
                .and_then(|id| resolved.blocks.iter().find(|b| b.id == id))
                .map_or("-", |b| b.name.as_str());
            println!(
                "     {:?} {:?} {name} {:?} {:?}",
                f.severity, f.code, f.key, f.values
            );
        }
    };
    show("base", project);
    for s in &project.scenarios {
        show(&s.name, &project.with_scenario(s));
    }

    // Timeline: one operating point per instant.
    let horizon = project
        .suggested_horizon()
        .expect("profiles give a horizon");
    let samples = project.timeline(horizon, 400).expect("timeline");
    let waves = project.waveforms(horizon).expect("waveforms");
    println!(
        "== timeline: horizon {horizon} s, {} instants",
        samples.len()
    );
    for s in &samples {
        let p = project.at_time(*s, &waves);
        let r = voltaris_engine::run_op(&p);
        let a = r
            .blocks
            .get(&ids.src_a)
            .and_then(|x| x.i_out)
            .unwrap_or(f64::NAN);
        let bb = r
            .blocks
            .get(&ids.src_b)
            .and_then(|x| x.i_out)
            .unwrap_or(f64::NAN);
        println!(
            "   t={:5.2}{} sources {:8.1} loads {:8.1} loss {:7.1} eta {:.4} iA {:.1} iB {:.1}",
            s.t,
            if s.after { "+" } else { "-" },
            r.summary.p_sources,
            r.summary.p_loads,
            r.summary.p_loss,
            r.summary.eta.unwrap_or(f64::NAN),
            a,
            bb
        );
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .expect("usage: server_hall <file.voltaris> [--report]");
    let (project, ids) = build();
    voltaris_project::save(&project, &[], std::path::Path::new(&path)).expect("cannot write");
    println!(
        "{} blocks, {} wires → {path}",
        project.blocks.len(),
        project.wires.len()
    );
    if args.next().as_deref() == Some("--report") {
        report(&project, &ids);
    }
}
