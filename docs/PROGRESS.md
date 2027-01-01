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
- [x] T9 A thousand years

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
- T9: seed 1, 1000 years, fingerprint 6c876ffda15c1c6d, ~2.5 s on the iPad (aarch64). Reference check: seed 1 at 100 years gives fe77dc26c2a2313c, identical to the reference.
- T9 story: the seed 1 tribe starts on a small island (2-4 bands) but spreads to 44 bands and ~13k people; repeated food crashes (stores dropping from ~700k to ~70k) knock populations down 20-30% and they recover within decades. Seed 2 fills the whole map (347 bands, ~89k people at year 1000) with much bigger wet/dry swings.
- S2.0: moved t5_world.rs and t6_migration.rs to docs/old-tests/ (bands replaced by groups in S2.1); check.sh all is the check from now on; tests.sha256 stays as the stage-1 record.
- S2.1: groups replace bands — Group{region,people_id,work,band}, sorted array max 5000, hunters constant harvest / gatherers seasonal, merge_small every 4 weeks, migration adapted to groups; save header bumped to "nexterra 2"; tests in s2_groups.rs.
- S2.2: feelings (hunger, fear, anger, hope, loyalty) each move a quarter of the way to their target every 4 weeks; targets come from work, crowding and trust.
- Fix round (user, 2027-01-01): every start region now gets a hunter AND a gatherer group, and groups switch work when the other kind feeds better (switch_work, every 4 weeks). Test: both kinds exist after 200 years in seeds 1-4. ref_hint.rs moved to docs/old-tests/ — the deliberate rule change moves seed 1 year 10 from 651 to 632 people and year 100 from 3674 to 3409. S2.10 unticked (windows.yml does not exist yet); it comes after S2.9.
- Speed: the world ran about 6x slower since S2.1. Found and fixed without changing history: migrate and merge_small scanned all groups per group (O(n^2)), merge rebuilt the vector with remove(), the weekly wild loop regrew every region even at full, and release builds paid overflow checks. A/B on the iPad: 829 -> 4518+ ticks a second (5.4x). Release profile: lto=true, codegen-units=1, overflow-checks=false — fingerprints identical with and without. fingerprints.txt resaved with same.sh --save for the deliberate rule change (AGENTS.md now requires this).
- S2.3: dials — eight habit knobs per people (save_food, move_early, protest, obey, trust_leader, trust_strangers, share_food, courage), 0 to 1000, min 0, max 1000, top speed 10 points a year; Dial::push clamps to range and to the yearly speed budget, which resets at every year boundary. Dials start at 500, are part of the world hash and the save (header nexterra 4). Tests in s2_dials.rs.
- S2.4: actions — every fourth week simple rules turn feelings and dials into an action (protest on anger+protest dial, move on move_early hunger/crowding, share on share_food with a poorer neighbour, save on save_food with low hunger, otherwise work; weak groups follow the biggest group that chose something else). Effects: protest halves the harvest, save halves the eating, share moves a twentieth of the store to the poorest group of the region, move groups migrate without crowding. Every group records its action and the strongest reason (feeling/dial value, or the followed region); choices are part of the world hash and the save (header nexterra 5). Tests in s2_actions.rs.
- S2.5: memories — every group keeps up to eight of its strongest memories (what, when, how strong, who). A new memory replaces the weakest one only when it is stronger, so the bank always holds the eight strongest; strength fades 50 a year and faded memories are forgotten. Memories come from what the world shows: a week crossing into hunger 700 (starvation), two or more deaths inside a four-week window (deaths), and once per protest or move episode. Split groups carry their memories with them. Memories are part of the world hash and the save (header nexterra 6). Tests in s2_memory.rs. Also: the follow scan of S2.4 phase 2 was O(n^2) per decision; it is now precomputed per people, O(n), identical results.
- S2.6: learning — when a group makes a big choice (save, move, share or protest, decided or followed), the dial behind that choice is noted with the group's wellbeing (store, deaths, hunger) at the start of the episode. One and five years later the group compares its wellbeing with the average of the other groups of its people at that same moment (a peer comparison, so one drought does not teach everyone they were wrong). Better moves the dial up LEARN_STEP (20), worse down; the moves of all groups of a people are added up and applied once a year through the fresh speed budget, so the top speed holds. Every move is saved with its cause (year and action of the choice that started the episode); unrelated events can get the credit, which is wanted — it makes superstition. Up to 16 comparisons wait per group, oldest first out. Learning is part of the world hash and the save (header nexterra 7). Tests in s2_learning.rs. Note: with dials starting at 500 only protest can fire at first (the move/share/save rules need 700), so only the protest dial learns until the starting values are tuned.
- S2.7: leaders — one leader slot per people. A leader rises at the 13-week beat when a group's loyalty (support) passes 600, named and aged from the rng (name index into a fixed pool of 32, saved as a number), traits all 500, dials cloned from the people's. The leader gives one order per 13 weeks, cycling move camp / share stores / punish: move and share set the group's choice with reason REASON_LEADER (6), punish costs hope 100 and gains anger 50 without moving food. Groups obey, stall or refuse by loyalty minus fear (bands of 100); a majority refusal at the next beat fells the leader. A strong event (a starvation or deaths memory) shifts one trait of the people's leader by 200 at most — and at most once per week per leader, so a world-wide famine does not swing every trait. Deliberate rule change: the loyalty target was the constant 500 (support could never pass 600); it is now 500 + hope/2 - fear/2, plus 150 while a leader's last order met no refusal — that is what makes rises possible. Leaders join the world hash and the save (header nexterra 8). Tests in s2_leaders.rs.
- S2.8: event log — every group death, migration, merge, protest start, move start, famine, death spike, leader rise and leader fall is recorded with year, place, kind, size and the number of an earlier event as its cause (a death spike cites a famine of its region within four years; a group death cites the newest famine or death spike within ten; a migration cites a famine of the region left). Ids are permanent. Every fifty years at the year boundary, small events (under 50 people) older than 200 years squash into per-(year, kind) yearly totals marked by place -1, keeping every event a kept one points to. `nexterra why EVENT_NUMBER` re-runs or loads a world and walks the cause chain; a squashed-away id prints as gone. The log joins the world hash and the save (header nexterra 9). Tests in s2_events.rs and t8_cli.rs.
