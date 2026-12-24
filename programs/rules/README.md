# rules: a pricing and risk rule engine in Drics

One of the three G0 programs ([docs/gates/G0.md](../../docs/gates/G0.md)). It tests enums, function
values and effect variables in a program larger than one function.

```sh
cargo build --release
target/release/drics test programs/rules/rules.drc
target/release/drics run  programs/rules/rules.drc
VERBOSE=1 target/release/drics run programs/rules/rules.drc             # log through the effectful observer
RULES=programs/rules/bad_rules.txt target/release/drics run programs/rules/rules.drc   # a parse error
```

`RULES` and `ORDERS` default to `programs/rules/rules.txt` and `programs/rules/orders.txt`, so run
these from the repository root.

## Rule syntax

```
# comment
rule NAME [priority N]
  when CONDITION
  then ACTION, ACTION, ...
end
```

- Conditions: `field == value` (also `!=`, `<`, `<=`, `>`, `>=`; ordering works on numbers only),
  `field in [v1, v2]`, `field exists`, `check NAME` (a custom check written in Drics),
  `not C`, `C and C`, `C or C`, and parentheses. `not` binds tighter than `and`, and `and` tighter
  than `or`.
- Values: integers, `"text"`, `true`, `false`. Money is in cents.
- Actions: `discount 10%` (of the subtotal), `discount 500` (flat), `fee 250`, `flag NAME`,
  `set field = value` (later rules see the new value), and `stop` (no later rule runs).
- Rules run from the highest priority down; equal priorities keep their order in the file.
- A field set by more than one rule is reported as a conflict before evaluation, and the trace
  notes each override.

Orders are one per line, as `field=value` pairs; `id` and `total` are required, and an unquoted
word is a string: `id=A1 total=12500 tier=gold new_customer=false`.

## Design

| Part | Functions |
|---|---|
| Lexer (line and column for every token) | `tokenize_line`, `tokenize` |
| Recursive-descent parser with clear errors | `parse_rules`, `parse_rule`, `parse_or` / `parse_and` / `parse_unary`, `parse_action`, `parse_orders` |
| Pure evaluator with a trace | `run_rules`, `test_cond`, `evaluate` |
| Effect-polymorphic helpers | `run_rules`, `process_all` (observer `Fn(TraceEntry) uses e`), `tally` (`Fn(Outcome) -> Int uses e`) |
| Conflict detection | `find_conflicts` |
| Custom checks as function values | `Check`, `standard_checks`, the `Custom` condition |
| Driver (`uses File, Io, Env`) | `main` |

`evaluate` is `run_rules` with the pure observer `quiet`, so the checker accepts it with no `uses`.
`main` passes the same helper `log_entry` (`uses Io`) when `VERBOSE=1`. `tally` is called with an
effectful function literal that prints, and with pure ones.
