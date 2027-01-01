#!/usr/bin/env bash
# Proves that the same seed gives the same history on every device.
#   ./same.sh --save   writes the fingerprints of this device into fingerprints.txt
#   ./same.sh          calculates them again and compares
cd "$(dirname "$0")" || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
cargo build --release -q -p nexterra || exit 1
for seed in 1 2 3 4; do
  echo "seed $seed years 500 $(./target/release/nexterra run --seed $seed --years 500 | tail -n 1)"
done > target/fingerprints.new
if [ "$1" = --save ]; then cp target/fingerprints.new fingerprints.txt; echo "saved on $(uname -m)"; exit 0; fi
[ -f fingerprints.txt ] || { echo "nothing saved yet"; exit 0; }
if diff fingerprints.txt target/fingerprints.new; then echo "SAME HISTORY on $(uname -m)"
else echo "DIFFERENT HISTORY. If you changed the rules on purpose, run ./same.sh --save again."; exit 1; fi
