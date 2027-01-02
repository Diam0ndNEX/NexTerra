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

- [x] Stage 2: Minds (tick the small tasks in `docs/stages/S2.md`)
- [x] Stage 3: Many peoples (tick the small tasks in `docs/stages/S3.md`)
- [x] Stage 4: The painted atlas (tick the small tasks in `docs/stages/S4.md`)
- [x] Stage 5: Your powers (tick the small tasks in `docs/stages/S5.md`)
- [x] Stage 6: Beliefs and myths (tick the small tasks in `docs/stages/S6.md`)
- [x] Stage 7: Close up (tick the small tasks in `docs/stages/S7.md`)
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
- S2.9: plain viewer — `nexterra serve --seed N [--port 8080] [--lan]` runs the world in its own thread and serves one page from the standard library only (`std::net::TcpListener`, no dependency). The page (`viewer/index.html`, built in with `include_str!`) asks for the land once and fetches a small copy of the changing numbers up to ten times a second: coloured hexes per region, click a region for groups, feelings, dials, leaders and each group's choice with its reason, recent events, pause and speed buttons. The world thread publishes a snapshot weekly; the snapshots are pure reads, so turning the viewer on or off never changes the fingerprint. Tests: serve handler unit tests plus a live server smoke test in t8_cli.rs.
- S2.10: Windows program — `.github/workflows/windows.yml`, started by hand, builds `nexterra.exe` on a Windows runner, smoke-runs it for 20 years, and uploads it as the `nexterra-exe` artifact. The laptop then runs the world without compiling anything.
- S3.1: thirty tribes — every world now starts with 30 peoples, 150 people each (hunters and gatherers, both kinds in every home), far apart on the biggest land masses, each with its own dials, leader slot and generated name (`names.rs`, deterministic from the seed). People are numbered by home region, so people 0 is always the first tribe. The save file is now `nexterra 10` with a names section, and the names join the fingerprint. The birth number drops 2300 -> 1500: measured, the land (67,732 capacity) fills in ~150-200 years at 2300 and ~300-400 at 1800, but at 1500 the empty age lasts 700+ years, past the 500 stage 3 asks for. Stage-2 tests that assumed one people were updated in place (dials count, starting-shape counts, the learning move count, the leader refusal record); none were moved to old-tests.
- S3.2: routes — a 500x500 route matrix built by Dijkstra from every region (`routes.rs`): moving into a region costs what its land makes of it (grass 1, forest 2, desert 2, mountain 4, any coast 1), water is uncrossable until boats (S3.2b). The matrix is derived state: built at world creation, never saved, rebuilt identically after a load, and rebuilt at most once a year when something sets the dirty flag. Stage-3 spec asks for rivers too; the land generator has no rivers, so coasts carry that role for now.
- S3.2b: water and boats — island peoples (home on a land mass of fewer than 30 regions) discover boats out of necessity, and with boats, coast regions within three water regions of each other gain a high-cost crossing (cost 6, above every land step). The boat flag is per people and derived from the land, like routes: never saved, rebuilt identically after a load. The knowledge system (S3.4) will take over setting the flag.
- S3.3: goods — six goods (food, wood, stone, salt, metal, luxuries), one ledger each. Regions hold fixed deposits by kind (forests wood, mountains stone, metal and luxuries, coasts salt); hunters and gatherers extract by their work, hearths burn wood from stocks, and balanced() counts every good. Save format 11: three goods-ledger lines plus deposits and stocks sections.
- S3.4: knowledge — forty discoveries live in a text file (`crates/core/data/discoveries.txt`), each with needs: earlier discoveries (known by anyone), the land of the people's home, and the people's head count. Every people holds a skill from 0 to 1000 per discovery; it grows with use and contact (neighbouring homes or a shared region) and shrinks when fewer than five adults remain, and a skill that reaches 1000 is a discovery made, recorded as an event. The boats discovery replaces the S3.2b plain rule: island peoples discover boats through the knowledge system. Skills and made flags join the world hash and the save (header nexterra 12); the weekly pass was A/B profiled and optimised to bitmasks and derived constants (coast, prerequisites) so the stage-3 budget still holds. Tests in s3_knowledge.rs; s3_boats.rs updated.
- S3.5: farming — the planting discovery turns gatherer groups into farmers on farmable ground; farmers never switch back, stay bound to their home region and spread only to farmable land (grass, or cleared forest). A farmed region's capacity rises x5, +5 per irrigation/grain store/plough, clamped at x20; soil wears +1 a week under the plough and recovers -1 a week fallow, and wear cuts the rise. Farmers harvest adults*60*season/1000 and clear one neighbouring forest a year. Save format 13: wear and cleared lines per region after stocks; farmed/farm_mult and routes are derived state, rebuilt identically after a load. Tests in s3_farming.rs; s2_leaders/s2_learning line offsets, s3_boats effective-land compare and s2_feelings neighbour predicate updated.
- S3.6: trade — every fourth week (tick mod 4 = 2) regions with a surplus of wood or salt ship it to the cheapest reachable region that lacks it, filling the want exactly (80 a shipment); the gain raises trust_strangers on both sides. Goods move between stocks, so the ledger stays balanced without a new entry. Tests in s3_trade.rs.

