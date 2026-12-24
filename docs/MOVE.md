# Moving Drics to the new laptop

*Written December 23, 2026. The old laptop (Ubuntu 26.04, 12 cores, 30 GB) is turned off on
December 30, 2026. The new one is `neodrics-MacBookPro`: Linux Mint 22.3, x86-64, 4 cores, 11 GB,
so it is still tier 1 (Linux x86-64, docs/COMPATIBILITY.md). The project lives at
`~/Desktop/neodrics-repos/drics`.*

**Quick way:** `cd ~/Desktop/neodrics-repos/drics && bash setup-new-laptop.sh` runs steps 1–6 and all the checks.
Or run the steps by hand, in order, in a terminal on the new laptop. Each step ends with a check; stop and ask
Claude if a check does not print what it says.

## 1. System packages (needs your password for sudo)

```sh
sudo apt update
sudo apt install -y build-essential curl rsync git pkg-config z3 nodejs npm
z3 --version          # 4.8 or later
gcc --version | head -1
```

## 2. Rust (the same toolchain as the old laptop: 1.97.1)

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.97.1
source "$HOME/.cargo/env"
rustc --version       # rustc 1.97.1
```

## 3. Lean (the proofs; the version comes from proofs/lean-toolchain: v4.37.1)

```sh
curl -sSfL https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh | sh -s -- -y --default-toolchain none
source "$HOME/.elan/env"
cd ~/Desktop/neodrics-repos/drics/proofs && lake --version   # downloads v4.37.1 the first time
```

## 4. Go 1.27.5 (the speed comparison)

```sh
cd ~/Downloads
curl -LO https://go.dev/dl/go1.27.5.linux-amd64.tar.gz
sudo rm -rf /usr/local/go && sudo tar -C /usr/local -xzf go1.27.5.linux-amd64.tar.gz
echo 'export PATH=$PATH:/usr/local/go/bin' >> ~/.bashrc && export PATH=$PATH:/usr/local/go/bin
go version            # go1.27.5 linux/amd64
```

## 5. Swift (the speed comparison), with swiftly from swift.org

Download it into `~/Downloads`, **not** into the project folder:

```sh
cd ~/Downloads
curl -O https://download.swift.org/swiftly/linux/swiftly-$(uname -m).tar.gz
tar zxf swiftly-$(uname -m).tar.gz && ./swiftly init
source ~/.local/share/swiftly/env.sh
swift --version
```

## 6. Build and check Drics

```sh
cd ~/Desktop/neodrics-repos/drics
cargo build --release --offline          # vendor/ holds every crate; nothing is downloaded
cargo fmt --check && cargo clippy --all-targets --offline -- -D warnings
cargo test --release --offline            # every test passes
cargo run -q --release -- test examples/shop.drc
(cd proofs && ./check.sh)                 # ends with "OK: all checks passed"
DRICS=$PWD/target/release/drics python3 -I docs/book/check_book.py   # 0 failed
python3 -I bench/stage_check.py --label "new laptop"                # all ok
```

## 7. Claude Code

Install Claude Code if it is not there yet, then open the project folder and start a session:

```sh
cd ~/Desktop/neodrics-repos/drics
claude
```

Then paste the prompt in [docs/HANDOFF.md](HANDOFF.md), section "Prompt for the new session".

## 8. The quality clocks (only on the day of the switch)

The clocks (bench/timers/) keep running on the old laptop until the switch. On switch day, the
coordinator stops them there, copies `bench/timers/` over again, and starts them here. They were set
for CPUs 8–11 of a 12-core machine; on 4 cores they get **one core** (CPU 3) and the work gets 0–2.
The frozen binaries in `bench/timers/bin/` are copied, not rebuilt, so their sha256 stays the same
and the move is a pause, not a restart (bench/timers/POLICY.md, if Hardik agrees).
