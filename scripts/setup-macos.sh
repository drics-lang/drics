#!/usr/bin/env bash
# Sets up a Mac (Apple silicon or Intel) to build and test Drics, then runs every check that CI
# runs on Linux, and writes the results to macos-report.txt for the maintainer or an agent to read.
#
#   git clone https://github.com/drics-lang/drics.git && cd drics
#   bash scripts/setup-macos.sh
#
# It is safe to run again: each step skips what is already there. It asks for your password only
# if the Xcode command line tools or Homebrew are missing.
set -uo pipefail

RUST_VERSION=1.97.1
PROJECT="$(cd "$(dirname "$0")/.." && pwd)"
REPORT="$PROJECT/macos-report.txt"

step() { printf '\n\033[1;34m== %s ==\033[0m\n' "$*"; }
ok()   { printf '\033[1;32mok:\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33mwarning:\033[0m %s\n' "$*"; }

[ "$(uname -s)" = Darwin ] || { echo "This script is for macOS. On Linux use setup-new-laptop.sh."; exit 1; }

step "1/5 Xcode command line tools (the C compiler that drics build uses)"
if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install
  echo "Finish the installer window that opened, then run this script again."
  exit 0
fi
ok "$(cc --version | head -1)"

step "2/5 Homebrew and z3 (the prover behind drics check --prove)"
if ! command -v brew >/dev/null 2>&1; then
  /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
  eval "$(/opt/homebrew/bin/brew shellenv 2>/dev/null || /usr/local/bin/brew shellenv)"
fi
brew list z3 >/dev/null 2>&1 || brew install z3
brew list python@3 >/dev/null 2>&1 || command -v python3 >/dev/null 2>&1 || brew install python
ok "$(z3 --version), $(python3 --version)"

step "3/5 Rust $RUST_VERSION (the version CI pins)"
if ! command -v rustup >/dev/null 2>&1 && [ ! -x "$HOME/.cargo/bin/rustup" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain "$RUST_VERSION"
fi
# shellcheck disable=SC1091
source "$HOME/.cargo/env"
rustup toolchain install "$RUST_VERSION" --profile default
rustup default "$RUST_VERSION"
rustup component add rustfmt clippy
ok "$(rustc --version)"

step "4/5 Build Drics (offline: every crate is in vendor/)"
cd "$PROJECT"
cargo build --release --offline || { warn "the build failed; see above"; exit 1; }
ok "$(target/release/drics --version)"

step "5/5 Checks (the same as CI on Linux)"
{
  echo "Drics macOS report, $(date '+%Y-%m-%d %H:%M %Z')"
  echo "commit: $(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
  echo "system: $(sw_vers -productName) $(sw_vers -productVersion), $(uname -m)"
  echo "cc:     $(cc --version | head -1)"
  echo "rustc:  $(rustc --version)"
  echo "z3:     $(z3 --version)"
  echo
} > "$REPORT"
FAILED=()
run() {
  local name="$1"; shift
  local log="$PROJECT/target/macos-$(echo "$name" | tr ' /' '__').log"
  if "$@" > "$log" 2>&1; then ok "$name"; echo "ok      $name" >> "$REPORT"
  else
    FAILED+=("$name"); warn "$name FAILED (log: $log)"
    { echo "FAILED  $name"; echo "--- the failures of $name:"
      grep -E -- '--- FAILED|panicked at|^error|left:|right:|test result: FAILED|FAIL ' "$log" | head -80
      echo "---"; } >> "$REPORT"
  fi
}
run "cargo fmt --check"   cargo fmt --check
run "cargo clippy"        cargo clippy --all-targets --offline -- -D warnings
run "cargo test"          cargo test --release --offline --no-fail-fast
run "shop.drc tests"      cargo run -q --release --offline -- test examples/shop.drc
run "native build"        bash -c 'cargo run -q --release --offline -- build examples/hello.drc -o target/hello-native && ./target/hello-native'
run "Reference examples"  env DRICS="$PROJECT/target/release/drics" python3 -I docs/reference/check_reference.py
run "Book examples"       env DRICS="$PROJECT/target/release/drics" python3 -I docs/book/check_book.py

echo
if [ ${#FAILED[@]} -eq 0 ]; then
  printf '\033[1;32mEvery check passed on macOS.\033[0m\n'
  echo "All checks passed." >> "$REPORT"
else
  printf '\033[1;31mThese checks failed:\033[0m %s\n' "${FAILED[*]}"
fi
echo "The report is in $REPORT. Send it to the maintainer, or open Claude Code here and say: read macos-report.txt and fix the macOS failures."
