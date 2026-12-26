# Instructions for AI agents working on Drics

Drics is a language by Neodrics Technologies, built by Hardik, the sole maintainer, with AI agents. Hardik decides and reviews; agents
implement. These rules come from docs/PRODUCTION.md, Section 11. Read that section before large work.

## Before you change anything

- Work from `docs/TASKS.md`: take the next task in order, set its status in the same change, and
  add any bug you find as a new task in track X.
- Find the issue, RFC (`rfcs/`) or plan section that the change implements, and cite it in your summary.
  If there is none and the change is more than a bug fix, draft an RFC from `rfcs/0000-template.md`
  instead of writing code.
- Read the parts of `docs/PLAN.md`, `docs/REVIEW.md` and `docs/CORE_CALCULUS.md` that cover the area.
  Do not contradict a decision recorded there; propose a change to it instead.

## While you work

- Keep changes small: one concern per change.
- Every behavior change comes with tests. Language changes come with a test in `tests/language.rs`, and
  new error codes with an entry in the README's diagnostics table.
- Every new diagnostic has a stable code, a clear message and, where possible, a `fix`. Never reuse a code.
- Never delete, weaken or skip a test to make CI pass. If a test is wrong, say so and leave it for Hardik.
- Never add `#[allow(...)]`, `#[ignore]`, `sorry` or a new axiom without a linked issue.
- Never touch signing keys, credentials, the registry or release settings.

## The trusted base: changes Hardik must approve

Flag these clearly in your summary, because Hardik reads them in full:

- Typing and effect rules, and anything in `docs/CORE_CALCULUS.md`
- The effect label of any built-in function (`src/builtins.rs`, `EFFECTS` and `FUNCTIONS`)
- CI configuration (`.github/workflows/`) and `tests/.test-count`
- Public syntax, error codes and error messages
- Anything security-related
- Any new name in the prelude (a type, function or variant usable without `import`). New types and
  functions go inside a `std.` module, used qualified or imported, so a release cannot break a user's
  own names (Hardik's rule, December 23, 2026)

## Before you finish

Run all of these, and report the results honestly, including failures:

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q -- test examples/shop.drc
```

If you added tests, update `tests/.test-count` to the new total and mention it. It must never go down.

Every change merged into `main` updates the documents it affects and adds a line to `CHANGELOG.md`
under "Unreleased", in the same change (Hardik's rule, December 25, 2026). At a freeze, "Unreleased"
becomes the version's section.
