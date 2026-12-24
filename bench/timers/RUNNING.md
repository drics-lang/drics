# Quality clocks: what is running

Started December 23, 2026 against the frozen **drics 0.9.14** (`bin/drics-0.9.14`, sha256
`81a8d101cb38b1395c19827526ff99b60f2aacada0767354ecae8097ce28fa4b`; all hashes in
`bin/SHA256SUMS`). Restart rules: POLICY.md (proposed, awaiting Hardik's approval).

Each clock is a transient **systemd user unit** (`systemd-run --user`, started by `start.sh`).
Lingering is on for this user, so the units survive the end of this session and of any login;
they do **not** survive a reboot (then run `start.sh`: the fuzz clocks resume, the soak starts
over, POLICY.md 2.5 and 3).

| Clock | Unit | Main PID | Started (IST) | Target end (IST) | CPUs | MemoryMax |
|---|---|---|---|---|---|---|
| (b) native = VM | `drics-clock-native` | 1995644 | 2026-12-23 19:00:07 | 2026-12-30 19:00 (7 days of fuzzing time) | 8,9 | 700M (lowered live from 1100M at 19:10) |
| (b) tree = VM | `drics-clock-treevm` | 2456182 (first 1995812, OOM-killed 19:05) | 2026-12-23 19:00:08, resumed 19:10:59 | about 2026-12-30 19:10 (7 days of fuzzing time; the pause does not count) | 11 | 700M |
| (a) ICE fuzzer | `drics-clock-ice` | 1997402 | 2026-12-23 19:00:09 | 2026-12-24 19:00 (24 h) | 10 | 800M |
| (c) soak | `drics-clock-soak` | 1999154 | 2026-12-23 19:01:02 (soak start) | 2026-12-26 19:01 (72 h; the driver ends by itself) | 11 | 800M |
| (d) checker = Lean | not running | | | | | |

All units run at nice 19 with CPUWeight 20: 4 cores and 3000 MiB at most, all together
(native 700M + treevm 700M + ice 800M + soak 800M). Units started by the current `start.sh` also
have `OOMPolicy=continue`, so an OOM kill takes only the test binary, and `fuzz.sh` then finds
the seed that caused it; the native unit was started before that change. The
fuzz clocks run until stopped; at their target they have met the criterion if they show no
failure. The soak's five processes (PIDs in `state/soak.json` and `logs/soak.log`):
events-native 2046773, docs-native 2046778, events-vm 2046784, docs-vm 2046791,
files-vm 2046799.

## Status and stopping

```sh
bench/timers/status.sh          # every clock: unit, PID, memory, seeds, hours, failures
bench/timers/status.sh -v       # also the last lines of each log
bench/timers/stop.sh            # stop all (or: stop.sh native treevm ice soak)
bench/timers/start.sh           # start (resume) the ones not running
systemctl --user status drics-clock-native     # or treevm, ice, soak
journalctl --user -u drics-clock-soak           # the unit's own output, if a driver dies
```

Logs: `logs/<clock>.log` (progress every few minutes, every failure), `logs/soak-rss.tsv` (RSS
of each soak process every minute), `logs/soak/*.out|err`. Reproductions: `repro/ice/`,
`repro/native/`, `repro/treevm/` (the full test output of a failing batch, with the program).
Resumable state: `state/`.

Seeds: (b) starts at seed 1,000,000,000 (well past CI's fixed seeds and earlier campaigns), in
batches of 20,000 (tree = VM) and 96 (native = VM). To reproduce one seed `S` of a failing batch:
`DRICS_FUZZ_SEEDS=1 DRICS_FUZZ_START=S bench/timers/bin/vm_fuzz-0.9.14 --exact <test> --nocapture`
(with `DRICS_FUZZ_NATIVE=1` for the native test).

## History (restarts, POLICY.md 4)

| Date | Clock | Release | Event | Hours lost |
|---|---|---|---|---|
| 2026-12-23 19:00 | all | 0.9.14 | first start | 0 |
| 2026-12-23 19:00 | (a) | 0.9.14 | not clean from minute 1: `check`, `fmt` and `run` overflow the stack (SIGABRT) on deep nesting, about 3,000 nested parentheses or a 5,000-term `1 + 1 + ...` (repro/ice/ice-12-*.drc). Needs a fix (a depth limit with a diagnostic) in `src/parser.rs`/checker, then (a) restarts on the new release | n/a |
| 2026-12-23 19:01 | (b) tree = VM | 0.9.14 | not clean: **mismatch at seed 1000012858**. The tree-walker stops `main` with R006 ("`v25` is declared as Tuple<Int, Int>, but its value is Tuple (((), ()))") where the VM returns `()`; `v10` is a tuple built from a `match` on a block expression (repro/treevm/seeds-1000000000-1000020000.log). Reproduce: `DRICS_FUZZ_SEEDS=1 DRICS_FUZZ_START=1000012858 bin/vm_fuzz-0.9.14 --exact the_vm_and_the_tree_walker_agree_on_random_programs --nocapture` | n/a |
| 2026-12-23 19:01 | (a) | 0.9.14 | not clean: **`drics check` is exponential in nested `if ... else`**: 20 levels 0.3 s, 24 levels 8 s, 28 levels over 30 s (repro/ice/ice-471-check.drc, 50 levels, times out at 10 s) | n/a |
| 2026-12-23 19:05 | (b) tree = VM | 0.9.14 | the unit was OOM-killed at its 300M limit in seeds 1000060000..1000080000; resumed 19:10:59 at 700M (a pause, POLICY.md 3). The rerun found the cause: **seed 1000074103 alone takes over 700 MiB within seconds** (repro/treevm/killer-seed-1000074103.log). The first generator makes small programs with bounded loops and no `repeat`, so this is probably a run-away allocation in the tree-walker or the VM: triage it with a larger limit outside the clocks | n/a |
| 2026-12-23 20:22 | all | 0.9.15 | restarted from zero on 0.9.15 (sha256 f966a657…), which fixes the four 0.9.14 findings (tree-walker move past `break`, the fuzz generator's runaway string, P012 depth limit, linear `lost.rs`); 0.9.14 state and logs archived in `archive/0.9.14-*`. The runtime library is unchanged (51a14422…) | (a) 1.35 h, (b) 1.35 h, (c) 1.33 h |
| 2026-12-23 21:36 | (a) ICE | 0.9.15 | **stopped: the disk filled up** (ENOSPC writing an input), after 1.24 h; it had found 15 ICEs in one new signature, `panic at src/lexer.rs:368:45` (slice index), in the nested-string lexing added in 0.9.15, still present in 0.9.17 (repro/ice/ice-7454-*.drc). Disk freed (40 GB). (a) restarts from zero on the release that fixes it | 1.24 h |
| 2026-12-23 22:00 | (b), (c) | 0.9.15 | 0.9.16 and 0.9.17 change std, crypto and the checker only (no backend or runtime paths, POLICY.md 2), so (b) and (c) keep counting on the frozen 0.9.15 binary | 0 |
| 2026-12-23 21:36 | (d) soak | 0.9.15 | workload files-vm **stopped: disk full** (exit 101, same minute as the ICE clock); the other four workloads keep running | 1.2 h |
| 2026-12-23 23:00 | (b) native | 0.9.15 | batch 1000006912: **disk full** (`ld: No space left on device`), not a Drics bug. Batch 1000012576: **real bug**, seed 1000012597 aborts natively at -O0 and -O2 with glibc `unaligned tcache chunk detected` (heap corruption); still in 0.9.18. Fix under way (native runtime/generator). Per POLICY.md, (b), (c) and (d) restart on the release that fixes it | 2.5 h |
| 2026-12-24 00:01 | all | 0.9.18 | **restarted from zero on frozen 0.9.18** (drics 7ec9a467…, vm_fuzz 24e63eda…, runtime 51a14422… unchanged), which fixes the lexer.rs:368 ICE and the native double free (seed 1000012597). 0.9.15 state and logs archived in `archive/0.9.15-20261224-0000`. **New clock (e), the 30-day checker differential** (`diff_clock.sh`, Lean exe drics-core-check-0.9.18 59c2530d…), CPU 10, one-hour chunks. Memory limits now native 600M, treevm 500M, ice 700M, soak 700M, diff 500M (3000M in all). Ends: (a) ICE Dec 25 00:01; (d) soak Dec 27 00:01; (b), (c) week fuzz Dec 31 00:01 plus the move pause; (e) 720 h, about Jan 23 plus the pause | 0 |
| 2026-12-24 01:50 | all | 0.9.18 | 0.9.19 (std.http, std.url) changes the checker, interpreter and main.rs, which by POLICY.md 2 would restart (a)–(e). **Not restarted, pending Hardik's decision**: the coordinator proposes keeping the clocks on frozen 0.9.18 as early warning through 0.9.20–0.9.23, and restarting all of them once on the G3 candidate binary at code freeze (a clock certifies only the binary it ran) | — |
| 2026-12-24 02:01 | (e) diff | 0.9.18 | **stopped at hour 2** (1 h counted): one UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS, "call of a non-function (a polymorphic type)" for `({ let x = …; f0 })(arg)` with generic f0: an incompleteness of Lean's unverified elaborator (0.9.18 covered only `(f0)(x)`), not a Rust soundness bug. Fix under way in Elab.lean; (e) restarts from zero with the new Lean exe | 1 h |
| 2026-12-24 03:05 | (e) diff | 0.9.18 | **restarted from zero** with the fixed Lean exe (Elab.lean: holes for a generic call head of any form; sha256 f1327dfb…; Check.infer and infer_sound unchanged). Old exe and logs in `archive/diff-0.9.18-elab1-20261224-0305` | 0 |
| 2026-12-24 10:06 | (e) diff | 0.9.18 | **stopped at hour 7** (6 h counted): one UNEXPECTED_LEAN_REJECTS_RUST_ACCEPTS (seed 20261284790755133, logs/diff/hour-7.jsonl), Lean: "argument has a function type, which is not a subtype of the parameter type". **Finding F-19, a Rust checker bug, in 0.9.25 too** (triage Dec 24, 11:30): for an argument of type `Fn(Fn(Unit) -> Int uses e) -> Int uses Io, e`, a lambda `fn(k: Fn(Unit) -> Int) -> Int { op() }` whose body uses `Random` is accepted, so `e := Random` but the parameter `k` stays pure: the contravariant check is skipped. With `uses e` alone it is E033, as it should be. No effect was seen to escape: a caller without `Random` gets E003. The fix is a typing rule: **Hardik**. Not restarted: it would find the same bug again. **Fixed in 0.9.25** (approved Dec 24; docs/APPROVALS.md): restart (e) on the candidate binary, with E107 classified as expected, since the Lean model has no positivity check | 6 h |
