# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-19

The first pre-release: a working desktop application, but file formats and
interfaces may still change before 1.0.

### Added

- A block editor for power schemes: sources, converters, loads, cables,
  protection (OR-ing diodes, hot-swap), junctions, custom blocks, groups and
  clones.
- The operating point: voltages, currents, powers, losses and the efficiency of
  every block and of the whole system, with a choice of the Voltaris solver or
  ngspice.
- Limits and weak-point analysis: exceeding a limit, a low margin, a low
  efficiency, a dominant loss, a single point of failure.
- Load profiles (constant, table, periodic, states), a timeline of energy and
  peaks, transient simulation with capacitances and inductances.
- Parameter ranges, scenarios and sweeps over a grid of values.
- Formulas in parameters, project variables, and references to values in text.
- Widgets on the schematic: charts, tables, text notes and report pages; export
  of the schematic or a page to PNG and SVG.
- An MCP server for an AI agent, with permissions, a project folder and a token.
- The interface, the tips and a long manual in English, Russian and Esperanto.
- Help in a separate window, opened from the top bar or with F1.
- Connector blocks with per-pin ratings, parallel load counts, and diode models
  fitted to measured forward-current and voltage points.
- Computed variables and formulas for limits, including reference updates on rename.
- Reliability analysis with minimal cut sets, injected open and short faults,
  downstream-first fuse opening and protection coordination checks.
- A portable Windows executable that uses the system WebView2 Runtime and can run without
  installing Voltaris.

### Changed

- Ideal defaults for built-in components, a fixed schematic grid with a visibility
  setting, port highlighting, and dragging groups by their tags.
- More detailed diagnostics, translated calculation messages and updated manuals.

### Fixed

- A worker crash is reported promptly even on systems that collect core dumps.
- Local project files are ignored by Git; the shared examples remain available.

### Notes

- The builds are unsigned.
- Rust 1.90 or later is required.
- ngspice is optional; without it the built-in solver is used and the tests that
  compare the engines are skipped.

[Unreleased]: https://github.com/zvladimir/Voltaris/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/zvladimir/Voltaris/releases/tag/v0.1.0
