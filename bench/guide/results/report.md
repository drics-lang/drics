| Model | Prompt | Tier 1 first / feedback | Tier 2 first / feedback | All first / feedback | Median output tokens, first answer | Median total tokens to pass |
|---|---|---|---|---|---|---|
| haiku | Drics, README | 39/40 / 40/40 | 13/15 / 14/15 | 52/55 / 54/55 | 1,564 | 11,912 |
| haiku | Drics, compact guide (round 1) | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 1,529 | 5,793 |
| haiku | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 780 | 1,849 |
| sonnet | Drics, README | 38/40 / 40/40 | 15/15 / 15/15 | 53/55 / 55/55 | 623 | 10,917 |
| sonnet | Drics, compact guide (round 1) | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 654 | 4,837 |
| sonnet | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 268 | 1,329 |
| opus | Drics, README | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 580 | 10,868 |
| opus | Drics, compact guide (round 1) | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 590 | 4,707 |
| opus | Python, no guide | 40/40 / 40/40 | 15/15 / 15/15 | 55/55 / 55/55 | 608 | 1,658 |

| Model | Prompt | Output tokens, all calls | Total tokens, all calls | Median prompt tokens | Cost (USD, CLI estimate) |
|---|---|---|---|---|---|
| haiku | Drics, README | 161,591 | 758,960 | 10,301 | 0.20 |
| haiku | Drics, compact guide (round 1) | 162,639 | 395,979 | 4,097 | 0.13 |
| haiku | Python, no guide | 79,065 | 146,806 | 1,097 | 0.05 |
| sonnet | Drics, README | 56,030 | 651,251 | 10,282 | 2.94 |
| sonnet | Drics, compact guide (round 1) | 54,425 | 286,555 | 4,075 | 1.47 |
| sonnet | Python, no guide | 27,682 | 94,268 | 1,076 | 0.54 |
| opus | Drics, README | 58,096 | 631,391 | 10,278 | 5.75 |
| opus | Drics, compact guide (round 1) | 56,112 | 288,187 | 4,074 | 2.98 |
| opus | Python, no guide | 46,727 | 113,093 | 1,072 | 1.47 |

Failures (first try -> after feedback):
- haiku/Drics, README: first ['023-sum-file', '048-diff-lines', '052-event-scheduler'], after feedback ['048-diff-lines']
- sonnet/Drics, README: first ['019-column-total', '023-sum-file'], after feedback []
