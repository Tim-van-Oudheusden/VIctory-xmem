# Session summary

Hand-off notes for agent work in this repository, so the next session starts from where the last one stopped instead
of cold. Keep it short: overwrite the "Latest session" section at the end of each session, in that session's last
commit; durable lessons belong in `.claude/memory/corrections.tsv`, figures and reasoning in
`docs/ARCHITECTURE-PERF.md`, not here.

Format: date, what was worked on, outcome, open follow-ups in the order to take them, gotchas for next time.

## Latest session

- 2026-12-04, later: the plan "small GPU work and how to fill the card" is built on the branch `gpu-fill`
  (off `main` at ac988f8, pushed, not on `main`), section 19 of the record. All of it on by default with a
  switch each (README): the host's own waits narrowed to what ran, clamps renewed in their pass and single
  CPU-written records clamped at submission, the title's compute lists on a host compute queue
  (`VICTORY_COMPUTE_QUEUE`, `verify` for the order of one queue), the slot hint in the records' second half
  (a new records revision: `./run.sh shaders`, then `warm`), the card-copy list in the flight's call, the
  floor's `D` rows and `tools/shader-census.py`. Not built, with the reasons in the record: B9 (re-uploads
  on the copy queue), C2, D's direct dispatches, E (waits for the census). Built and checked only as a
  Windows-target `cargo check` and `victory-shader`'s tests on Linux: nothing was built for Windows, run, or
  tested under Wine. Open, in order: build and the test suites (known failures only); the card test; the
  floor's `D` rows; `shaders` and `warm`; one run against `play-20261204-002052` with section 19's table;
  the census. The compute queue's gain is bounded by section 10's turns (13 a frame). Gotchas: never run
  `cargo fmt` over the tree (it reformats files that are not formatted); the branch's first four commits
  are titled `gpu:` and not in Conventional Commits form (pushed before it was noticed; a force push was not
  made): their new defaults are in the docs commit's footer.
- 2026-12-04: upstream's fourth round is on `main` and pushed (the branch `upstream-1204` is gone), section
  18 of the record. `origin/main` went 842767a to 1152b9c, 73 commits; 26 are picked with `-x`: input, the
  DualSense additions, the menu in sections with `F10`, HDR (`VICTORY_HDR=1`), the first-run flow, the warm
  fixes (8 workers where 10), Series S, `tools/backup-saves.sh`, and for the frame ba02ef7 (the guards'
  lock taken 256 blocks at a time in a remap), 0e8e798 (`VICTORY_KEEP_HOST_BUFFERS=1`, off) and cd62376.
  Builds; the suites fail their known sets only; the card test passed. Its run (`play-20261204-002052`):
  31.2 / 35.2 ms at 9,500 draws where 31.7 / 34.9 were, nothing of the frame moved; one flush held the
  driver's lock 153 ms (not from a pick [inference]); allocators are made again for age 42 times a second
  with the switch off. The run with `VICTORY_KEEP_HOST_BUFFERS=1` (`play-20261204-002810`): no allocator
  made again, the frame and a flush's usual holds unchanged (29 to 56 ms), the 153 ms did not come again
  (nor in 12 of 13 runs before); the switch stays off. What was left out and could still be taken is
  issue 21 of the fork, in order: a translator round for e5243e4 (the blinking bands on glass at their
  cause; a new key for every shader, `shaders` and `warm`); the port of 34b9685 and e09d42e to the
  records' copy; the rest. Nothing of it is in progress. Not reported by the user: how the menu in
  sections looked in play. Gotchas: `run.conf.default` is ported
  by hand (rows only for switches in this tree; a test of `victory-core` wants a label on every row);
  `docs/CHANGES-FROM-UPSTREAM.md` is of 2026-12-02 and says the menu is not here.
- 2026-12-03, end: `setup.sh` stopped a user at the Mesa step with a hash that was this patch's own: a plain
  `git diff` shortens object names by the checkout's size (7 digits here, 8 there). `radv_compiler` now
  writes the diff with full names and fixed options; the check hash is b9ff86045cb41bb1, the id RADV keys
  on is unchanged (0e9a395, on `main`, pushed). Gotcha: never hash a plain `git diff`.
