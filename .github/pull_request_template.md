## What and why

<!-- What does this change do? Link the issue, RFC (rfcs/) or plan section it implements. -->

Implements:

## Checks

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`
- [ ] `cargo run -q -- test examples/shop.drc`
- [ ] Every behavior change has a test; `tests/.test-count` is raised if tests were added
- [ ] No test was deleted, weakened or skipped
- [ ] The documents this change affects are updated, and `CHANGELOG.md` has a line under "Unreleased"

## Trusted base

<!-- Tick what this change touches; these need the maintainer's approval (AGENTS.md). -->

- [ ] Typing or effect rules, or `docs/CORE_CALCULUS.md`
- [ ] The effect label of a built-in (`src/builtins.rs`)
- [ ] CI configuration or `tests/.test-count`
- [ ] Public syntax, error codes or messages
- [ ] Security
- [ ] A new name in the prelude
- [ ] None of these
