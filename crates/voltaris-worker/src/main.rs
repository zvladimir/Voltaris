//! Standalone worker binary. The application itself runs the same code with `--worker`.

fn main() -> std::process::ExitCode {
    voltaris_worker::run()
}
