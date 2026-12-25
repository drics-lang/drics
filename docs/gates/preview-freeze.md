# 0.9.26 freeze and the private preview: the steps

Approved by Hardik on December 25, 2026 (docs/APPROVALS.md): 0.9.26 frozen by December 28, the
quality clocks restarted on it, then 7 clean days, then the private preview about January 4–5.
Freezing is internal: no tag, no binary for download, no announcement. Each of those waits for
Hardik's own words ("No release or preview until 100% ready and tested").

## December 27: the quiet-machine benchmark

The soak (clock c) ends by itself at 00:01 IST. The other clocks load 4 CPUs, which makes timings
noisy (`/bin/true` takes about 10 ms instead of 1). So:

1. `bench/timers/status.sh`: the soak ended with 0 failures. Record it in RUNNING.md's history.
2. Pause the fuzz clocks for the benchmark: `bench/timers/stop.sh native treevm ice diff`
   (a pause, POLICY.md 3: fuzzing time while stopped does not count).
3. Check the machine is quiet: `uptime` (load under 1) and no build running.
4. `python3 -I bench/perf/run_perf.py --native --release --pin 3 --best --runs 10 --name 0.9.26-quiet`
5. Restart the clocks: `bench/timers/start.sh`; `status.sh` shows all of them active.
6. Update docs/BENCHMARKS.md and the README's speed rows from `results/0.9.26-quiet*.json`: the
   native/Go and VM/Python ratios per program, and the honest misses (map until RFC 0013 stage 2;
   the VM against CPython until RFC 0014).

## December 28: the freeze

1. Everything for 0.9.26 is on `main`, and CI is green on it.
2. `Cargo.toml`: `version = "0.9.26"`; `cargo build --release --offline` updates Cargo.lock.
   Update the version where the docs say "current" (README, llms.txt, docs/gates/G3.md header,
   the guide's title), not in history notes ("since 0.9.25"). In CHANGELOG.md, "Unreleased"
   becomes "0.9.26: December 28, 2026", with the final test count, and a new empty "Unreleased"
   goes above it.
3. The full checks (AGENTS.md), and record their output:
   `cargo fmt --check`, `cargo clippy --all-targets --offline -- -D warnings`,
   `cargo test --offline`, `cargo run -q --offline -- test examples/shop.drc`,
   `python3 -I docs/reference/check_reference.py`, `python3 -I bench/run_all.py` (200/200),
   2,000 native fuzz seeds (`DRICS_FUZZ_NATIVE=1 DRICS_FUZZ_SEEDS=2000 cargo test --release --test vm_fuzz`).
4. The SBOM for 0.9.26: `python3 -I scripts/sbom.py` writes docs/sbom/drics-0.9.26.cdx.json.
5. Commit "Drics 0.9.26 (frozen for the preview soak)", push, CI green.
6. Freeze the binaries for the clocks: copy `target/release/drics`, `drics-core-check`, the
   `vm_fuzz` test binary and `libdrics_rt.a` into `bench/timers/bin/` as `*-0.9.26`, and add their
   sha256 to `bin/SHA256SUMS`.
7. Restart every clock from zero on 0.9.26: `stop.sh`, archive state and logs to
   `archive/0.9.25-*`, write `0.9.26` into `bin/VERSION` (the clocks run `bin/*-$VERSION`),
   `start.sh`, `status.sh`. Record
   the restart in RUNNING.md's history (hours lost per clock).
8. From here, only fixes for what the clocks or Hardik find go in, each one restarting the clocks
   it affects (POLICY.md).

## December 28 to January 4: 7 clean days

- `status.sh` once a day: seeds, hours, failures. A failure: reproduce, fix, test, refreeze as
  0.9.27, restart the clocks; the preview date moves by the days lost.
- The soak restarts with the freeze and runs 72 hours (to about December 31).
- Prepare, without publishing: the preview invitation text, the install steps, the known gaps
  (map speed, the VM against CPython, the community settings that are done).
- `std.hashmap` stays on its branch; it merges after the preview starts, as 0.9.27 (Hardik,
  December 25). The merge adds its CHANGELOG.md lines under "Unreleased" (the `std.hashmap`
  module, `hashmap.from_map`, the `Eq` rule, the native random seed, the fuzzer's hash maps) and
  brings the docs it touches up to date: the guide, Reference 7.20, the API pages, llms.txt, and
  the website rebuilt and uploaded.

## About January 4–5: the private preview

Only on Hardik's go, given in his own words, with the 7 clean days shown by `status.sh`.
