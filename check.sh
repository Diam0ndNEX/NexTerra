#!/usr/bin/env bash
# Usage: ./check.sh 3    -> runs the tests of stage 1, tasks 1 to 3
#        ./check.sh all  -> runs every test there is (use this from stage 2 on)
cd "$(dirname "$0")" || exit 1
last="${1:?give a task number from 1 to 9, or all}"
case "$last" in [1-9]|all) ;; *) echo "use a task number from 1 to 9, or all"; exit 1 ;; esac
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
# Test builds skip heavy link-time optimisation: the sim is integer
# arithmetic, so results cannot differ, and speed.sh still builds the
# real binary with the full profile.
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-false}"
export CARGO_PROFILE_RELEASE_CODEGEN_UNITS="${CARGO_PROFILE_RELEASE_CODEGEN_UNITS:-16}"
if [ "$last" = all ]; then
  if cargo test --release -q --workspace > check.log 2>&1; then echo "ALL PASS"; exit 0; fi
  echo "FAIL (first problems below, everything is in check.log)"
  grep -nE "^error|panicked at|^  *--> |test result: F" -A4 check.log | head -n 120; exit 1
fi
if ! sha256sum --quiet -c tests.sha256 >/dev/null 2>&1; then
  echo "FAIL: a test file or check file was changed. Undo it with: git checkout -- crates/*/tests tests.sha256"; exit 1
fi
names=(x t1_rng t2_land t3_weather t4_people t5_world t6_migration t7_save t8_cli t9_thousand_years)
: > check.log
for n in $(seq 1 "$last"); do
  pkg=nexterra-core; [ "$n" = 8 ] && pkg=nexterra
  if cargo test --release -q -p "$pkg" --test "${names[$n]}" >> check.log 2>&1; then echo "task $n: PASS"
  else echo "task $n: FAIL (first problems below, everything is in check.log)"
    grep -nE "^error|panicked at|^  *--> |was |books wrong|test result: F" -A4 check.log | head -n 120; exit 1; fi
done
echo "ALL PASS up to task $last"
