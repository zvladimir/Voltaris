//! Writes the netlist ngspice gets, to look at it or run it by hand:
//! `cargo run -p voltaris-bench --example netlist -- 2000 big.cir` (a synthetic project) or
//! `... -- examples/rover.voltaris rover.cir`; add `--demand` for the demand sweep of `.op`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let usage = "usage: netlist <blocks | file.voltaris> <file.cir> [--demand]";
    let (source, path) = (args.first().expect(usage), args.get(1).expect(usage));
    let project = match source.parse::<usize>() {
        Ok(blocks) => voltaris_bench::synthetic(blocks).project,
        Err(_) => {
            voltaris_project::load(std::path::Path::new(source))
                .expect("cannot open the project")
                .project
        }
    };
    let project = voltaris_model::resolve(&project)
        .expect("the formulas resolve")
        .project;
    let text = if args.iter().any(|a| a == "--demand") {
        voltaris_engine::build_demand(&project).render_demand_sweep()
    } else {
        voltaris_engine::build_netlist(&project).render(voltaris_engine::OPTION_LADDER[0])
    };
    std::fs::write(path, text).expect("cannot write");
}