S3.9 (2027-01-01): peoples change - groups apart 40 years from their own people become a new people (copied dials/skills/made, own name, no leader); minorities in mixed regions blend into the majority after 30 years or harden (braver, less obedient, less trusting) when hungry. Group rows grew two columns (apart_years, blend_years), save format 14, event kinds 11 (split) and 12 (join); home_contact widened to u64 so 64 peoples fit. 5 tests green.
- S3.7/S3.8/S3.10/S3.11 (2027-01-02): war, countries, disease, survey - monthly war_step (strength = soldiers x morale x knowledge x terrain; march food cost = cost x 2 x adults / 100; ends on hunger, losses, war debt or courage below 300; ten-year cooldown, debts and cooldowns saved); countries (control = 16 per route-cost point from the capital; a far hungry region breaks away below 600 control; governors above 800 control report late or false, steal and can rebel; union at route cost <= 8; conquest by exhaustion; saved); yearly disease in crowded hungry places, spreading along routes at cost <= 4, survivors resistant (saved); survey_stats plus `nexterra survey --worlds N --years N` (one thread per world, table out). Save format 15, event kinds 13-18, memory kinds 5-6; load validates memory kind <= 6 and exempts EV_WAR/EV_REPORT/EV_UNION causes (people/country indices). Country constants rescaled to the measured route-cost scale (max 48): CONTROL_PER_COST 16, BREAKAWAY_AT 600, GOVERN_AT 800. Tests s3_war.rs, s3_countries.rs, s3_disease.rs, s3_survey.rs (18/18 green); full suite 30/30, check.sh ALL PASS, same.sh SAME HISTORY, fingerprints regenerated. Speed 1347 t/s hot; A/B on the same hot machine measures the S3.9 code at 1423, so the new beats cost ~5% and the rest is thermal.
- S4.1-S4.10 (2027-01-02): the painted atlas - viewer/index.html rewritten on WebGL2, the core does not change (fingerprints survive: same.sh SAME HISTORY). Fine land from the same seed: heightfield, coast inks, rivers downhill, forests; borders darken on ridges and coasts (S4.1). One paint-once 2400x1500 canvas texture handed to WebGL (S4.2). A second R16UI texture holds the region number of every pixel and a 500-entry colour table paints owners; one entry change recolours (S4.3). Two zoom levels blend (world: numbers, capitals, ruins, trade arrows; region: roads, villages, one glyph per 300 people), culled to the viewport (S4.4). Names avoid each other and scale with country size (S4.5). Sliding panels: region, people, leader, country, events; layers food/peoples/loyalty/disease with patterns and colours (S4.6). Timeline keeps yearly ownership and scrubs (S4.7). Banners from shapes and colours; a breakaway marks its parent's banner (S4.8). Seasons, drought tint, winter, burned ground and cleared-field scars (S4.9). Laptop care: 60 fps with a frame EMA, half rate when the tab is hidden, HUD and panels dim after 30 s idle, evening mode, autosave to a temp file then rename - every 100 world years instead of 5 wall-clock minutes, so a paused world writes nothing and a full-speed world writes far more often than the spec asks (S4.10). serve.rs: the snapshot carries names, countries, ownership, land state, resistance and the autosave year; a new test parses the whole /state JSON - which found two JSON bugs: the leaders section emitted an extra brace since S2.9 and never parsed in a browser, and the new autosaved_year section left a stray bracket in the tail. Both fixed; /state is now valid JSON (tested).

