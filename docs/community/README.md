# Opening Drics to contributors: the plan (proposed)

**Status: proposed, for Hardik's decision (December 25, 2026).** Nothing here is in effect yet. The
drafts in this folder become the repository's files (`CODE_OF_CONDUCT.md`, `GOVERNANCE.md`, a new
section of `CONTRIBUTING.md`) and the GitHub settings below are made only after his approval.

## Phases

| Phase | When | What | Announced |
|---|---|---|---|
| 0. Get ready | December 25–31, 2026 | The contributor kit below | No |
| 1. Private preview | About January 2, 2027: the 7-day fuzz clocks clean | Hardik invites 5–10 people he trusts to try Drics and open issues and pull requests | No: by invitation |
| 2. Public beta | About January 25, 2027: the 30-day checker differential ends and gate G3 is met (1.0.0-beta.1) | Announced (Hacker News, r/ProgrammingLanguages, Lobsters); the documentation site goes up and is registered with Google | Yes |

The dates follow the quality clocks (bench/timers/RUNNING.md), not the calendar: if a clock finds a
bug, its phase moves.

## Phase 0: the contributor kit

| # | Item | Draft | Needs Hardik because |
|---|---|---|---|
| 1 | Code of conduct: the Contributor Covenant 2.1 | [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) | It was an open decision; it names who enforces it |
| 2 | Governance: who decides what | [GOVERNANCE.md](GOVERNANCE.md) | It describes his role |
| 3 | Contributor sign-off (DCO) and the rules for AI-assisted pull requests | [contributing-additions.md](contributing-additions.md) | It is a rule for every contributor |
| 4 | Branch protection on `main`: pull requests only, CI green, his review, no force-push | (a setting) | Security and CI settings |
| 5 | Require approval before CI runs on a first-time contributor's pull request | (a setting) | Protects the free CI minutes and the runners |
| 6 | Discussions on, with categories: Q&A, Ideas, Show and tell | (a setting) | A public space |
| 7 | A "Roadmap to 1.0" project board, from docs/gates/G3.md | (a board) | Public content |
| 8 | 15–20 issues labelled `good first issue` or `help wanted`, each small and real | listed below | Public content |

## Starter issues (draft list)

- Speed suite: a program for an area it does not cover yet, in all five languages
- DricsBench: port tasks to a language not yet compared (for example Java or Kotlin), using the Python references
- Documentation: a worked example for each `std` module that has none in docs/api/
- Documentation: proofread a chapter of docs/book/ for a reader new to effects
- Editors: a syntax-highlighting grammar for Drics (TextMate or tree-sitter), for VS Code and others
- Diagnostics: find an error message that confused you and propose a better one (with the code)
- `drics fmt`: a program it formats in a surprising way
- Native: a program `drics build` refuses, reduced to the smallest example
- Examples repository: a small, real program (a CLI tool, a log filter, a static-site step)
- RFC 0013 stage 1: profile the `map` program and report where the time goes
- Windows: run the test suite on Windows and report what fails
- macOS: the same on a Mac (Apple silicon and Intel)
