//! Calculates every project in a directory and prints the results, one line per block, to compare
//! two builds of the calculation: `cargo run --release -p voltaris-bench --example op_report -- dir/`
//! (see `random_schemes`). Numbers are rounded to 5 significant digits.

fn round(x: Option<f64>) -> String {
    x.map_or_else(|| "-".into(), |v| format!("{v:.4e}"))
}

fn main() {
    let dir = std::env::args().nth(1).expect("usage: op_report <dir>");
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("cannot read the directory")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "voltaris"))
        .collect();
    files.sort();
    for path in files {
        let project = voltaris_project::load(&path).expect("a project").project;
        let r = voltaris_engine::run_op(&project);
        let file = path.file_name().unwrap().to_string_lossy();
        let mut codes: Vec<String> = r
            .diagnostics
            .iter()
            .map(|d| format!("{:?}", d.code))
            .collect();
        codes.sort();
        println!("{file}\tdiagnostics\t{}", codes.join(","));
        for b in &project.blocks {
            if let Some(x) = r.blocks.get(&b.id) {
                println!(
                    "{file}\t{}\t{}\t{}\t{}\t{}",
                    b.name,
                    round(x.v_in),
                    round(x.v_out),
                    round(x.i_in),
                    round(x.i_out)
                );
            }
        }
    }
}
