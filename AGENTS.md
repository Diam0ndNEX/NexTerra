# NexTerra: guide for the coding agent

A world that lives by itself while the user watches like a god. Plain Rust core, no language model inside.

## How to work
- Start with `git pull`, then read `docs/PROGRESS.md`. Read as much of `docs/stages/` as you like.
- Do the tasks in order and keep going, also into the next stage. You don't need to ask between tasks.
- Stage 1: exact rules in `docs/stages/S1/`, tests are ready. `./check.sh N` tests tasks 1 to N.
- From stage 2 on, `./check.sh all` runs every test.
- Stages 2 to 8: each file gives goals, rules and starting numbers. Plan the details yourself, write your own
  tests, and tune the numbers until the "Done when" list is true.
- After each task: tick it in `docs/PROGRESS.md`, add one line of notes, commit, push.
- After changing rules on purpose, always run `./same.sh --save` and commit `fingerprints.txt`.
- If something keeps failing, try a different approach. Ask the user only when you are really stuck
  or a decision is theirs. At the two points marked ASK THE USER, show results and wait.

## Where to build
The iPad (Ubuntu over SSH) is the first choice, because the laptop's memory is mostly used by the model.
The core is small (about 220 MB while compiling stage 1), so the laptop works too with `CARGO_BUILD_JOBS=2`.
GitHub Actions builds the Windows program, so the laptop never needs Rust installed for normal use.

If the iPad disconnects: wait 30 seconds and try again a few times, then run `git status`. If it stays away
and you can run commands on the laptop, `git pull` there and continue. When it is back, `git pull` on the iPad first.
Long runs should survive a disconnect: `mkdir -p saves && nohup COMMAND > saves/run.log 2>&1 &`

## Keep it fast
- Always test and measure with `--release`.
- Run `./speed.sh` after each stage and write the result into `docs/SPEED.md`. Find out why before accepting
  a drop below the budget there.
- Simple arrays with one entry per region or group. No new memory inside the weekly step: reuse buffers.
- Not everything needs to happen every week. Groups decide every 4 weeks in turns, leaders every 13,
  routes and slow things once a year.
- The world runs on one thread. Several worlds at once may use one thread each.
- Measure before optimising, and start with the slowest part.
- While working, run only the test you need. Run everything once before a commit.

## The few rules that matter
1. Don't change the stage 1 tests to make them pass. If one looks wrong, tell the user why.
   Later stages may change stage 1 behaviour on purpose: then move the old tests to `docs/old-tests/`, and say so.
2. In `crates/core`: no `f32`/`f64`, no loops over `HashMap`/`HashSet`, no system time, random numbers only from
   `rng::draw`. Otherwise the same seed gives a different history on another device.
3. Nothing appears or vanishes without being counted. `balanced()` must always be true, with a ledger for every good.
4. Brains only choose. Plain rules decide what happens.
5. Ask before adding a dependency. Ubuntu's Rust 1.75 must be able to build the core, so no newer language features.