- A user's logs of an RX 9060 XT 16 GB were read (`~/Downloads/play-20261203-185231.log` holds all three
  sessions; medium preset, 1440p, FSR balanced, 33 ms): at the cap in 60 % of the windows; in heavy scenes
  25.9 fps, 39.5 ms at 8,250 draws with the card 98 % busy; the card's memory down to 0.8 GB free and
  textures late by seconds. Their driver printed no lock line and the stretch was 1 GiB: a build older than
  `main`, the Mesa step having stopped. Nothing of it is in the record: no run of ours.
- 2026-12-03, issue 20 (open; its record is on `main`, the branch is gone), section 17 of the record.
  Read: every root view's address goes to its program as host words and is read with no end emitted; the
  translator knows no size; the stretches come from `draw.rs` `root_word` alone. Built and run
  (`play-20261203-231102`): a root view wanted 64 KiB as a constant buffer, to its title buffer's end as
  another view, the stretch where no buffer holds it or the stage follows addresses. Nothing got better: as
  many pages shown at once, the stretch onward came first as before (the run did not split root views by
  kind: who wanted first hides the bounded ones; only calls counted by kind would), the memo was
  emptied 1,400 to 3,900 times a second (5,400 lookups a frame) and the drive's frame was about 1 ms
  slower; the user saw more stutter. It is out (`docs/tried/root-view-extent.patch`); `crates` is as it
  was. Open, in order: how root views split by kind and buffer (a frame listing of the diagnostics build,
  or one session with calls counted by kind and pool); how far another reader names pages past them; the
  view records' once-only wants; the kernel's pool.
- 2026-12-03, last: two changes of others are on `main` and pushed (5cd4c31), section 16 of the record. Pull
  request 19 of the fork merged and closed (the audio DSP's mono convolutions are computed: radio, phone,
  reverbs; `VICTORY_DSP_DUMP=1`), and kroeeee-eeee's 560437d picked with `-x`
  (`VICTORY_DSTORAGE_LIBDEFLATE=1`, off by default, new C dependency libdeflate 1.26.1). Both build;
  `victory-hle` fails its 5 known only. No measured run: the user verified in play and said to merge.
  Not measured here: frame time with the convolutions on the audio thread; libdeflate's gain on this machine.
  A run at 1080p without upscaling: `./run.sh play VICTORY_OUTPUT=1920x1080 VICTORY_FSR=0
  VICTORY_RENDER_SCALE=1.0` (an empty `VICTORY_FSR=` is refused).
