# Voltaris

**English** · [Русский](README.ru.md) · [Esperanto](README.eo.md)

[![CI](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml/badge.svg)](https://github.com/zvladimir/Voltaris/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Release](https://img.shields.io/github/v/release/zvladimir/Voltaris?include_prereleases)](https://github.com/zvladimir/Voltaris/releases)

Desktop tool for **system-level power-tree design and analysis** (cars, satellites, servers, embedded/PCB power systems).
Draw sources, converters, protections and loads as a block schematic, then calculate operating points, run transient simulations, sweep parameters, and inspect weak points.

> Voltaris models power distribution at block level. It is not a replacement for detailed component-level SPICE design.

![Voltaris — schematic editor and calculation results](docs/screenshots/screenshot-1.png)

<details>
<summary>More screenshots</summary>

![Voltaris screenshot 2](docs/screenshots/screenshot-2.png)

![Voltaris screenshot 3](docs/screenshots/screenshot-3.png)

</details>

## Why Voltaris

- **See the whole power tree**, not only one converter.
- **One project, multiple checks**: static operating point, transient behavior, scenarios/sweeps.
- **Practical engineering workflow**: editable block model, analysis findings, exportable/shareable project files.

## Features

- **Block schematic editor** for power systems: sources, converters, loads, protections, junctions, wires.
- **Operating point calculation**: node voltages, branch currents, losses, and efficiency across the whole tree.
- **Transient simulation** with the built-in solver ([`voltaris-solver`](https://github.com/zvladimir/voltaris-solver)) or optional ngspice.
- **Scenarios, parameter sweeps, and load timelines** to compare operating conditions.
- **Weak-point analysis** based on simulation/calculation results.
- **MCP server (optional)**: an AI agent can read/calculate/edit the currently open project through tools, with changes visible in the app and undoable.
- **Project files**: `.voltaris` (RON) projects; ready-to-open examples in [`examples/`](examples/README.md).
- **Localized UI/help**: English, Russian, Esperanto.

## Download (recommended)

Download Voltaris from **[GitHub Releases](https://github.com/zvladimir/Voltaris/releases/latest)**. All builds run without installing Voltaris.

- **Windows x64** — run the `.exe` directly. Requires Microsoft Edge WebView2 Runtime.
- **Linux x86_64** — choose the `.AppImage` (FUSE 2) or the plain binary (WebKitGTK 4.1 and GTK 3). Run `chmod +x FILE` with the downloaded file name, then launch it with `./FILE`.
- **macOS (Apple Silicon and Intel)** — unzip the universal `.zip` and open `Voltaris.app`.

`SHA256SUMS` contains checksums for all four downloads. Windows and macOS may ask for confirmation on first launch. The macOS app is not notarized.

## Quick start

1. Download a release (or build from source below).
2. Launch Voltaris.
3. Open an example project: [`examples/rover.voltaris`](examples/rover.voltaris).
4. Run a calculation (operating point), then try transient/scenario/sweep tools.

More examples: [`examples/README.md`](examples/README.md).

## MCP integration (optional)

Voltaris includes a local MCP server for agent tooling (e.g. Claude Code) that works on the **same open project state** as the desktop window.

- Runs locally on `127.0.0.1` (localhost only).
- Protected by a bearer token.
- Access modes: `ReadOnly`, `ReadCalculate`, `Edit`.
- File open/save can be restricted to a configured project folder.
- Enable/configure it in the app settings (MCP section).

To connect an agent (Claude Code): open **Settings -> MCP**, enable the server, then copy the generated command shown there (it already includes the local URL and token).

## Status and limitations (v0.1)

Voltaris is an early desktop release (Tauri 2 + Rust core + React UI), version **0.1.0**.

- File formats and internal interfaces may change before `1.0`.
- Builds may be unsigned (OS warnings are expected).
- ngspice is optional; the built-in solver is used by default.
- The model is block-level/system-level (not detailed semiconductor/component SPICE modeling).
- Large models are supported, but performance depends on project size and selected analysis.

## Build from source

### Requirements

- **Rust** 1.90+ ([rustup](https://rustup.rs))
- **Tauri 2 system libraries** for your platform: [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)
- **One JS toolchain** for the UI build: Deno 2 (recommended), or Node.js + npm, or Bun
- **ngspice** (optional, for engine comparison/tests that use ngspice)

Debian/Ubuntu packages for Tauri:

```sh
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev \
    libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev
```

### Run (dev)

```sh
git clone https://github.com/zvladimir/Voltaris.git
cd Voltaris
cargo run
```

On first build, `src-tauri/build.rs` builds `ui/` using the first available tool (`deno`, `npm`, or `bun`) and embeds the result.
If no JS toolchain is installed, the app can still be built from the checked-in `ui/dist`.

### Release build

```sh
cargo build --release          # binary: target/release/voltaris
npm run tauri build            # installers via Tauri CLI (package.json)
```

## Tests and checks

Same commands as CI:

```sh
# Rust
VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check
VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings
VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace

# UI (Deno 2)
deno install --frozen
deno task typecheck
deno task test
deno task build
```

`VOLTARIS_SKIP_FRONTEND=1` skips rebuilding the UI during Rust builds.
On Windows PowerShell: `$env:VOLTARIS_SKIP_FRONTEND = "1"`.

## Project layout

```text
crates/      Rust workspace crates (model, solver integration, engine, analysis, MCP, ...)
src-tauri/   Desktop app (Tauri commands/window/build script)
ui/          React + TypeScript frontend
examples/    Example .voltaris projects
```

## Crates (for developers)

| Crate | Purpose |
| --- | --- |
| `voltaris-model` | Project model: blocks, ports, wires, formulas |
| `voltaris-solver` | Standalone circuit solver (separate repo): [zvladimir/voltaris-solver](https://github.com/zvladimir/voltaris-solver) |
| `voltaris-circuit` | Project -> circuit translation |
| `voltaris-ngspice` | Optional ngspice backend (netlist/process/output parsing) |
| `voltaris-engine` | Calculation layer: results, checks, engine selection, sweep/run types |
| `voltaris-analysis` | Weak-point analysis |
| `voltaris-jobs`, `voltaris-worker` | Job manager and worker processes |
| `voltaris-project` | Project file format (RON) and migrations |
| `voltaris-library` | Component library |
| `voltaris-core` | Application facade used by UI/MCP/Tauri |
| `voltaris-mcp` | MCP server for agent tools over the open project |
| `voltaris-bench` | Benchmarks and examples |

`voltaris-solver` is a pinned git dependency (see `[workspace.dependencies]` in `Cargo.toml`), so a fresh clone does not need a sibling checkout.

## Contributing

Issues and pull requests are welcome.

- Bugs/features: [GitHub Issues](https://github.com/zvladimir/Voltaris/issues)
- Contribution guide: [CONTRIBUTING.md](CONTRIBUTING.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)

## Security

If you find a security issue (including MCP/local-server related issues), please see [SECURITY.md](SECURITY.md).

## License

Licensed under the **MIT License**. See [LICENSE](LICENSE).
