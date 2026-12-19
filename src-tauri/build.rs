use std::{env, path::Path, process::Command};

/// Builds the web frontend (ui/) with Deno, npm or bun (whichever is installed) so that a plain `cargo run` produces a working app.
/// The result (ui/dist) is embedded into the binary by Tauri.
///
/// `ui/dist` is kept in git, so a machine without any of these tools still builds a working app
/// (with the interface of the last build). Rebuild and commit it after changing `ui/`.
///
/// Set `VOLTARIS_SKIP_FRONTEND=1` to skip (e.g. CI jobs that only check Rust code).
fn build_frontend() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for p in [
        "ui/src",
        "ui/index.html",
        "ui/vite.config.ts",
        "ui/tsconfig.json",
        "package.json",
        "deno.lock",
    ] {
        println!("cargo:rerun-if-changed=../{p}");
    }
    println!("cargo:rerun-if-env-changed=VOLTARIS_SKIP_FRONTEND");

    if env::var_os("VOLTARIS_SKIP_FRONTEND").is_some() {
        std::fs::create_dir_all(root.join("ui/dist")).expect("create ui/dist");
        return;
    }

    // Any of these builds the frontend; the first one that is installed is used.
    let tools: [(&str, &[&str], &[&str]); 3] = [
        ("deno", &["install"], &["task", "build"]),
        (
            "npm",
            &["install", "--no-audit", "--no-fund"],
            &["run", "build"],
        ),
        ("bun", &["install"], &["run", "build"]),
    ];
    for (tool, install, build) in tools {
        let run = |args: &[&str]| Command::new(tool).args(args).current_dir(&root).status();
        match run(install) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => panic!("cannot run `{tool}` ({e})"),
            Ok(s) if !s.success() => panic!("`{tool} install` failed ({s})"),
            Ok(_) => {}
        }
        match run(build) {
            Ok(s) if s.success() => return,
            Ok(s) => panic!("frontend build with `{tool}` failed ({s})"),
            Err(e) => panic!("cannot run `{tool}` ({e})"),
        }
    }
    // No tool at all: the app is built with the interface of the last build, if there is one.
    std::fs::create_dir_all(root.join("ui/dist")).expect("create ui/dist");
    println!(
        "cargo:warning=no deno, npm or bun found: the interface (ui/) is NOT rebuilt, \
         the committed ui/dist is used"
    );
}

fn main() {
    build_frontend();
    tauri_build::build()
}