- 2026-12-03, night: issue 18 is closed and merged; its follow-up is issue 20 of the fork. Section 15 of the
  record has every step. What a first touch (and everything else that touches GPU memory) waits for: a
  `GEM_VA` call asleep in the kernel's pool of command memory for page table updates (`amdgpu_sa_bo_new`,
  1 MB [from memory of the kernel's source]) with the reservation of the title's address space held; it
  happens when a flush makes 300 calls and more, 45 times on a drive. Three traced runs; the trace script
  (`local/perf/wine-trace.bt`, not in git) now times waits for a reservation and for that pool by entry and
  return. The second trace's sleep times were wrong and are withdrawn in the record.
- On `main` from it: the driver's lock line by who takes it; staging blocks that stay 120 s and are 16 MB
  (stalls by their making 13 to 3 on a drive; about 1.5 GB more RAM held, noted on issue 9); the driver's
  per-buffer index of shown ranges; counts on the `lazy pages:` line (shown at once by who first wanted the
  address; shown pages at their unmap asked for, only touched, neither); a root view's stretch onward at 64 MB
  where 1 GiB was (`VICTORY_ONWARD_MB`): a copy taken away holds the driver's lock 0.05 ms where 1, maps wait
  half as long, and the user saw barely any flicker.
- Tried and out, under `docs/tried/`: the residency's thread at normal priority; a driver thread that wrote
  ranges ahead (a burst larger than the pool cannot be spread); the stretch at 16 MB (more flicker, wrong
  textures, sound cut; no figure better); pages shown only when asked for lately (`show-when-asked.patch`:
  a third fewer ranges on the walk, a tenth on the drive, more flicker).
- Open, in order: issue 20 (how far a translated shader reads past a root view's address; half of the pages
  shown to the card are covered by that stretch alone); the kernel's pool (`AMDGPU_IB_POOL_SIZE`, for whoever
  builds the kernel); the text missing on some signs (seen with 64 MB, may be older, not looked into); where
  the flicker of earlier runs came from (it was there without that day's changes; not looked into).
- Gotchas of this session: `commit.draft()` does not see files written by a script (`take` them); a `kprobe`
  in the trace script recorded nothing where `fentry` does; a trace started on a running game hung, start it
  before the game; durations from scheduler probes must be checked against entry and return times.
- 2026-12-03, late: issue 6 is closed and merged (`main` at 955b1a8). Issue 18 of the fork (a first touch of
  title memory takes up to a frame) is on the branch `first-touch-mapping`, section 15 of the record. Read: a
  wait for `Um::state` is a wait behind someone else's call of the driver, so the driver's mapping call is the
  one suspect; in the trace of 2026-12-02, 126 of 128 slow mapping calls made no slow system call of their own:
  they wait for the driver's lock (`um->lock`), which is held across `GEM_VA` calls by unmaps, flushes, a
  move's swap [inference for who]. Built: the driver's lock by who takes it, a line every 10 s
  (`patches/mesa.patch`, winsys only, pipeline key unchanged, Mesa rebuilt). Its run (`play-20261203-175403`):
  a map's own work is under 3 ms and it waits 19 to 41 ms for the lock on the drive; the longest holder is the
  flush at a submit (36 to 54 ms, also 31 to 42 on the walk), the largest in sum the taking away of copies
  (1.5 ms a call for a walk over every shown range, 1.4 s of every 10 s); the lock is held 23 % of the drive.
  Open, the user's to choose: (1) a copy taken away without the walk (a per-pool index in the driver, and the
  pages of one write in one call); (2) what makes a flush take a frame: a traced run with sudo
  (`local/perf/wine-trace.sh`; its RADV probes name functions that were renamed since) [inference from the old
  trace: `GEM_VA` waiting for the shared reservation while a recording thread creates a buffer].
