#!/bin/sh
# Reproducible-build check (0.9.25, docs/gates/G3.md row 9a; docs/RELEASE.md).
#
# Copies the source tree into two scratch directories of different names and depths under
# target/repro/, builds `drics --release` in each from scratch (its own CARGO_TARGET_DIR),
# offline and locked, with the documented release flags, and compares the SHA-256 of the two
# binaries. Exit 0 when they are identical, 1 when they differ, 2 when a build fails.
#
#   scripts/repro_check.sh          # build twice, compare, delete the scratch trees
#   scripts/repro_check.sh --keep   # keep target/repro/ for a look with diffoscope or cmp
#
# The flags (docs/RELEASE.md): RUSTFLAGS="--remap-path-prefix=<tree>=/drics", so the
# absolute paths of the vendored crates (panic locations) do not name the tree, and a fixed
# SOURCE_DATE_EPOCH. build.rs maps the run-time library's own paths, and `drics` carries
# that library's bytes (include_bytes!), not the path where cargo built it.
set -eu

keep=0
[ "${1:-}" = "--keep" ] && keep=1

root=$(cd "$(dirname "$0")/.." && pwd)
scratch="$root/target/repro"
rm -rf "$scratch"
mkdir -p "$scratch"

# Two trees whose paths differ in name and length.
tree_a="$scratch/a/drics"
tree_b="$scratch/second-build/nested/drics"

build() {
    tree=$1
    mkdir -p "$tree/docs"
    for f in Cargo.toml Cargo.lock build.rs README.md LICENSE NOTICE; do
        cp "$root/$f" "$tree/$f"
    done
    cp -R "$root/src" "$root/.cargo" "$root/vendor" "$tree/"
    cp -R "$root/docs/reference" "$tree/docs/reference"
    echo "repro: building in $tree" >&2
    if ! (cd "$tree" &&
        env -u CARGO_ENCODED_RUSTFLAGS -u CARGO_BUILD_RUSTFLAGS \
            RUSTFLAGS="--remap-path-prefix=$tree=/drics" \
            SOURCE_DATE_EPOCH=1767225600 \
            CARGO_TARGET_DIR="$tree/target" \
            CARGO_INCREMENTAL=0 \
            cargo build --release --offline --locked --bin drics -q); then
        echo "repro: the build in $tree failed" >&2
        exit 2
    fi
}

build "$tree_a"
build "$tree_b"

sum_a=$(sha256sum "$tree_a/target/release/drics" | cut -d' ' -f1)
sum_b=$(sha256sum "$tree_b/target/release/drics" | cut -d' ' -f1)
echo "repro: $sum_a  $tree_a/target/release/drics"
echo "repro: $sum_b  $tree_b/target/release/drics"

status=0
if [ "$sum_a" = "$sum_b" ]; then
    echo "repro: identical: the build is reproducible"
else
    status=1
    n=$(cmp -l "$tree_a/target/release/drics" "$tree_b/target/release/drics" | wc -l || true)
    echo "repro: DIFFERENT: $n byte(s) differ"
    for t in "$tree_a" "$tree_b"; do
        if strings "$t/target/release/drics" | grep -q -F "$t"; then
            echo "repro: the binary built in $t names that directory"
        fi
    done
fi

if [ "$keep" = 0 ]; then
    rm -rf "$scratch"
fi
exit $status
