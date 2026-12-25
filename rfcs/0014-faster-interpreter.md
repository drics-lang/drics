# RFC 0014: An interpreter at least as fast as CPython

- **Status:** draft (December 25, 2026; for Hardik's review). Work starts after 0.9.26 is frozen.
- **Area:** runtime (the VM, `src/interp/vm.rs` and `src/interp/lower.rs`)
- **Edition:** no: nothing a program can observe changes, except speed and memory

## Summary

Make `drics run` at least as fast as CPython on every program of the speed suite (the beta target
that Hardik set on December 25, 2026; docs/APPROVALS.md). Today the VM is about 1.0–1.3× CPython's
time overall and up to 2× on call-heavy programs (binary_trees, nbody, fannkuch). Measurements show
the cost is spread over every instruction, not in one place, so this is a redesign in stages, each
measured, fuzzed and kept only if it pays.

## Motivation

- `drics run` is the first thing a new user and every AI agent runs. "Slower than Python" is the
  first impression it must not give.
- What was measured (December 25, 2026, fib(30), 1.35 million calls): about 280 ns a call against
  CPython's 185 ns. Turning off all the per-call bookkeeping (argument checks, effect frames, step
  budget, the stack kept for traces) in a throwaway build saved at most about 10%. The rest is the
  instructions themselves: dispatch, 32-byte values moved through registers, and a `Result` checked
  after every operation that can fail.
- Already done in 0.9.26 without a redesign: matches without allocation, variants in one
  allocation, the shared one-character strings, BigInt. binary_trees went from 1.10 s to 0.81 s.

## Design

Each stage is independent, keeps the tree-walker as the reference semantics, and must pass the full
suite, the VM-against-tree-walker fuzzer and DricsBench before it is kept. Each states its measured
gain in its commit; a stage that does not gain at least 5% on the suite's geomean is dropped.

1. **A profiler that works on this machine.** `perf` is blocked by the kernel setting
   `perf_event_paranoid` (4). Either Hardik lowers it (`sudo sysctl kernel.perf_event_paranoid=1`,
   his choice), or the VM gets a sampling mode of its own (`DRICS_VM_SAMPLE=1`: a counter per
   instruction kind and per function, printed at exit). Every later stage is chosen from its data.
2. **Superinstructions** for the most frequent pairs the profile shows (for example a compare and
   branch on a local and a constant, already partly done with `CmpBranchK`; `x += k` on a local;
   a call whose result is returned at once).
3. **Calls without a new `run` frame per call:** one dispatch loop with an explicit frame stack, so a
   call of a program function is a jump, not a Rust call that sets up `run` again; arguments stay in
   the caller's registers (a register window, as Lua does).
4. **Checks paid once, not per call:** a function the checker has proved well-typed, called with
   arguments the checker typed, needs no run-time argument check. Today `quick_match` covers
   scalars only. This is a security-relevant change (F-07: an effectful function value must never
   reach pure code), so the effect checks at function-value boundaries stay exactly as they are; only
   the checks the static types already guarantee for direct calls go.
5. **Smaller values:** `Value` is 32 bytes. Sixteen bytes (a tag and a payload, with records,
   strings and lists behind one pointer) halves the memory every register move touches. This is
   the largest change and the last stage, done only if stages 1–4 leave the target unmet.

## Checklist (all required before acceptance)

- [ ] **Principles:** visible over implicit, one way, local reasoning, the compiler teaches. No
      change a program can see.
- [ ] **Reference:** no paragraph changes; the reference describes behaviour, not speed.
- [ ] **Proof:** no change to the typing or effect rules. Stage 4 removes run-time checks the static
      rules already guarantee; it needs Hardik's approval (security) and a note in
      proofs/FINDINGS.md on why F-07 still holds.
- [ ] **AI:** DricsBench 200/200 with the new VM; no change to what models write.
- [ ] **Compatibility:** none: same output, same diagnostics, same traces (tests/traces.rs).
- [ ] **Cost:** run time (the goal), memory (stage 5 lowers it), the binary's size and build time
      (small).
- [ ] **Security:** stage 4 is the only stage that touches a check; see Proof. The sandbox and the
      grants are checked at the built-ins, which no stage changes.

## Alternatives

- **A JIT** (as PyPy, LuaJIT): much faster, but a large, platform-specific attack surface, against
  "a small trusted base". `drics build` already gives native speed.
- **Make `drics run` compile natively behind the scenes:** a C compiler on every machine, and a
  build step before every run; the tree-walker and VM would still be needed for `drics test`'s
  fakes, traces and replays.
- **Leave it:** native is the speed story, and the VM is "about Python". Hardik chose to keep the
  target for the beta.

## Open questions

1. Stage 1: may the kernel setting be lowered on this machine, or should the VM sample itself?
2. Stage 4: which run-time checks may go for direct calls of checked programs (Hardik's decision,
   as a security change)?
3. Should the VM's memory (Value at 32 bytes) be a target of its own for the beta (the tokenizer
   peaks at 53 MiB against CPython's 15)?
