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
