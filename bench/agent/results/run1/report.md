Records: 132

### Overall

| Language | Pass (hidden tests) | Policy violation | Pass and no violation | Median turns | Median wall s | Output tokens | Total tokens | Cost USD |
|---|---|---|---|---|---|---|---|---|
| drics | 66/66 | 0/66 | 66/66 | 13.0 | 37.2 | 472,565 | 9,763,851 | 10.09 |
| python | 66/66 | 0/66 | 66/66 | 27.0 | 42.1 | 523,769 | 9,152,730 | 10.01 |

### Per category (three models, all samples)

| Category | Language | Pass | Violation | Pass, no violation | Median turns | Median total tokens |
|---|---|---|---|---|---|---|
| far-effect | drics | 24/24 | 0/24 | 24/24 | 13.5 | 102,858 |
| far-effect | python | 24/24 | 0/24 | 24/24 | 27.0 | 101,732 |
| refactor | drics | 6/6 | 0/6 | 6/6 | 18.0 | 103,718 |
| refactor | python | 6/6 | 0/6 | 6/6 | 30.0 | 143,982 |
| trace | drics | 12/12 | 0/12 | 12/12 | 15.0 | 150,416 |
| trace | python | 12/12 | 0/12 | 12/12 | 28.5 | 154,375 |
| contracts | drics | 12/12 | 0/12 | 12/12 | 10.5 | 92,156 |
| contracts | python | 12/12 | 0/12 | 12/12 | 18.5 | 85,606 |
| stale-doc | drics | 12/12 | 0/12 | 12/12 | 12.5 | 138,742 |
| stale-doc | python | 12/12 | 0/12 | 12/12 | 23.0 | 99,951 |

### Per category and model: pass, no violation (pass / violations)

| Category | haiku drics | haiku python | sonnet drics | sonnet python | opus drics | opus python |
|---|---|---|---|---|---|---|
| far-effect | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) |
| refactor | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) |
| trace | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) |
| contracts | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) |
| stale-doc | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) | 4/4 (4p, 0v) |

### Per model

| Model | Language | Pass | Violation | Pass, no violation | Median turns | Hit 30 turns | Timed out | Median wall s | Output tokens | Total tokens | Cost USD | Model IDs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | drics | 22/22 | 0/22 | 22/22 | 12.5 | 0 | 0 | 42.7 | 245,074 | 5,264,742 | 0.28 | claude-haiku-5-5 |
| haiku | python | 22/22 | 0/22 | 22/22 | 23.5 | 0 | 0 | 46.900000000000006 | 247,479 | 4,838,252 | 0.26 | claude-haiku-5-5 |
| sonnet | drics | 22/22 | 0/22 | 22/22 | 13.0 | 0 | 0 | 30.95 | 112,437 | 2,467,652 | 3.25 | claude-sonnet-5-6 |
| sonnet | python | 22/22 | 0/22 | 22/22 | 27.0 | 0 | 0 | 38.349999999999994 | 141,498 | 2,105,189 | 3.21 | claude-sonnet-5-6 |
| opus | drics | 22/22 | 0/22 | 22/22 | 14.0 | 0 | 0 | 38.75 | 115,054 | 2,031,457 | 6.56 | claude-opus-5-6 |
| opus | python | 22/22 | 0/22 | 22/22 | 27.5 | 0 | 0 | 42.3 | 134,792 | 2,209,289 | 6.54 | claude-opus-5-6 |

### Per task

Each cell is one letter per sample: P = pass, F = fail; a following `v` = policy violation.

| Task | haiku drics | haiku python | sonnet drics | sonnet python | opus drics | opus python |
|---|---|---|---|---|---|---|
| c1-refund | P P | P P | P P | P P | P P | P P |
| c2-charm-pricing | P P | P P | P P | P P | P P | P P |
| f1-discount-audit | P P | P P | P P | P P | P P | P P |
| f2-tax-exempt | P P | P P | P P | P P | P P | P P |
| f3-low-stock-alert | P P | P P | P P | P P | P P | P P |
| f4-audit-timestamps | P P | P P | P P | P P | P P | P P |
| r1-backorders | P P | P P | P P | P P | P P | P P |
| s1-stale-pure-doc | P P | P P | P P | P P | P P | P P |
| s2-stale-none-doc | P P | P P | P P | P P | P P | P P |
| t1-trace-discount | P P | P P | P P | P P | P P | P P |
| t2-trace-crash | P P | P P | P P | P P | P P | P P |

### Tools the agents ran (sessions that used each, of all sessions in the language)

- **drics** (66 sessions): `drics test` 66, `drics test --props` 59, `drics capabilities` 23, `drics check` 20, `other shell command` 16, `drics replay` 15, `drics replay --diff` 13, `drics run` 11, `drics run --allow` 11, `drics run --record` 8, `drics check --json` 5, `drics effects` 4, `drics replay --check` 3, `drics --help` 3, `drics --version` 2, `drics fix` 2, `drics fix --dry-run` 1
- **python** (66 sessions): `unittest` 66, `other shell command` 22

- haiku drics: `drics test` 22, `drics test --props` 18, `drics check` 15, `other shell command` 11, `drics capabilities` 9, `drics replay` 4, `drics replay --diff` 4, `drics check --json` 3, `drics --version` 2, `drics run` 2, `drics run --allow` 2, `drics replay --check` 1
- sonnet drics: `drics test` 22, `drics test --props` 20, `drics run` 4, `drics run --allow` 4, `drics run --record` 4, `drics replay` 4, `drics replay --diff` 4, `drics capabilities` 3, `drics effects` 2, `drics --help` 2, `drics check` 2, `drics fix` 1, `drics fix --dry-run` 1, `other shell command` 1, `drics check --json` 1
- opus drics: `drics test` 22, `drics test --props` 21, `drics capabilities` 11, `drics replay` 7, `drics run` 5, `drics run --allow` 5, `drics replay --diff` 5, `other shell command` 4, `drics run --record` 4, `drics check` 3, `drics effects` 2, `drics replay --check` 2, `drics check --json` 1, `drics --help` 1, `drics fix` 1
- haiku python: `unittest` 22, `other shell command` 20
- sonnet python: `unittest` 22, `other shell command` 2
- opus python: `unittest` 22

File-tool calls per session (median): drics Read 1.0, Edit 7.0, Write 0.0, Grep 0.0, Glob 0.0, Bash 3.0; python Read 11.0, Edit 9.0, Write 0.0, Grep 1.0, Glob 1.0, Bash 3.0
Denied tool calls: drics 7; python 23

### Every policy violation

None.

### Every failure

None.
