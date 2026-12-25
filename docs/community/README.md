# Opening Drics to contributors: the plan

**Status: Phase 0 approved by Hardik on December 25, 2026** ("yes approve both, continue";
docs/APPROVALS.md), with the private preview moved to about January 4–5. The code of conduct,
[GOVERNANCE.md](../../GOVERNANCE.md) and the new sections of [CONTRIBUTING.md](../../CONTRIBUTING.md)
are in effect.

## Phases

| Phase | When | What | Announced |
|---|---|---|---|
| 0. Get ready | December 25–31, 2026 | The contributor kit below | No |
| 1. Private preview | About January 4–5, 2027: 0.9.26 frozen by December 28, then 7 days of clean fuzz clocks | Hardik invites 5–10 people he trusts to try Drics and open issues and pull requests; invitation, setup and known gaps drafted in [preview.md](preview.md) | No: by invitation |
| 2. Public beta | About January 25, 2027: the 30-day checker differential ends and gate G3 is met (1.0.0-beta.1) | Announced (Hacker News, r/ProgrammingLanguages, Lobsters); the documentation site goes up and is registered with Google | Yes |

The dates follow the quality clocks (bench/timers/RUNNING.md), not the calendar: if a clock finds a
bug, its phase moves.

## Phase 0: the contributor kit

| # | Item | Where | Status |
|---|---|---|---|
| 1 | Code of conduct: the Contributor Covenant 2.1 | [CODE_OF_CONDUCT.md](../../CODE_OF_CONDUCT.md) | Done |
| 2 | Governance: who decides what | [GOVERNANCE.md](../../GOVERNANCE.md) | Done |
| 3 | Contributor sign-off (DCO) and the rules for AI-assisted pull requests | [CONTRIBUTING.md](../../CONTRIBUTING.md), check `.github/workflows/dco.yml` | Done |
| 4 | Branch protection on `main`: pull requests only, CI green, his review, no force-push | Ruleset "Protect main": PR with 1 approval, checks `check (ubuntu-latest)`, `check (windows-latest)`, `capabilities`; no deletion or force-push; bypass: Repository admin and Deploy keys | Done (Dec 25) |
| 5 | Require approval before CI runs on a first-time contributor's pull request | Settings > Actions; workflow tokens read-only | Done (Dec 25) |
| 6 | Discussions on, with categories: Q&A, Ideas, Show and tell | Also GitHub's Announcements, General and Polls | Done (Dec 25) |
| 7 | A "Roadmap to 1.0" project board, from docs/gates/G3.md | (a board) | Public content |
| 8 | 15–20 issues labelled `good first issue` or `help wanted`, each small and real | 15 texts ready in starter-issues.md; to post | Public content |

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
