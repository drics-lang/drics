# Plan for Drics 0.9: fix, cut cost, add modules, then test again (December 22, 2026)

Source: Run 8 (`bench/multi/RESULTS.md`), Run 7 (`bench/agent/RESULTS.md`),
`docs/research/language-landscape-2026.md`. Hardik approved this order on December 22, 2026.

## What the results say

| Finding | Evidence | Cause |
|---|---|---|
| Drics costs 2.6–3.1× Python's tokens to reach passing code | Run 8 | the guide is in every prompt (about 4.2k tokens against 1.1k for the others); answers are longer, and haiku thinks longer |
| Drics code is 1.57× Python's size (Rust is 1.47×) | Run 8, token density | not yet broken down by cause: big integers (055), no regular expressions, explicit `Result` handling, contracts? |
| Drics is slowest at run time | Run 8, speed | tree-walking interpreter |
| 4 first-try failures, all static rejections | Run 8 | E101's fix for a `Result` used as an `Option` points the wrong way (019); `a == not b` does not parse (004); a missing `Ok(...)`; `!` used instead of `not` |
| On 600–800-line codebases agents make no effect mistakes in either language | Run 7 | everything fits on screen; one file; no module boundaries |
| No modules | Run 7 | a 584-line single file; RFC 0009 approved |

## Work, in order (blocking work first)

**Step 1: correctness bugs** (code)
- E101 for a `Result` handled with `Some` and `None`: say it is a `Result`, and suggest `Ok` and `Err` patterns or `.ok()`.
- Look at the fix text of every Option/Result mix-up the same way.
- `a == not b`: parse it, or give a clear error with the fix `a == (not b)`.
- `!` used instead of `not`: make sure L007's fix is machine-applicable.

**Step 2: modules, RFC 0009** (code, the biggest item)
- Loader, `import`/`pub`/`as`, the resolver, cycles, E600–E615 and W600–W601.
- `drics.toml` with `[package]` and `[modules]` effect budgets (E610, E611).
- `capabilities` for each module, and every tool working across modules.
- Migrate `programs/loglens` into modules, with the same output and the same 18 tests.

**Step 3, in parallel with steps 1–2: investigate token cost** (bench and docs only, no src)
- Break down where Drics tokens go in Run 8: the guide, thinking, answer length, retries.
- Find which language features would shorten Drics code most, ranked by tokens saved on DricsBench.
- Test guide variants: shorter versions, and the guide placed so prompt caching applies, measuring cost and not only raw tokens.

**Step 4: build what step 3 ranks highest** (code, after step 2): standard-library additions or syntax
sugar. Each needs Hardik's approval if it is public syntax.

**Step 5: test again**
- Rerun Run 8 (four languages, 3 models).
- Run the agent benchmark at scale: a 12-module shop with effect budgets, where the trap edits now
  meet E610, compared with Python.
- Keep every existing gate green: tests, DricsBench, saved answers, programs, `fmt --check`, the guide check.

## Later (planned, not in 0.9)
- A bytecode VM, then a compiler, for speed.
- Network built-ins, JSON, regex, and Python interop (RFC 0006).
- A WebAssembly target.
- LSP and MCP servers.

## Update, December 23, 2026: the order from here (approved by Hardik, "continue approved")

Steps 1–5 above are done (0.9.0–0.9.6; see bench/HISTORY.md). Hardik approved the product owner's
recommendations 1–8 on December 23, 2026. The order from here:

1. **Finish 0.9.7** (RFC 0010's row: Map, closures, sort, generics, contracts natively) and measure
   the G2 number on all 10 bench/perf programs.
2. **Then the standard library comes before more native work:** RFC 0011's first stages
   (foundations, then JSON/CSV, then path/fs, then the HTTP client), using patch numbers in order.
   RFC 0010's remaining rows (the sandbox and journal in native code; macOS, Windows and Wasm; the
   week-long fuzz) come later, before the G2 report.
3. **In parallel:**
   - **dogfooding:** 2–3 real tools written in Drics, with every bug they find reported;
   - **Lean proofs for G1:** once Lean is installed (Hardik installs it, as he did z3);
   - **`docs/APPROVALS.md`:** every trusted-base item, one list per release;
   - **doc-drift checks** in `bench/stage_check.py`.
4. **The language is frozen until 1.0:** no new syntax or features except what the standard library
   needs (RFC 0011's `Data` bound and raw strings).
5. **Private pilots** (G2 needs 2): private access for 2–3 people Hardik trusts, once JSON and HTTP
   work. This is not a public release. Hardik chooses the people.
