#!/usr/bin/env bash
# Measures how many weeks (ticks) the world simulates per second.
cd "$(dirname "$0")" || exit 1
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
cargo build --release -q -p nexterra || exit 1
years="${1:-1000}"
a=$(date +%s%N); ./target/release/nexterra run --seed 1 --years "$years" > /dev/null || exit 1; b=$(date +%s%N)
ms=$(( (b - a) / 1000000 + 1 ))
echo "$(uname -m): $(( years * 52 * 1000 / ms )) ticks a second, $years years in $ms ms"
