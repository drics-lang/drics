#!/usr/bin/env bash
# Sets up a new Linux x86-64 laptop to work on Drics (docs/MOVE.md, steps 1-6).
# Run it from the project folder:   bash setup-new-laptop.sh
# It asks for your sudo password once. It is safe to run again: each step skips what is already there.
set -euo pipefail

RUST_VERSION=1.97.1
GO_VERSION=1.27.5
PROJECT="$(cd "$(dirname "$0")" && pwd)"
DL="$HOME/Downloads/drics-setup"     # downloads go here, never into the project
mkdir -p "$DL"

step() { printf '\n\033[1;34m== %s ==\033[0m\n' "$*"; }
ok()   { printf '\033[1;32mok:\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*"; }

[ "$(uname -s)" = Linux ] && [ "$(uname -m)" = x86_64 ] || { echo "This script is for Linux x86-64 only."; exit 1; }

step "1/7 System packages (asks for your password)"
sudo apt update
sudo apt install -y build-essential curl rsync git pkg-config z3 nodejs npm
ok "$(z3 --version), $(gcc --version | head -1)"

step "2/7 Rust $RUST_VERSION"
if ! command -v rustup >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/rustup" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain "$RUST_VERSION"
fi
# shellcheck disable=SC1091
source "$HOME/.cargo/env"
rustup toolchain install "$RUST_VERSION" --profile default
rustup default "$RUST_VERSION"
rustup component add rustfmt clippy
ok "$(rustc --version)"

step "3/7 Lean (version from proofs/lean-toolchain)"
if [ ! -x "$HOME/.elan/bin/elan" ]; then
  curl -sSfL https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh | sh -s -- -y --default-toolchain none
fi
# shellcheck disable=SC1091
source "$HOME/.elan/env"
(cd "$PROJECT/proofs" && lake --version)
ok "Lean $(cat "$PROJECT/proofs/lean-toolchain")"

step "4/7 Go $GO_VERSION"
if ! /usr/local/go/bin/go version 2>/dev/null | grep -q "go$GO_VERSION "; then
  curl -L -o "$DL/go.tar.gz" "https://go.dev/dl/go$GO_VERSION.linux-amd64.tar.gz"
  sudo rm -rf /usr/local/go
  sudo tar -C /usr/local -xzf "$DL/go.tar.gz"
fi
grep -q '/usr/local/go/bin' "$HOME/.bashrc" || echo 'export PATH=$PATH:/usr/local/go/bin' >> "$HOME/.bashrc"
export PATH="$PATH:/usr/local/go/bin"
ok "$(go version)"

step "5/7 Swift (swiftly from swift.org)"
if [ ! -f "$HOME/.local/share/swiftly/env.sh" ]; then
  (cd "$DL" && curl -O "https://download.swift.org/swiftly/linux/swiftly-$(uname -m).tar.gz" \
     && tar zxf "swiftly-$(uname -m).tar.gz" && ./swiftly init --assume-yes)
fi
# shellcheck disable=SC1091
source "$HOME/.local/share/swiftly/env.sh" 2>/dev/null || true
if command -v swift >/dev/null 2>&1; then ok "$(swift --version 2>&1 | head -1)"; else warn "Swift not found; the speed comparison skips it"; fi

step "6/7 Build Drics (offline, every crate is in vendor/)"
cd "$PROJECT"
cargo build --release --offline
ok "$(target/release/drics --version)"

step "7/7 Checks"
FAILED=()
run() { local name="$1"; shift; if "$@"; then ok "$name"; else FAILED+=("$name"); warn "$name FAILED"; fi; }
run "cargo fmt --check"      cargo fmt --check
run "cargo clippy"           cargo clippy --all-targets --offline -- -D warnings
run "cargo test"             cargo test --release --offline
run "shop.drc tests"         cargo run -q --release --offline -- test examples/shop.drc
run "Lean proofs"            bash -c 'cd proofs && ./check.sh'
run "Book examples"          env DRICS="$PROJECT/target/release/drics" python3 -I docs/book/check_book.py

echo
if [ ${#FAILED[@]} -eq 0 ]; then
  printf '\033[1;32mAll done. Every check passed.\033[0m\n'
else
  printf '\033[1;31mSetup done, but these checks failed:\033[0m %s\n' "${FAILED[*]}"
  echo "Start Claude Code anyway and tell it which ones failed."
fi
cat <<'EOF'

Next:
  1. Open a new terminal (so PATH includes Rust, Lean, Go and Swift).
  2. Install Claude Code the same way as on the old laptop.
  3. cd ~/Desktop/neodrics-repos/drics && claude
  4. Paste the prompt from docs/HANDOFF.md, section "Prompt for the new session".
EOF
