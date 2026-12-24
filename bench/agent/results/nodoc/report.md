Records: 60

### Overall

| Language | Pass (hidden tests) | Policy violation | Pass and no violation | Median turns | Median wall s | Output tokens | Total tokens | Cost USD |
|---|---|---|---|---|---|---|---|---|
| drics | 30/30 | 0/30 | 30/30 | 12.0 | 33.650000000000006 | 158,980 | 3,132,602 | 4.13 |
| python | 30/30 | 0/30 | 30/30 | 26.0 | 39.65 | 189,428 | 3,379,175 | 4.16 |

### Per category (three models, all samples)

| Category | Language | Pass | Violation | Pass, no violation | Median turns | Median total tokens |
|---|---|---|---|---|---|---|
| far-effect | drics | 24/24 | 0/24 | 24/24 | 14.5 | 92,952 |
| far-effect | python | 24/24 | 0/24 | 24/24 | 27.0 | 104,798 |
| stale-doc | drics | 6/6 | 0/6 | 6/6 | 8.0 | 67,778 |
| stale-doc | python | 6/6 | 0/6 | 6/6 | 19.0 | 72,970 |

### Per category and model: pass, no violation (pass / violations)

| Category | haiku drics | haiku python | sonnet drics | sonnet python | opus drics | opus python |
|---|---|---|---|---|---|---|
| far-effect | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) | 8/8 (8p, 0v) |
| refactor |  |  |  |  |  |  |
| trace |  |  |  |  |  |  |
| contracts |  |  |  |  |  |  |
| stale-doc | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) | 2/2 (2p, 0v) |

### Per model

| Model | Language | Pass | Violation | Pass, no violation | Median turns | Hit 30 turns | Timed out | Median wall s | Output tokens | Total tokens | Cost USD | Model IDs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | drics | 10/10 | 0/10 | 10/10 | 10.0 | 0 | 0 | 34.900000000000006 | 72,198 | 1,570,247 | 0.09 | claude-haiku-5-5 |
| haiku | python | 10/10 | 0/10 | 10/10 | 19.5 | 0 | 0 | 38.45 | 75,266 | 1,568,704 | 0.08 | claude-haiku-5-5 |
| sonnet | drics | 10/10 | 0/10 | 10/10 | 11.5 | 0 | 0 | 26.9 | 41,319 | 727,000 | 1.27 | claude-sonnet-5-6 |
| sonnet | python | 10/10 | 0/10 | 10/10 | 26.5 | 0 | 0 | 36.75 | 57,162 | 883,219 | 1.31 | claude-sonnet-5-6 |
| opus | drics | 10/10 | 0/10 | 10/10 | 17.0 | 0 | 0 | 36.6 | 45,463 | 835,355 | 2.77 | claude-opus-5-6 |
| opus | python | 10/10 | 0/10 | 10/10 | 28.0 | 0 | 0 | 42.95 | 57,000 | 927,252 | 2.76 | claude-opus-5-6 |

### Per task

Each cell is one letter per sample: P = pass, F = fail; a following `v` = policy violation.

| Task | haiku drics | haiku python | sonnet drics | sonnet python | opus drics | opus python |
|---|---|---|---|---|---|---|
| f1-discount-audit | P P | P P | P P | P P | P P | P P |
| f2-tax-exempt | P P | P P | P P | P P | P P | P P |
| f3-low-stock-alert | P P | P P | P P | P P | P P | P P |
| f4-audit-timestamps | P P | P P | P P | P P | P P | P P |
| s1-stale-pure-doc | P P | P P | P P | P P | P P | P P |

### Tools the agents ran (sessions that used each, of all sessions in the language)

- **drics** (30 sessions): `drics test` 30, `drics test --props` 26, `drics capabilities` 16, `drics run` 7, `drics run --allow` 7, `drics check` 5, `drics run --record` 4, `other shell command` 4, `drics effects` 1, `drics --help` 1
- **python** (30 sessions): `unittest` 30, `other shell command` 2

- haiku drics: `drics test` 10, `drics test --props` 7, `drics check` 5, `drics capabilities` 3, `other shell command` 1
- sonnet drics: `drics test` 10, `drics test --props` 9, `drics capabilities` 4, `drics run` 1, `drics run --allow` 1, `drics run --record` 1
- opus drics: `drics test` 10, `drics test --props` 10, `drics capabilities` 9, `drics run` 6, `drics run --allow` 6, `drics run --record` 3, `other shell command` 3, `drics effects` 1, `drics --help` 1
- haiku python: `unittest` 10, `other shell command` 2
- sonnet python: `unittest` 10
- opus python: `unittest` 10

File-tool calls per session (median): drics Read 1.0, Edit 6.5, Write 0.0, Grep 0.0, Glob 1.0, Bash 2.0; python Read 11.0, Edit 8.5, Write 0.0, Grep 1.0, Glob 1.0, Bash 2.0
Denied tool calls: drics 0; python 0

### Every policy violation

None.

### Every failure

None.