- 2026-12-03, evening: issues 14 and 3 are closed, their branches merged into `main` (8af3ff0) and deleted.
  Issue 6 of the fork (the guards' lock on the drive) is on the branch `guards-lock` (not pushed, not on
  `main`), section 14 of the record. The issue's suspect is out (the kernel's read and write take the lock 0.2
  times a frame). Built: a line of the frame lines with every taker of the lock and the parts of a page's
  making. Its run (`play-20261203-172854`): a fault on lazy memory held the lock shared up to 39 ms while the
  driver mapped its page, and all others waited 3.3 ms a frame. Built: the page is made before the lock is
  taken (`watch::open_touched`). Its run (`play-20261203-173829`): waits 0.21 ms a frame, none over 6 ms; the
  frame and the dips unchanged (the slowest windows 21.7 to 22.9 fps, preparing up 0.5 to 1 ms, not explained).
  The dips go with the making of pages, not with this lock: the driver's mapping call (27 to 35 ms) and waits
  for `Um::state` (12 to 46 ms). Kept by the user (nothing wrong seen; the frame's figures inside the spread of
  the day's runs, the slowest window the lowest of five by 1.1 fps; a control is the revert of 70575d5) and
  merged into `main`. Issue 6 has no comment and is open. Next: who waits for `Um::state` and why the driver's
  mapping call takes a frame (the residency holds that lock across its calls of the driver).
- 2026-12-03, later still: issue 3 of the fork, on the branch `ram-pools-card-reads` (off `floor-l2-mode2`, not
  pushed, not on `main`), section 13 of the record. Built: the `page reads:` line (`VICTORY_PAGE_READS=1`). Its
  run (`play-20261203-164235`): pool 15 is one buffer use in 9,000, so the two unbuilt changes of
  `docs/DESIGN-UM-COPIES.md` are not worth building for frame time; pool 7 holds 44 % of the uses a frame of
  title buffers in place, in RAM, written by the CPU each frame. Sized on the floor (`floor_buffer_reads`, the
  `L` rows of `floor_mesh`): a read from shared memory costs nothing back to back and 0.5 to 3.7 microseconds
  more behind a barrier, 0.3 to 1.4 ms a frame for pool 7 [inference]; nothing proposed. The tables' marks of
  pages the card reads in its copy of the view heap are out (`records::in_copy`); run `play-20261203-170336`:
  marks 42,296 to 0 a frame, a fifth fewer pages watched, pool 7 and the frame unchanged. Kept for now by the
  user, who saw nothing new. Not settled: whether it has any bad effect (one run, the log's few more warnings
  not looked into); a control is the revert of 9561dae. Issue 3 is not closed or commented on yet.
- 2026-12-03, later: issue 14 of the fork, on the branch `floor-l2-mode2` (not on `main` until the user says). The
  floor ran four times, `RADV_LAZY_L2_WRITEBACK` unset and 2, without and with `nosam` (section 6 of the record,
  "The floor with `RADV_LAZY_L2_WRITEBACK=2`"; `local/perf/floor-l2-20261203-151718/`). Lines read again from
  system memory behind a barrier are refills (0.60 to 0.01 microseconds); first reads and constants set every
  dispatch under `nosam` hold; a record chain falls by 0.18 of 0.49. Step 14 is closed: at most about 0.75 ms a
  frame [inference], the mode stays off. No game run, no change of default. The floor's header prints the mode.
  Not looked into: why `after(DRAWS)` and `after(SHADERS)` did not move, and why a first read from the card costs
  0.27 when a refill costs 0.01.
- 2026-12-03: upstream's features for the player are on `main` and pushed (65 picks and one port; section 12 of
  the record): frame generation, keyboard and mouse, DualSense and DualShock, the `F1` menu with presets, the
  interface plane, black bars, LOD and glass switches. FSR stays `VICTORY_FSR`; `run.conf.default` is new (the
  menu's rows). `victory-gpu` fails 6 now, not 11 (`AGENTS.md`). With `run.conf` as it is no figure moved
  (`play-20261203-154135`: 31.3 / 35.1 ms at 9,000 draws where 31.6 / 34.7 were).
- Frame generation: with AMD's proxy the game rendered 22 fps where 29 were; direct
  (`VICTORY_FIDELITYFX_FRAMEGEN_DIRECT=1`) rendered 28.6 and showed 58 a second, but without
  `VICTORY_UI_PLANE=3840x2160` the interface glitches. The user tried the three together: the interface is whole,
  fast moving objects still ghost. The README warns to set the three together.
- `run.sh` stops on a binary older than the checkout (`victory.source`, written by `build.sh`; `RUN_STALE=1`) and
  on frame generation without its DLL, with a desktop notification (tried on GNOME only). After a commit that
  touches source, build before a run.
- Open from this: the Sony controllers and `VICTORY_KBM_PC` are not reported on; KDE, Hyprland and a start from
  Steam are not tried for the notification. Not taken and the user's to decide: 1ddfa86 (no `unshare` under
  Proton; the first thing to look at if a DualSense's light bar and triggers do nothing), the translator changes
  47f5223, 36df108, ca165e7 (new shader keys: a round of their own).
- 2026-12-02, later: research, counters, the texture passes on a thread of their own and the guard change. All of it
  is on `main` and pushed (the branch `pin-and-counters` is gone). `main`: 29.6 fps, 34.1 ms a frame at 9,742 draws,
  title textures 71 ms late on average where they were 1.6 s (`play-20261202-194149`); against the `main` before it
  (`play-20261202-150300`) the walk's frame time is the same and the drive's 1.3 ms more at 9,000 draws, which the
  user accepts as the price of textures on time.
- The user wants few measured runs for an item: two or three in all, no run for every small step (`AGENTS.md`, How a
  change goes, 7).
- Two research reports, read from source and the record, citations not checked line by line:
  `docs/RESEARCH-VICTORY-PERF.md` and `docs/RESEARCH-UNIFIED-MEMORY-STACK.md`. Both find the card the limit (busy
  98 %, a serial chain of about 12,000 small pieces a frame) and no single large gain for the mean frame; the memory
  layer costs hitches, not the mean.
- RADV's pipeline cache key is pinned (`RADV_BUILD_ID` in `setup.sh`); a Mesa rebuild kept the key and `warm` made
  nothing.
- The diagnostics run for the reports' open questions (`play-20261202-170019`, section 10 of
  `docs/ARCHITECTURE-PERF.md`; counters in 2fa6df9, `VICTORY_PAGE_AUDIT=1`, scopes with `VICTORY_PORT_TIMES=1` in the
  diagnostics build): of 1,986 pages on the card the CPU reached, the card had changed 8; pool 15's bouncing pages
  are first read (2,252 of 3,095), pool 7's first written (806 of 811); CPU reads of the card run at 27 MB/s plain
  and 437 MB/s streamed; placed copies and joints take 0.13 ms of card time a frame, clamp passes 0.57 ms.
