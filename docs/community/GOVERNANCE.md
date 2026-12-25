# Governance (draft)

**Draft, not in effect** (see [README.md](README.md)).

## Who decides

Drics is developed by Neodrics Technologies. **Hardik is the maintainer and has the final say** on
every change, as in the early years of Python. He builds Drics with AI agents, which implement and
propose; only his own words approve (docs/APPROVALS.md records every decision, with his words).

## How a change is decided

| Change | How |
|---|---|
| A bug fix, a test, documentation | A pull request; reviewed and merged by the maintainer |
| A new feature in the tools or `std` | An issue first, then a pull request |
| The language itself, its typing or effect rules, error codes, the prelude | An RFC from [rfcs/0000-template.md](../../rfcs/0000-template.md), discussed in the open, accepted or rejected by the maintainer with his reasons recorded |
| Security, CI, releases, signing | The maintainer only (the trusted base, AGENTS.md) |

The language is frozen until 1.0 except for what the standard library needs or the maintainer
approves, so most RFCs before 1.0 will be about the library and the tools.

## Becoming a maintainer

Contributors who have made sustained, careful contributions may be invited to review pull requests
in an area (CODEOWNERS). The maintainer decides; the list is kept in `.github/CODEOWNERS`.

## Changing this document

Only the maintainer changes it, in a pull request that says why.
