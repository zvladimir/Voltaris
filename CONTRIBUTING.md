# Contributing

**English** · [Русский](CONTRIBUTING.ru.md) · [Esperanto](CONTRIBUTING.eo.md)

Thanks for taking a look at Voltaris.

## Reporting a bug

Open an issue with:

- what you did and what you expected,
- the project file if the bug needs one (remove anything private first),
- the operating system, the Voltaris version and, for simulation problems, the engine
  (built-in or ngspice),
- the log from `voltaris-ui.log` if the interface is involved.

A minimal project (`*.voltaris`) that shows the problem is the most useful report.

## Sending a change

1. Fork the repository and create a branch.
2. Keep the change focused. Add a test for a bug fix or a new rule; the Rust crates and the
   interface have unit tests (`cargo test`, `deno task test`).
3. Run the same checks as CI (see [README](README.md#tests-and-checks)):

   ```sh
   VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check
   VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings
   VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace
   deno task typecheck
   deno task test
   ```

4. If you changed `ui/`, rebuild it (`deno task build` or `npm run build`): `ui/dist` is checked
   in so the app builds without a JavaScript toolchain.
5. Open a pull request with a short description of the problem and the solution.

By contributing, you agree that your contribution is licensed under the MIT License (see
[LICENSE](LICENSE)).
