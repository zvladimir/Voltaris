//! Writes a synthetic project to a file, to try the app on a big scheme:
//! `cargo run -p voltaris-bench --example synthetic -- 2000 big.voltaris`

fn main() {
    let mut args = std::env::args().skip(1);
    let usage = "usage: synthetic <blocks> <file.voltaris>";
    let blocks: usize = args.next().and_then(|n| n.parse().ok()).expect(usage);
    let path = args.next().expect(usage);
    let s = voltaris_bench::synthetic(blocks);
    voltaris_project::save(&s.project, &[], std::path::Path::new(&path)).expect("cannot write");
    println!(
        "{} blocks, {} wires → {path}",
        s.project.blocks.len(),
        s.project.wires.len()
    );
}
