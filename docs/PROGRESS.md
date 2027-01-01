# Progress

## Stage 1: One tribe (rules in `docs/stages/S1/`)

- [x] T0 Set up the iPad
- [x] T1 Random numbers
- [x] T2 Land
- [x] T3 Weather
- [x] T4 People
- [x] T5 The world and its weekly step
- [x] T6 Migration
- [x] T7 Save and load
- [x] T8 The program you can run
- [ ] T9 A thousand years

## Later stages (rules in `docs/stages/`)

- [ ] Stage 2: Minds (tick the small tasks in `docs/stages/S2.md`)
- [ ] Stage 3: Many peoples (tick the small tasks in `docs/stages/S3.md`)
- [ ] Stage 4: The painted atlas (tick the small tasks in `docs/stages/S4.md`)
- [ ] Stage 5: Your powers (tick the small tasks in `docs/stages/S5.md`)
- [ ] Stage 6: Beliefs and myths (tick the small tasks in `docs/stages/S6.md`)
- [ ] Stage 7: Close up (tick the small tasks in `docs/stages/S7.md`)
- [ ] Stage 8: Trained brains (tick the small tasks in `docs/stages/S8.md`)

## Notes (one line per task)
- T0: iPad (aarch64, Ubuntu 24.04) ready: rustc/cargo 1.75.0, gcc 13.3, git 2.43, 8 GB RAM free; ./check.sh 1 fails as expected (no rng yet).
- T1: rng.rs done — splitmix-style draw(seed,stream,tick,id), inclusive between(), fair chance_count() capped at n; check.sh 1 PASS.
- T2: land.rs — hex neighbours, 3-round smoothed noise ranks for height/moisture, kind thresholds and capacity ranges; reference sum 67732 matches.
- T3: weather.rs — seasonal curve (peak week 26), wetness drift+shock clamped 400..1500, local wetness 800..1200.
- T4: people.rs — Band with eat() (hunger 3/4 toward shortfall) and grow() (births, age-specific deaths, aging); books stay balanced.
- T5: world.rs — World::new picks home + up to 3 rich neighbours, weekly step grows wild food, gathers, eats, spoils, grows; full ledgers and hash fingerprint.
- T6: migrate() every 4th week — crowd-based target choice, lonely/push rules, 1-or-4 share moves with hunger blending; reference hint (651 @ y10, 3674 @ y100) matches exactly; kept tests/ref_hint.rs as my own check.
- T7: save.rs — plain-text save via tmp+rename, load rebuilds land from seed, InvalidData on any malformed file, never panics.
- T8: cli — run/resume with --seed/--years/--save, ten-year report lines, save every 100 years and at end, fingerprint {:016x}, exit 2 + usage on bad input, no panics.
