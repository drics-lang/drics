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
| 2. Open to everyone | When Hardik says, after the 30-day checker differential ends and the backend part of gate G3 is met. It is a 0.9.x release, not a beta: there is no beta until every field of 1.0 is ready (PLAN.md, "The 1.0 scope", December 26, 2026) | Announced (Hacker News, r/ProgrammingLanguages, Lobsters); the documentation site, live since December 25 at https://drics.neodrics.com, is registered with Google | Yes |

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
| 7 | A "Roadmap to 1.0" project board, from docs/gates/G3.md | [Roadmap to 1.0](https://github.com/orgs/drics-lang/projects/1): public, linked to the repository; all 28 open issues, including 13 numbered roadmap tasks ([#17](https://github.com/drics-lang/drics/issues/17)–[#29](https://github.com/drics-lang/drics/issues/29)), each with steps and a "Done when" | Done (Dec 25) |
| 8 | 15–20 issues labelled `good first issue` or `help wanted`, each small and real | 15 posted from starter-issues.md: [#2](https://github.com/drics-lang/drics/issues/2)–[#16](https://github.com/drics-lang/drics/issues/16), 9 `good first issue` and 6 `help wanted` | Done (Dec 25) |

## The order to follow

**Maintainer and agents:** the roadmap tasks, one by one, in their numbers: Roadmap 01
([#17](https://github.com/drics-lang/drics/issues/17)) to Roadmap 13
([#29](https://github.com/drics-lang/drics/issues/29)). Each depends on the ones before it, and each
has its steps as a checklist and a "Done when".

**Contributors:** one starter issue at a time, in this order, from trying Drics to changing it:

1. Try it and report: [#13](https://github.com/drics-lang/drics/issues/13) (slow programs),
   [#7](https://github.com/drics-lang/drics/issues/7) (confusing errors),
   [#8](https://github.com/drics-lang/drics/issues/8) (`drics fmt`),
   [#9](https://github.com/drics-lang/drics/issues/9) (`drics build`)
2. Documentation: [#5](https://github.com/drics-lang/drics/issues/5) (the book),
   [#4](https://github.com/drics-lang/drics/issues/4) (`std` examples),
   [#15](https://github.com/drics-lang/drics/issues/15) (the reference)
3. Small code: [#10](https://github.com/drics-lang/drics/issues/10) (an example program),
   [#2](https://github.com/drics-lang/drics/issues/2) (the speed suite),
   [#16](https://github.com/drics-lang/drics/issues/16) (the fuzzer),
   [#6](https://github.com/drics-lang/drics/issues/6) (an editor grammar)
4. Other platforms: [#11](https://github.com/drics-lang/drics/issues/11) (Windows),
   [#12](https://github.com/drics-lang/drics/issues/12) (macOS)
5. Bigger pieces: [#3](https://github.com/drics-lang/drics/issues/3) (DricsBench in Java),
   [#14](https://github.com/drics-lang/drics/issues/14) (RFC 0014, stage 1)

The welcome message for contributors is in [welcome.md](welcome.md).

## Starter issues (the first draft list; the posted texts are in starter-issues.md)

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
