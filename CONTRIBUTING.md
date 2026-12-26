# Contributing to Drics

Thank you for helping. Drics is maintained by one person with AI agents, so the process is short
and every rule below exists to keep the language trustworthy.

## Before you start

- **What to work on:** [docs/TASKS.md](docs/TASKS.md) lists every task to 1.0, in order, with its
  status and a full description. Take the next `todo` task whose dependencies are done, and follow
  "How to take a task" there.
- **Bugs:** open an issue with the bug form. A program of a few lines that shows the problem, and
  the output of `drics --version`, is the most useful thing you can send.
- **Security problems:** never in a public issue. See [SECURITY.md](SECURITY.md).
- **Language changes** (syntax, typing or effect rules, new error codes, new names in the prelude)
  start as an RFC: copy [rfcs/0000-template.md](rfcs/0000-template.md) and open a pull request with
  it. Do not write the code first; the RFC may change it.
- **Docs fixes and small bug fixes** can go straight to a pull request.

## Build and test

```sh
cargo build --release
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -q -- test examples/shop.drc
```

All four must pass. Crates are vendored (`vendor/`) and builds work offline; do not add a crate
in a pull request, but say in the issue which one you need.

## Rules for every change

- One concern per pull request, with a test for every behavior change. A language change has a
  test in `tests/language.rs`; a new error code has a row in the README's diagnostics table and in
  `docs/reference/diagnostics.md`.
- Never delete, weaken or skip a test to make CI pass. If a test is wrong, say so in the pull
  request. If you add tests, raise `tests/.test-count` to the new total; it never goes down.
- Every diagnostic has a stable code that is never reused, a clear message and, where possible,
  a fix.
- A code example in `docs/book/` or `docs/reference/` is run by CI (`check_book.py`,
  `check_reference.py`), so write examples that really run.
- Every pull request that is merged updates the documents its change affects (the guide, the
  Reference, the Book, the API pages, the README) and adds a line to
  [CHANGELOG.md](CHANGELOG.md), under "Unreleased", in the same pull request.

## Sign your commits (DCO)

Every commit in a pull request ends with a line

    Signed-off-by: Your Name <you@example.com>

(`git commit -s` adds it). It certifies the [Developer Certificate of Origin](https://developercertificate.org/):
that you wrote the change or have the right to submit it under the project's license. There is no
contributor license agreement to sign. The `dco` check on each pull request looks for the line.

## AI-assisted contributions

Drics is itself built with AI agents, and AI-assisted pull requests are welcome, on these terms:

- **You are responsible for it.** You have read every line, you understand it, and you can answer
  review questions about it. "The AI wrote it" is not an answer.
- **You ran the checks** in "Build and test" above, and the pull request says what you ran.
- **Say so.** Mention in the pull request that an AI assistant helped, and with which parts.
- **Small and focused,** like any pull request: one concern, with tests. Large generated changes
  with no issue or RFC behind them are closed.
- Your assistant follows [AGENTS.md](AGENTS.md), as ours do.

## Conduct and decisions

Everyone follows the [code of conduct](CODE_OF_CONDUCT.md). Who decides what, and how a change is
accepted, is in [GOVERNANCE.md](GOVERNANCE.md).

## The trusted base

These need the maintainer's explicit approval, and are recorded in
[docs/APPROVALS.md](docs/APPROVALS.md): typing and effect rules and anything in
`docs/CORE_CALCULUS.md`, the effect label of any built-in (`src/builtins.rs`), CI configuration and
`tests/.test-count`, public syntax, error codes and messages, anything security-related, and any new
name in the prelude (new types and functions go in a `std.` module).

AI agents working on Drics follow [AGENTS.md](AGENTS.md), which says the same in more detail.

## License

By contributing you agree that your contribution is licensed under the Apache License 2.0, the
license of the project ([LICENSE](LICENSE)).