## Stage 5 — Your powers (done)

- S5.1 God actions: `crates/core/src/god.rs` (rain, drought, plague,
  genius, prophet, sign). Actions are saved with their week
  (`god {count} {done}` section, save format 16), applied at the week
  boundary before the normal beats, and hashed (tags 57–61), so seed
  plus actions always give one history. Events 19–24 record them.
- S5.2 Split time: `nexterra split` runs two copies from the same week
  on two cores (std::thread::scope), with and without the actions, and
  prints the region differences; `--pairs N` runs N more random-action
  pairs in the background. The viewer's powers tab does the same over
  the wire and marks the differing regions on the map.
- S5.3 Story finder: `crates/core/src/stories.rs` — six patterns over
  the event log (rise and fall, betrayal, underdog win, revenge, last
  of a people, long friendship), scored by the human cost near the
  place (blood_cost), hardship, and a capped rarity term. One story
  per kind per place; substance gates (wars of 5+ losses, real places).
- S5.4 Story moments: the viewer polls for stories at a user-set
  frequency (slider, localStorage); a new top story slows the world,
  moves the map to its place, and shows two sentences. Story
  computation runs on a worker thread (find_stories is O(E^2) and
  would otherwise stop the world while it runs).
- S5.5 Follow: `POST /control {"follow":"people:3"}` answers with the
  three newest events at that people's home (or place, country, or
  grudge). The powers tab has the form.
- S5.6 Jump ahead: `nexterra jump` and the viewer's jump button step
  until an important event (events::important covers famines, deaths,
  leaders, discoveries, splits, joins, wars, conquests, unions,
  breakaways, plagues and the six god actions).
- Tests: s5_god, s5_stories, s5_split (core), t9_stage5 (cli),
  the_stage_five_requests_parse (serve). Stage-1 behaviour unchanged;
  the save format moved to 16 and the fingerprints were re-saved.

## Stage 6 — Beliefs and myths (done)

- S6.1: unusual events (famine, death spike, plague, conquest, leader
  rise/fall, every god act) become beliefs. Each people explains the
  event through its own dials and death memories, so two peoples
  explain one event differently; `nexterra beliefs` shows both
  explanations and the dials that drove them.
- S6.2: when a people's beliefs total 1000, a religion forms around
  the strongest explanation, with rules (tabooed work, feast week,
  holy place) drawn from the seed. Religions spread along trade
  routes, split with their people (faith halves), and fade 30 per
  silent year.
- S6.3: memories at 250 strength or less pass into legend a quarter
  of the time per year; the telling grows (magnitude), may name a new
  villain and may move to a wrong place. Each people keeps its 12
  strongest legends; the strongest moves courage and protest; a
  legend with magnitude 400+, strength 100+ and a villain can start a
  war (EV_LEGEND_WAR 27).
- S6.4: `nexterra history` writes a country's book: winner telling,
  loser telling and the truth (the event log) side by side.
- S6.5: the viewer sees through a people's eyes (powers tab): unknown
  lands are blank, legend places carry monsters, the people's own
  country is drawn too big.
- S6.6: god rain and drought scale with the number of believing
  peoples (Snapshot.believers shows the count).
- Save format 17: beliefs, religions, myths and the queued legend war
  are saved and hashed (domains 62-83). Event kinds run to 27.
- Done-when met: seed 3 shows KaNi blaming the angry gods and GaKo
  saying it simply happened for the same conquest, with the dials
  that drove each printed; the ten-world test finds legend wars.

Stage 7 (Close up), done 2027-01-02. The people on demand (S7.3):
a new `persons` module makes a person from the group they belong to -
the same seed and the same click always give the same name, family
and birth year - and once seen they are saved (save format 18) and
live on. A death event in a family's region can take its eldest
member, and the killing event is remembered, so a family's story
matches the event log: on seed 3 over 150 years, 6753 deaths, all
6753 match the log. The `families` CLI command runs this check.
City zoom (S7.1) grows streets, houses, temples, markets, walls and
ruins from a city's real numbers and age; crowds (S7.2) move by what
their group is really doing (market, funeral, riot, parade);
portraits (S7.4) are layered drawn parts that age and darken for the
dead; quiet sound (S7.5) is a WebAudio drone with an off switch.
The speed cost is yearly and bounded (one scan of last year's events
per year), so the ticks-a-second figure holds.
