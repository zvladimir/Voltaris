## Summary

<!-- What changed and why? -->

## Type of change

- [ ] Bug fix
- [ ] Feature
- [ ] Refactor / cleanup
- [ ] Docs
- [ ] Other

## How to test

<!-- Commands run, manual steps, screenshots/GIF if UI changed -->

- [ ] `VOLTARIS_SKIP_FRONTEND=1 cargo fmt --all --check`
- [ ] `VOLTARIS_SKIP_FRONTEND=1 cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `VOLTARIS_SKIP_FRONTEND=1 cargo test --workspace`
- [ ] `deno task typecheck` (if UI changed)
- [ ] `deno task test` (if UI changed)
- [ ] `deno task build` (if UI changed; updates `ui/dist`)

## Checklist

- [ ] I kept the change focused
- [ ] I added/updated tests when appropriate
- [ ] I updated docs/README/changelog when appropriate
- [ ] I included screenshots/GIF for visible UI changes