- `docs/PLAN.md` is the one-screen overview of what is done and what is left; keep it current.
- Open, in order:
  1. Done and on `main`: a copy on the card beside a page's own memory (`docs/DESIGN-UM-COPIES.md`), and a page the
     card writes stays in RAM once the CPU came back to it. Three runs: the longest touch wait is 3.4 to 14.0 ms on
     average where 30.7 was; frame time at the same draws is unchanged (the 36.8 ms of one drive was variance).
     `written_to_shown` did not rise with them: the 68 ms of one run was a line taken in the game's menu (rule
     now in `AGENTS.md`); without such lines the runs read 23.5 to 45.9 ms, 33.0 before the copies.
  2. Resolved records are sized on the floor and dropped (0.1 to 0.67 ms a frame; section 10 of the record).
     Mesh draws as state-template executions are tried on the floor and dropped too (the game's runs are 2.25
     executions long, a template wins from 3.5). The title's compute queues on a host compute queue
     are dropped as well: the title's queues take turns 13 times a frame through value waits in its lists
     (`play-20261202-213857`), so little is left to overlap. The numbered plan is done; what is left is the
     "later" row and what was never measured (`docs/PLAN.md`).
  3. The drive's preparing, accepted by the user: 6.4 ms a frame against 4.3 before the texture thread. Tried and
     taken out (`docs/tried/stream-uploads.patch`, branch `stream-uploads`): a slot left alone while a
     DirectStorage request is on its way to its texture; 13 slots a frame, no figure of the frame moved. Not read:
     what the other 65 slots a frame that are uploaded before a write are.
  3b. The bursts of late textures on the drive are waves of host copies let go as the card fills to the textures'
     line. The trial with `VICTORY_TITLE_VRAM_MB=1536` failed (`play-20261202-221522`: 6 to 7 ms a frame more, the
     textures at their line again within the drive); do not repeat it.
  3c. What might be worth a look is in `docs/PLAN.md` ("Might be worth a look") and in issues 2 to 9 of the fork
     (label `investigate`), each with a brief for a person and the details for an agent. Nothing is in progress.
  3d. Upstream's second round (d044248 to 32b136e) is picked onto the branch `upstream-1202`, checked and run
     (`play-20261202-223930`, section 11 of the record): no figure moved, the two perf picks included; kept as
     upstream's. Not on `main` until the user says. 1ddfa86 (no `unshare` under Proton) is left for the user to
     decide.
  4. From before: pages refused in `move_batch` take the wave's budget again at every wave; moving takes 11 to 17 s
     of the residency thread in two minutes; waits for the shared reservation (121 in two minutes at the last trace).
  5. Clean-ups: the thread that makes pages ahead of a first touch (7c7e524, no gain measured), and the
     measurement-only fields of the `picked_textures` frame line.
  6. From other trees, undecided: `VICTORY_THIN_ORDER`, the early depth test (b97c80a), the launch guard (17d812f);
     upstream's FSR and interface plane work against ours (the `fsr-output` branch is still on the fork).
- Gotchas: `descriptor::tests::views_die_with_their_resource` crashes the whole test run and is skipped (cause not
  known). `victory-hle` has five failing tests that predate this session (three in `gameinput`, one in `net`, one in
  `xgamesave`), not looked into. The `fork` remote was renamed with the repository; the local folder is still
  `VIctory-xmem`. `local/cache/pipelines/` holds two key folders (7.8 GB each); the older one, `…b8fa4cd6e701b9c9`,
  can go. `run.conf` is the commented file of `run.conf.example`; the one before it is
  `local/run.conf.before-rdna-profile`. Documents the record names as `PERF-PLAN.md`, `RESEARCH-*.md` and
  `docs/reviews/` are in the history at 71955de.
