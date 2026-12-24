# Quality clocks: restart policy

**Status: Proposed for Hardik's approval** (December 23, 2026). Nothing here is decided until
Hardik approves it in docs/APPROVALS.md.

The clocks measure the time-based criteria of docs/PRODUCTION.md, Section 14 (lines 463, 468
and 470): for the G3 candidate (1.0 beta), Linux x86-64 is the only tier-1 platform.

| Clock | Criterion | Target | Driver |
|---|---|---|---|
| (a) | Fuzzing with no internal compiler error (panic, signal, hang in the toolchain) | 24 h | `fuzz.sh ice` (`ice_fuzz.py`) |
| (b) | Backend differential fuzzing clean: tree-walker = VM, VM = native at -O0 and -O2 | 7 days | `fuzz.sh treevm`, `fuzz.sh native` |
| (c) | Runtime soak: memory flat, leak check clean, no crash, native and VM | 72 h | `soak.sh` (`soak.py`) |
| (d) | The compiler's checker against the Lean model's executable checker, clean | 30 days | not running: the Lean model has no executable checker yet |

## 1. A clock runs against a frozen binary

- Every clock runs the binaries in `bench/timers/bin/`, copied from `target/` when the clock
  started, never the live `target/` (which other agents rebuild all the time). Their sha256 is
  in `bin/SHA256SUMS`, and each clock's log names the binary and its hash when it starts.
- Clock (b) runs the frozen test binary of `tests/vm_fuzz.rs` (`bin/vm_fuzz-<version>`), built
  in the same build as `bin/drics-<version>`, with the run-time library `bin/libdrics_rt.a`
  next to it (so `drics::native::runtime_lib` finds the frozen copy first).
- A clock's time counts only for the release whose binary it froze. A result is reported as
  "clock (b): N days clean on 0.9.14, sha256 ...".

## 2. When a clock must restart (from zero)

1. **A failure.** Any ICE (a), mismatch, refusal or crash (b), or soak failure (c) stops that
   clock's count. After the fix, the clock restarts from zero on the new release's binary. (The
   driver keeps running after a failure, to find more, but the count is no longer "clean".)
2. **(b): the backend code changed in a release.** A release that changes the code a backend
   runs restarts (b): `src/interp*` (tree-walker and VM), `src/native.rs`, `src/rt.rs`,
   `src/text.rs`, `build.rs` and the C it emits, `src/std/*.drc` that the generators use, or the
   generators in `tests/vm_fuzz.rs`.
3. **(d): the checker code changed in a release.** A release that changes `src/checker.rs`,
   `src/types.rs`, `src/builtins.rs` (`EFFECTS`, `FUNCTIONS`), the typing rules in
   docs/CORE_CALCULUS.md, or the Lean model's typing judgment restarts (d).
4. **(a): any change to the front end or the commands it fuzzes** (`src/lexer.rs`,
   `src/parser.rs`, `src/checker.rs`, `src/fmt.rs`, `src/main.rs`, the interpreter) restarts
   (a). It is 24 hours, so in practice (a) is rerun on each release candidate.
5. **(c): any change to the run-time (`src/rt.rs`, `src/interp*`, `src/native.rs`), or an
   interruption.** A soak cannot be paused: 72 hours means 72 continuous hours of one process.
   A reboot, a kill or an OOM of the soak unit restarts it from zero.
6. **A release that changes none of the code a clock covers does not restart it**, if a diff of
   those paths between the frozen release and the new one is empty; the log records the decision
   ("0.9.15: no change to the backends, (b) continues on 0.9.14's count"). The new release must
   still be the one that ships: a clock never certifies a binary it did not run.

## 3. Interruptions that are not restarts (fuzzing clocks only)

For (a) and (b), time is the sum of fuzzing time on one frozen binary: if the machine reboots
or the unit is stopped, `start.sh` resumes from the next seed in `state/<clock>.state`, and the
hours already done still count. The pause is not counted.

## 4. The log records each restart

Every start, resume and restart is a line in `logs/<clock>.log` ("start: ... resuming at seed
..."). A restart from zero also gets a line in `RUNNING.md`'s history table with the date, the
release, the reason (rule 1 to 5 above) and the hours that were thrown away, and the old state
and logs move to `logs/archive/<clock>-<version>-<date>/`.

## 5. Resource limits (shared machine)

All clocks together: at most 4 cores (CPU affinity 8 to 11), nice 19, and 3000 MiB of memory
(systemd `MemoryMax` per unit: native 700M, treevm 700M, ice 800M, soak 800M; no swap).

## Moving to another machine (approved by Hardik, December 23, 2026)

Moving the clocks to another Linux x86-64 machine is a **pause**, like a reboot: the clocks stop,
`bench/timers/` (state, logs, frozen binaries in `bin/`) is copied, and they resume from their saved
state. This holds only while the binaries keep the same sha256 (checked against `bin/SHA256SUMS`
before resuming) and the platform stays Linux x86-64. Record the stop and the resume, with both
machines' names, in RUNNING.md.

## Clock (e): the 30-day checker differential (started December 24, 2026)

`diff_clock.sh` runs `differential/difftest.py` in one-hour chunks against the frozen
`bin/drics-$VERSION` and `bin/drics-core-check-$VERSION` (the Lean model's checker, sha256 in
`bin/SHA256SUMS`), each chunk with its own seed, and counts finished hours in `state/diff.state`.
It is met at 720 hours with no chunk reporting any `UNSOUND_*`, `UNEXPECTED_*`, `RUST_CRASH` or
`RUST_MISSES_*` result. A chunk that reports one stops the clock: the finding is fixed, a new
release is frozen, and (e) starts again from zero. A chunk cut short (reboot, move) is lost, and the
clock resumes at the next hour. A release that does not change `src/types.rs`, `src/checker.rs`,
`src/derive.rs`, the parser or the lexer, nor `proofs/Drics/Check/`, leaves (e) counting.
