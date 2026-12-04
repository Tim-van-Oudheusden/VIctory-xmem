# Weak points, strengths and opportunities of the current build

Status: research, 2026-12-04, written against `main` at ac988f8 on the branch `research-weak-points`. Nothing
was built or run for it: no game, no test, no build. It reads the record (`docs/ARCHITECTURE-PERF.md`, "the
record" below), the logs under `local/run` and `local/perf`, the source, the fork's issues and the kernel's
source, and computes across runs where the record gives one run at a time.

Conventions:

- A run is `play-YYYYMMDD-HHMMSS` (its log in `local/run`); go times are the record's.
- "Computed here" means a figure taken from the logs for this report; section 11 says how each was made, in a
  line, so it can be made again. The scripts were throw-away (`/tmp`), not in the tree.
- `[inference]` marks what was neither measured nor read in source.
- "The 15 runs" are the comparable set: `play-20261203-164235`, `-170336`, `-172854`, `-173829`, `-175403`,
  `-191915`, `-193128`, `-202114`, `-203925`, `-205207`, `-210227`, `-212938`, `-231102`,
  `play-20261204-002052`, `-002810`. Same machine, `run.conf` as it is (FSR quality, 2560x1440, no cap, ray
  tracing off), same spot and route (about 60 s on foot, about 60 s driving), release build, no trace. Six of
  them carried a change that was later taken out or a switch (`-164235` the page reads count, `-193128` the
  index, `-202114` the write-ahead thread, `-212938` pages shown when asked, `-231102` root views by kind,
  `-002810` `VICTORY_KEEP_HOST_BUFFERS=1`); the record found no figure of the frame moved by any of them, so
  they are used as fifteen samples of one state. Runs with other routes or settings are named where used and
  not mixed in.

## 1. In short

1. **The mean frame is the card's, and the card is not full.** Over the 15 runs the card is busy 98.2 to
   98.9 % of the time by the log's clock and 95 to 96 % by sysfs, the submitting thread stands 13.6 to 14.9 ms
   of a 33 ms frame waiting for it, and board power is 191 to 205 W of a 330 W cap. Something always runs, little
   of the card at once: the row of about 12,000 small pieces the record describes. The CPU is not the limit of
   the mean. PCIe is not either: at most 0.7 GB/s crosses a link that carries 31.5.
2. **The frame figures of every run so far are one second in five.** The `stats: frame` line is printed every
   5 s and holds the last second only (`host.rs:7794-7870`, `:8106`). The per-second lines hold all of it. No
   normal run has frame times per frame, so 1 % lows were never measured. The one log that has every present
   (`play-20261203-155525`, frame generation without the proxy) reads: mean 35.3 ms, 99 in 100 under 78.9 ms,
   4.0 % of frames over 60 ms, 1 % low 11.3 fps against 28.3 on average. The second lines of the 15 runs fit
   a tail about three quarters as heavy [inference from 21 events].
3. **The walk is steady, the drive is not.** Per second, at 9,000 indirect executions: 30.6 to 31.9 ms on the
   walk, 35.1 to 37.2 ms on the drive. Seconds 4 ms and more over their run's line: 7 of 905 on the walk, 125
   of 905 on the drive. In those seconds the card is still busy; what rises is the submitting side's own work
   (pages made, refreshes, full waits, texture bytes). A long single frame is the submit side late, not the
   title: the frame after a long one comes after 17 ms.
4. **What is found in long frames and slow seconds**, in order of evidence: a flush at a submit asleep in the
   kernel's 1 MiB pool of command memory for page tables (traced, 45 to 50 on a drive; the pool's size is a
   constant in the kernel, no parameter); the title making a new shadow map (in 31.5 % of the long frames of
   the one per-frame log, in 0.8 % of the others; not a slow kernel call, by a trace); a decoration bake
   (14.4 % against 0.9 %); a pipeline bound for the first time (12.3 % against 3.1 %).
5. **The lock at 30 fps holds on 3 to 6 ms of room.** With FSR performance and the cap the card is still
   busy 83 to 91 % of the time. 7.5 % of 2,239 capped seconds are under 28 fps; in them the scene has 15 % more
   draws, twice the pages are made and the card is at 94 %. A new zone is more draws and streaming at once,
   and the room is gone.

The opportunities, in order (section 9 has all of them):

1. Measure frames, not seconds: per-second figures and the 1 s overshoot in `tools/analyze.py` from the lines
   already there, and `VICTORY_PRESENT_TIMING=1` in measured runs. No change to the game. Everything below is
   judged by it.
2. Fewer draws by the switches that are already in the tree (`VICTORY_LOD_SCALE`, `VICTORY_SMALL_CULL` and the
   rest, the presets): about 1.2 ms for each 1,000 draws, uncapped and as room under the cap. Never run here.
3. The translator round of issue 21 (e5243e4 with the three left out before) and, in the same round, the port
   of 34b9685 and e09d42e: one pass of `shaders` and `warm` for the blinking glass and for 0.1 to 0.67 ms a
   frame sized on the floor.
4. The pages shown to the card (issue 20, its step 1 from a diagnostics listing) and, for whoever builds a
   kernel, the pool at 4 MiB: the one traced cause of flushes of 20 to 55 ms.
5. One session that settles what the logs cannot: every present timed, per-thread CPU by `top -H`, the
   scope's memory pressure, with crashes and a new zone marked. It decides the CPU items of issue 15 and the
   physics question, for which there is no data today.

## 2. The machine and the settings

Read from the system on 2026-12-04:

| | Value | Where |
|---|---|---|
| Processor | Ryzen 7 7800X3D, 8 cores, 16 threads, one L3 of 96 MiB shared by all | `lscpu`, `cache/index3/shared_cpu_list` 0-15 |
| CPU governor | `performance`, `amd-pstate-epp`, preference `performance`; no `sched_ext` scheduler | `cpufreq/*`, `/sys/kernel/sched_ext/state` |
| RAM | 31,917,804 kB; swap 15,958,524 kB; transparent huge pages `madvise` | `/proc/meminfo`, `transparent_hugepage/enabled` |
| Card | RX 7900 XT (1002:744c rev cc), VRAM 21,458 MB, all of it visible to the CPU; GTT 16,342 MB | `mem_info_vram_total`, `mem_info_vis_vram_total`, `mem_info_gtt_total` |
| Resizable BAR | region 0 is 32 GB | `lspci -vv -s 03:00.0` |
| PCIe link | 16.0 GT/s, 16 lanes, at the card and at both bridges above it; the root port can do 32.0 GT/s, the card 16.0 | `current_link_speed`, `current_link_width`, `max_link_speed` of 0000:03:00.0, 02:00.0, 01:00.0, 00:01.1 |
| Card power | cap 330 W (`power1_cap`), default 274 W, most 333 W; performance level `auto` | hwmon, `power_dpm_force_performance_level` |
| Card clocks | shader clock top level 2,129 MHz listed, 2,771 to 2,776 MHz at the median in play; memory clock 1,249 MHz, its top level, in every sample of three runs | `pp_dpm_sclk`, `pp_dpm_mclk`; `samples-*.csv` of `-002052`, `-210227`, `-153456` (computed here) |
| Kernel | 7.3.5-ogc3.1.fc45; boot line has `amdgpu.ppfeaturemask=0xfff7ffff`, `amd_iommu=on iommu=pt`, `split_lock_detect=off` | `uname -r`, `/proc/cmdline` |
| amdgpu parameters | `sched_hw_submission` 2, `sched_jobs` 32, `vm_update_mode` -1 (the defaults) | `/sys/module/amdgpu/parameters` |
| Mesa, vkd3d-proton | Mesa 26.3.1 (fec8830, 2026-11-18) with `patches/mesa.patch`; vkd3d-proton at 71cae09 (2026-11-25) with its two patches; Mesa built `--buildtype release`, no LTO, no `-march` | `deps/mesa/VERSION`, `setup.sh:11`, `:178-181` |
| Game build | `-C target-cpu=x86-64-v3`, thin LTO, one codegen unit; a heap of our own over mimalloc | `build.sh:20`, `Cargo.toml:76-79`, `crates/victory-gpu/src/port_heap.rs:182`, `crates/victory-gpu/Cargo.toml` |
| Runtime | GE-Proton11-16; the game runs in a systemd scope with `MemoryMax` = available memory less 8,192 MiB and `MemorySwapMax=2G`, under `unshare -rnm` | the log's first line; `run.sh` (the `systemd-run` line) |
| Settings measured | `VICTORY_OUTPUT=2560x1440`, `VICTORY_FSR=quality` (rendered 1706x960), `VICTORY_BVH_BUILDER=0`, `VICTORY_FRAME_INTERVAL_MS=10` | `run.conf`; the log's `FidelityFX: upscaler context` line |

The link figure: 16 GT/s a lane with 128b/130b coding
([PCI-SIG, PCIe 4.0](https://pcisig.com/faq?field_category_value%5B%5D=pci_express_4.0)) is 1.97 GB/s a lane,
31.5 GB/s for 16 lanes, each way, before packet overhead (computed here).

## 3. Where a frame's time goes now

### The 15 runs, every second of each

Frame time is per second (section 11, M1); the waits are means of the `stats: frame` lines; busy and idle are
means of the `stats: clock` lines; the last two columns are the sysfs samples.

| Run | Seconds | Frame ms: mean, median | 95 in 100 under, 99 under, slowest second | Waiting for the card (`gpu_wait_ms`) | Preparing | Card busy, log | Card idle a frame | Busy, sysfs | Power |
|---|---|---|---|---|---|---|---|---|---|
| `1203-164235` | 114 | 33.7, 33.1 | 40.3, 42.7, 44.4 | 14.1 | 5.75 | 98.3 % | 0.63 ms | 95 % | 198 W |
| `1203-170336` | 126 | 33.5, 33.2 | 39.9, 42.7, 44.8 | 13.6 | 5.71 | 98.2 % | 0.62 | 95 % | 199 W |
| `1203-172854` | 121 | 33.5, 33.0 | 41.1, 44.1, 44.7 | 14.5 | 5.09 | 98.2 % | 0.63 | 95 % | 197 W |
| `1203-173829` | 117 | 33.6, 32.8 | 41.9, 44.3, 46.1 | 14.7 | 5.94 | 98.4 % | 0.60 | 95 % | 191 W |
| `1203-175403` | 129 | 33.4, 32.7 | 40.2, 43.8, 45.7 | 14.2 | 5.73 | 98.4 % | 0.60 | 95 % | 197 W |
| `1203-191915` | 129 | 33.9, 33.1 | 39.5, 41.4, 45.7 | 14.5 | 5.93 | 98.5 % | 0.54 | 95 % | 196 W |
| `1203-193128` | 112 | 34.8, 34.2 | 43.6, 50.2, 50.8 | 14.9 | 6.55 | 98.4 % | 0.63 | 95 % | 195 W |
| `1203-202114` | 123 | 33.0, 32.2 | 39.2, 41.7, 44.2 | 14.9 | 5.23 | 98.6 % | 0.49 | 96 % | 199 W |
| `1203-203925` | 118 | 34.2, 33.7 | 40.2, 41.8, 42.6 | 14.4 | 6.03 | 98.4 % | 0.59 | 95 % | 196 W |
| `1203-205207` | 119 | 33.4, 32.9 | 38.2, 43.2, 44.5 | 14.7 | 5.72 | 98.6 % | 0.50 | 95 % | 193 W |
| `1203-210227` | 126 | 33.5, 32.9 | 38.9, 41.4, 41.7 | 14.8 | 5.83 | 98.7 % | 0.44 | 95 % | 205 W |
| `1203-212938` | 120 | 33.2, 32.6 | 39.1, 42.6, 44.2 | 14.8 | 6.08 | 98.9 % | 0.39 | 96 % | 200 W |
| `1203-231102` | 120 | 33.0, 32.5 | 40.0, 41.8, 44.2 | 14.6 | 6.22 | 98.9 % | 0.38 | 96 % | 199 W |
| `1204-002052` | 119 | 33.2, 32.5 | 39.3, 41.3, 41.9 | 14.5 | 5.71 | 98.6 % | 0.52 | 95 % | 200 W |
| `1204-002810` | 117 | 33.2, 32.7 | 38.0, 39.6, 41.1 | 14.8 | 5.92 | 98.6 % | 0.47 | 96 % | 200 W |

Checked against `tools/analyze.py` for `play-20261204-002052` (go 23:22:26): it prints 33.11 ms, 14.52 ms of
waiting, 5.71 ms of preparing, 98.6 % busy, 95.3 % and 200 W, as the row has.

The walk and the drive apart (first and second half of each run's seconds, as the record splits them; frame
time brought to 9,000 indirect executions a frame at 1.2 ms for 1,000; computed here):

| | Walk, range over the 15 runs | Drive, range over the 15 runs |
|---|---|---|
| Frame at 9,000 executions | 30.6 to 31.9 ms | 35.1 to 37.2 ms |
| Median second; 95 in 100 seconds under | 30.6 to 32.3; 32.5 to 35.8 ms | 34.0 to 36.7; 39.1 to 48.5 ms |
| Slowest second | 33.9 to 39.1 ms | 41.1 to 50.8 ms |
| Card idle a frame (`idle_ms`) | 0.09 to 0.28 ms | 0.67 to 1.08 ms |
| The submitting thread stood for the card (`stood_ms`) | 14.5 to 15.3 ms | 13.2 to 15.2 ms |
| Lists translated, all threads together (`list calls translated`) | 46 to 53 ms a frame | 50 to 58 ms a frame |
| Seconds 4 ms and more over the run's own line | 0 to 2 a run, 7 of 905 | 3 to 15 a run, 125 of 905 |

Pooled, the 905 seconds of the walks have a mean of 31.2 ms and 99 in 100 under 35.8; the drives' 905 a mean of
35.9 ms and 99 in 100 under 44.4, the slowest 50.8 (`-193128`, 18:35:15).

### Is the CPU the limit?

Not of the mean frame. By what the logs hold:

- The card has work 98.2 to 98.9 % of the time. It stands without any for 0.4 to 0.6 ms of a 33 ms frame
  (`stats: clock`, the table above).
- The thread that sends the work (`victory-submit`) prepares for 5.1 to 6.5 ms a frame and then stands 13.6
  to 14.9 ms because 256 lists are in the air (`submissions sent ahead`: "256 lists in the air 2.5 (13.7 ms)" at
  23:23:30 of `-002052`). It is ahead of the card by nearly half a frame.
- The ten translating threads take 46 to 58 ms of thread time a frame between them: about 1.5 of the 16
  logical processors (computed here from the `list::thin` line).

Partly, on the drive. There the card stands idle 0.67 to 1.08 ms a frame, four times the walk's, and in the
drive's slow seconds 2.3 ms (section 4). In those seconds the side that feeds the card is late.

Which thread: the logs time our own threads only. They have no line for the title's threads and nothing
samples processor time per thread; Wine gives thread times in 10 ms steps, which is why the record does not
take them (section 9 of the record, the run to measure). So "which thread is short" cannot be answered for
the title's side. What the lines do say for ours: in a slow second the sender's busy time rises by the whole
excess (33.1 ms a frame against 26.0, correlation +0.86 with the excess over 905 drive seconds), the time
making pages rises from 2.0 to 7.0 ms a frame (+0.67), refreshes from 4.3 to 7.4 ms (+0.65), and its wait for
the card does not rise (14.0 against 14.4, -0.04) (computed here, section 11, M5). So the late thread is
`victory-submit` with what it waits for besides the card: page making, refreshes, the driver's lock.

Another machine shows the other state: on a Ryzen 7 5700X3D with an RX 7900 XTX the card was busy 55 to 70 %
and preparing took 13 ms a frame (issue 11, its own runs). The 7800X3D here is ahead of that, by a margin that
is not large on the drive.

### Is the card under-utilised? Does it wait?

- It is busy and not full. Power is 191 to 205 W on average, 58 to 62 % of the 330 W cap and 70 to 75 % of
  the 274 W default; the memory controller is 8 % busy (the samples of the 15 runs). The record's sample of
  the card's own registers (section 1; `local/perf/gpu-status-20261201-022210.txt`, an older build): a shader
  stage busy in 79.7 % of samples, the command processor held at a barrier's drain in 33.9 %. That sample was
  not taken again on the current build.
- It does not wait for the bus or for memory: section 5.
- It waits for work 1.2 to 1.8 % of the time on average, 2 to 3 % on the drive.
- It is not held back by its clocks in the main, but they dip: of 3,362 sysfs samples in play over the 15
  runs, 106 (3.2 %) show a shader clock under 2,000 MHz (most near 1,570, some 10 to 54) while the card reads
  88 to 98 % busy (computed here). The record's floor passes ran at 2,805 to 2,835 MHz with the clocks held
  (section 6) against a median of 2,771 here: 1 to 2 % [inference for what that is worth in frame time; issue
  16, item 2, puts it at 3 to 4 % at most].

So the answer of the two earlier reports stands: the limit is how long the row of small pieces takes on the
card, not how much the card can do at once, and no part of the CPU, the bus or the memory controller is at its
limit in the mean.

## 4. Where the dips and the 1 % lows come from

### What the logs can and cannot say

- The `stats: frame` line comes every 5 s and holds the last second: `fps`, `frame_ms`, `preparing_ms`,
  `gpu_wait_ms`, `draws`, `texture_mb` are divided by that second's frames, and the line is skipped on four
  seconds of five (`crates/victory-gpu/src/host.rs:7794-7812`, `:7911`, `:8106-8120`). Every "5 s window" of
  the record and of `tools/analyze.py` is such a sample. The record found this for the texture pass's figures
  (section 9, "Correction") and not for the frame's own.
- The lines that come every second (`stats: clock`, `stats: sender`, the guards' lock, the relay, the list
  threads) give the frame count and so the frame time of every second (M1). That is five times the data, and
  it is what this section uses.
- No line gives a frame's own time. The slowest 1 % of frames, which is what a 1 % low means, cannot be
  computed from a normal run. The line that does it exists: `VICTORY_PRESENT_TIMING=1` logs every present
  (`host.rs:8771`, `:9031`, `:9148`; `README.md:412`). One log has it.

### The one log with every frame

`play-20261203-155525` (go 14:57:26; frame generation without the proxy, `VICTORY_PRESENT_TIMING=1`,
otherwise `run.conf`). The time between consecutive presents of rendered frames, 3,685 of them in 130 s
(computed here, M7):

| | All | Walk (first half) | Drive |
|---|---|---|---|
| Mean; median | 35.3; 34.0 ms | 33.2; 32.6 ms | 37.8; 35.8 ms |
| 95 in 100 under; 99 under; longest | 54.5; 78.9; 124.6 ms | 43.1; 65.3; 89.0 ms | 64.7; 84.2; 124.6 ms |
| Frames over 45 / 60 / 80 / 100 ms | 9.0 / 4.0 / 0.9 / 0.08 % | 3.9 / 1.7 / 0.2 / 0 % | 14.7 / 6.6 / 1.6 / 0.17 % |
| Average fps; 1 % low (mean of the slowest 1 %); 0.1 % low | 28.3; 11.3; 9.1 fps | 30.2; 13.6; 11.4 | 26.5; 10.5; 8.5 |

- 146 frames took over 60 ms: one every 0.9 s on average, 33 on the walk and 113 on the drive. 82 of the 127
  seconds hold at least one.
- 11 % of the time is spent in frames over 50 ms.
- A long frame is followed by a short one: the frame after a frame over 60 ms comes after 16.9 ms at the
  median (34.5 before it). The pair takes 92.8 ms where two usual frames take 67.9. The title had its next
  frame ready; what was late is the sending or the card. (`FRAMES_MOST = 1`: the title waits for the present
  before, `queue/behind.rs`.)
- In the seconds that hold a long frame the card stood idle 0.89 ms a frame, 0.08 in the others; the card's
  idle time in a second follows the frames' excess of that second at +0.86. So a long frame is the card left
  without work: the submitting side was late, not the card slow.

This run had frame generation on, which costs about 1 ms a frame (record, section 12) and may add its own
unevenness. It is one run.

### The same tail in the 15 runs, from the second lines

A second's line is written at the first present a second after the last, so the time between two lines is a
second plus what was left of the frame that crossed it. An overshoot of 60 ms is a frame of 60 ms and more.
A frame of length L is caught so with probability about (L - 60) / 1,018 (M6).

| Overshoot of the second | Walks, 905 s | Drives, 905 s | Expected over 1,810 s if frames were as in `-155525` |
|---|---|---|---|
| 45 ms and more | 14 | 36 | 70 |
| 60 ms and more | 3 | 18 | 26 |
| 80 ms and more | 0 | 2 | 4.2 |
| 100 ms and more | 0 | 0 | 0.3 |

The longest is 96 ms (`-002810`, 23:31:37). The 15 runs have 0.5 to 0.8 of the one log's tail. So without
frame generation about 3 % of frames take over 60 ms, most of them on the drive, and few take over 100
[inference: 21 events, and the shape taken from the other run]. The 1 % low of a normal run is then near 12 to
14 fps on this route [inference]. A per-second view shows none of it: the slowest 1 % of seconds is 27.0 fps on
the walks and 21.5 on the drives.

### What is found in the slow seconds of the drive

125 of the drives' 905 seconds lie 4 ms and more over their run's line (3 to 15 a run); their frame is 41.2 ms
where the others' is 35.0. The card's extra idle time is 25 % of that excess: for the rest the card was at
work. What the same second holds (computed here, M5; the thresholds are mine):

| In the same second | Slow seconds of the drive (125) | The drive's other seconds (780) |
|---|---|---|
| A page made in 15 ms and more, the driver's mapping call at 15 ms and more, a wait for `Um::state` at 15 ms and more, or a wait for the guards' lock at 10 ms and more | 58 % | 17 % |
| of them: the driver's mapping call at 15 ms and more | 40 % | 14 % (of all drive seconds) |
| The title made a new shadow map (the line `depth texture with unordered access`) | 31 % | 17 % |
| A decoration bake | 37 % | 36 % |
| A pipeline bound for the first time, made or translated | 80 % | 66 % |
| None of the four | 2 % | 20 % |
| Texture bytes at 15 MB a frame and more at the next 5 s mark | 50 % | 27 % (of all drive seconds) |
| Host full waits a frame (`ExecuteCommandLists` line) | 115 | 101 |
| Pages made a frame; ms a frame making them | 22; 7.0 | 14; 2.0 |

What a second with each costs, the drive's seconds with it against those without (15 runs):

| A drive second with | Seconds | Frame against the others | Card idle in the second |
|---|---|---|---|
| a wait for `Um::state` of 15 ms and more | 31 (3 %) | +3.4 ms | 61 against 23 ms |
| a wait for the guards' lock of 10 ms and more | 15 (2 %) | +3.6 ms | 48 against 24 ms |
| the driver's mapping call at 15 ms and more | 126 (14 %) | +2.9 ms | 41 against 21 ms |
| a page made in 15 ms and more | 189 (21 %) | +2.4 ms | 39 against 20 ms |
| 20 pages made a frame and more | 184 (20 %) | +2.3 ms | 34 against 22 ms |
| a shader translated in play | 19 (2 %) | +1.7 ms | 35 against 24 ms |
| a new shadow map | 168 (19 %) | +1.6 ms | 30 against 23 ms |
| a pipeline bound for the first time | 539 (60 %) | +1.1 ms | 27 against 21 ms |
| a decoration bake | 330 (36 %) | +0.6 ms | 28 against 22 ms |

On the walk none of these separates anything: 7 slow seconds in 905.

So the drive's slow seconds are the seconds in which memory is made and mapped. That is the record's own
finding (sections 14 and 15) held over 15 runs. The wave of texture copies (issue 2) is in half of them.

### What is found in the long frames

Frame by frame, only in `play-20261203-155525` (146 frames over 60 ms against the 3,539 others; a log line
between a frame's two presents counts; computed here):

| A line of this kind in the frame | Long frames | Other frames |
|---|---|---|
| `depth texture with unordered access` (the host copy of a new shadow map is made) | 31.5 % | 0.8 % |
| `a decoration bake's sources were not what title memory holds` | 14.4 % | 0.9 % |
| `first bind pipeline` | 12.3 % | 3.1 % |
| `textures uploaded ahead of the lists` (a line every 5,000th) | 3.4 % | 0.4 % |
| `a texture already on the card is brought up to date although the card has no room` (every 500th) | 6.8 % | 2.6 % |
| The once-a-second report lines | 4.1 % | 3.4 % |

- The shadow maps are few shapes made again and again: in `play-20261204-002052`, 104 in the session, 27 of
  128x128x6, 36 of 256x256x3, 11 of 256x256x6, 15 of 512x512x3, each at a new address (computed here from the
  lines).
- Making them is not a slow kernel call: in the traced run `play-20261203-211406` a GEM call, flush or
  reservation wait of 5 ms and more lies within 80 ms before 5 of 57 such lines (9 %), and before 7.4 % of
  random moments (computed here from `local/perf/wine-trace-20261203-201408.log`). What makes those frames long
  is not known: the title draws the scene once more into a new map, and we make its host copy, its twin and
  their first states [inference for both].
- The log's lines do not time the report itself as a cause: frames that end within 70 ms after a second's
  report are 2.7 % of the long ones and 5.4 % of all.
- This build is older than the guards' lock line, so the page figures of the table before are not in it.

The other source is the trace. The record's third traced run (`play-20261203-201026`, section 15) found 50
stalls on a drive (two or more kernel calls of 5 ms and more ending together, or one of 10 ms and more), in 41
of the 56 of the run a `GEM_VA` call asleep in the kernel's pool of command memory with the reservation of the
title's address space held; 40 flushes at a submit took 20 ms and more, 36 to 54 ms at the longest of a line.
A flush runs on the thread that submits. Against 113 frames over 60 ms on a drive of the per-frame log, these
are less than half of the long frames [inference: two different runs, and a flush of 20 ms need not make a
frame of 60].

What cannot be said from the data at hand: which of these a given long frame of a normal run holds. That takes
the per-frame line and the trace in one session (section 10).

## 5. PCIe and memory traffic

Computed here from the 15 runs, go mark to end (M8):

| What crosses, or may cross | Rate | From |
|---|---|---|
| Texture bytes brought up (`texture_mb` a frame times fps) | walk 118 to 183 MB/s, drive 286 to 375 MB/s; the highest second sampled 469 to 710 MB/s | `stats: frame` |
| Title buffer copies (`copy_mb`) | 3.4 to 3.6 MB/s | `stats: frame` |
| DirectStorage's decoded bytes written through pool windows | 72 to 82 MiB/s; walk 56 to 66, drive 87 to 111; the highest 5 s 123 MiB/s | `lazy pages:` line |
| Pages moved to the card (64 KiB each) | 32 to 50 a second, 2.1 to 3.3 MB/s | `page residency:` line |
| The CPU's reads of the card ("streamed from VRAM") | 2.9 to 18.4 MiB/s | `unified memory:` line |
| Our own reads of title memory through pool windows, nearly all in RAM | 479 to 563 MiB/s | `lazy pages:` line |

- Up to the card: under 0.4 GB/s on average and 0.7 GB/s at the most, against 31.5 GB/s of the link: about
  2 %. Bandwidth is not a limit, in either direction.
- What costs is the kind of access, as the record measured: the CPU reads the card at 27 MB/s with plain
  loads and at 400 to 565 MB/s with streaming loads (section 10, `play-20261202-170019` and `-192011`); a
  shader's read of memory the CPU shares costs nothing back to back and 0.5 to 3.7 microseconds more behind a
  barrier (section 13, the floor). With pool 1 in RAM the frame was 6 to 7 ms longer (`play-20261202-221522`).
- Issue 12 (an i5-14600KF with this card): 167 to 356 MiB read from the card in 10 s with refreshes of 204 to
  624 ms. This machine reads 3 to 18 MiB/s of the card in play and at streaming speed; no second of the 15
  runs has a refresh figure of that kind (`stats: refresh all_ms`: the highest second of a run is 7.6 to
  24.1 ms a frame; computed here).
  The issue's cause is the slow read on that processor; here it does not show.
- The 480 to 560 MiB/s of our own reads are processor work, not bus traffic: fingerprints of 48 KiB for 190 to
  380 looks a frame and the uploads' sources [inference for the split; the looks are from the
  `picked_textures` line].

## 6. Zone loads and physics events

### Zone loads

No run was made for one, and no log line marks one: DirectStorage's `file opened` lines all come before the
go mark (none in play in any of the 15 runs). What a load looks like has to be taken from seconds that fall
out of line.

Under the cap (nine runs at 33 ms, 2,239 seconds of play; rendered at 1280x720, FSR performance, in seven,
at 1129x635 in one, not logged in one; computed here, M9):

| | Seconds under 28 fps (167, 7.5 %) | Seconds at the cap (1,935) |
|---|---|---|
| Indirect executions a frame | 8,900 | 7,750 |
| Card busy (log) | 94.3 % | 86.9 % |
| The submitting thread stood for the card | 12.8 ms | 1.5 ms |
| Lists translated, all threads | 86.6 ms a frame | 45.1 ms |
| Pages made a frame; ms making them | 21.3; 3.7 | 10.5; 0.6 |
| Longest driver mapping call of the second, mean | 13.1 ms | 1.8 ms |
| A new shadow map in the second | 38 % | 15 % |
| "No room for new textures" line in the second | 17 % | 5 % |
| A shader translated in play | 8 % | 3 % |

In the 14 minutes of `play-20261203-215039` (832 seconds of play) there are 18 episodes under 27 fps, 51
seconds in all, 1 to 12 s long. In 15 of them the card is 92 to 99.5 % busy and the submitting thread stands
10 to 19 ms for it. Pages are made at 6 to 51 a frame (10.5 at the cap), and 12 of the 18 hold a driver
mapping call of 17 to 56 ms.

So a dip under the cap is not a stall with an idle card. It is the card over its 33 ms: more draws, and on
top the streaming's work (pages mapped, textures brought up, full waits). The translating threads take twice
their time for the same calls in those seconds, which means they wait or are off the processor; which of the
two is not in the log.

What the data does not show: where on the map a zone begins, how long the title's own loading threads run,
and whether the scope's memory limit plays a part. `run.sh` gives the game `MemoryMax` of available memory
less 8 GiB; file pages a process reads are charged to its group
([cgroup v2, memory ownership](https://docs.kernel.org/admin-guide/cgroup-v2.html)), so a session that streams
tens of GiB reaches the limit and reclaims inside it [inference: never looked at]. The scope's `memory.events`
and `memory.pressure`, read at the end of a session, answer it without a build.

### Physics events

The data does not go there at all.

- No run has a crash marked. The one note in the record is the reverse: in `play-20261201-205925` the user
  hit other cars twice "which does not usually happen" and the frame times showed no hitch (section 9).
- No log line counts the title's simulation, its threads or their processor time.
- The traces name threads (`title-main`, `victory-list-N`, `victory-submit`, `vkd3d_queue`, `dstorage N`,
  `texture pass`, `page residency`) but record kernel calls of the memory and GPU paths only.

Hypotheses, each `[inference]`, with what would tell:

| Hypothesis | Why it is plausible | What would settle it |
|---|---|---|
| The title's physics and particle jobs do not get processors: about 35 pooled threads of ours and the title's own share 8 cores (issue 15, draft 4), and Wine may not apply any thread priority under `unshare -r` (draft 3) | under the cap the translating threads take twice their time in heavy seconds; on a 5700X3D the same build is CPU-bound (issue 11) | `top -H -b -d 0.5 -p <pid>` through a session with crashes at marked seconds; `ps -L -o tid,ni,psr,comm` once; `ulimit -He` |
| A crash makes new things at once: particles and decals with pipelines never bound, decoration bakes, a new shadow map for a light | each of these is in long frames far more often than in others (section 4) | the per-frame line in the same session: which lines lie in the long frames at the marks |
| The audio work added on 2026-12-03 runs on the title's audio thread: about 1.3 ms of every 21.3 ms with 25 streams (record, section 16, the pull request's estimate) and a crash starts many sounds | new since the build the user compares with, and not measured | the same session with `top -H`: the audio thread's share at the marks; or one session at a commit before cd2d23c |
| Deformed geometry is written by the CPU into pages the card reads (pool 7): pages taken from the CPU to watch fault, and a page that moves makes its toucher wait | pool 7's pages are written first by the CPU (806 of 811, section 10) | the `page touches:` and `picked_textures` lines (`longest_touch_wait_ms`) at the marks |

One session answers all four (section 10).

## 7. At a locked 30 fps with FSR performance

The user's observation: steady, with hitches only where new zones load. What the logs of nine capped runs say
(M9):

| Run | Seconds of play | At the cap (29.5 fps and more) | Under 28 fps | Card busy (log), all / at the cap | Card idle a frame |
|---|---|---|---|---|---|
| `1202-224823` (rendered 1129x635) | 101 | 87 % | 5 | 86.5 / 85.0 % | 4.5 ms |
| `1202-225140` | 106 | 76 % | 15 | 91.4 / 90.1 % | 2.9 ms |
| `1202-230806` | 294 | 94 % | 8 | 85.3 / 84.8 % | 5.3 ms |
| `1203-001609` | 114 | 95 % | 2 | 89.2 / 89.0 % | 3.6 ms |
| `1203-002553` | 112 | 85 % | 5 | 89.4 / 88.1 % | 3.5 ms |
| `1203-003609` | 142 | 86 % | 11 | 82.6 / 82.7 % | 5.8 ms |
| `1203-153456` (go 14:37:47; sysfs 87 % busy, 184 W) | 247 | 85 % | 18 | 88.5 / 87.1 % | 3.8 ms |
| `1203-215039` | 832 | 85 % | 78 | 88.2 / 86.8 % | 4.0 ms |
| `1203-221431` | 291 | 84 % | 25 | 90.2 / 89.2 % | 3.5 ms |

- At the cap the card works 83 to 90 % of a 33.3 ms frame: 28 to 30 ms. The room is 2.9 to 5.8 ms a frame.
- Performance in place of quality buys little of it. Uncapped with FSR performance
  (`play-20261202-225819`, 480 seconds of play, no go mark) a frame is 29.4 ms at 7,780 executions, 30.9 ms
  brought to 9,000; with quality the same evening (`-223930`) 34.0 ms at 9,000: about 3 ms for 44 % fewer
  pixels, on routes that are not the same (computed here). The record says the same from the other side:
  resolution barely moves the frame, draws do (section 1).
- So the lock is steady because the usual frame fits with a tenth to spare, and it breaks wherever the frame
  needs a tenth more. The limit at 30 fps is the same row of pieces as uncapped. A new zone adds draws
  (8,900 against 7,750 in the seconds that fall) and streaming's work at the same moment.
- Under the cap the long-frame tail is thin: 14 seconds with an overshoot of 50 ms and more in 2,239 (0.6 %),
  one of 80 ms and more. A cap hides the unevenness that the uncapped run shows, because a late submission
  still lands inside the frame's time [inference for the reason; the counts are computed here].

Each 1,000 draws less is about 1.2 ms more room (the record's slope; 1.0 to 1.5 ms per 1,000 executions on the
walks of the 15 runs). That is the cheapest lever for the lock: section 9, item 2.

## 8. Strengths: what the last days' work mended

Where the mean stood and stands: the control of 2026-12-01 (`play-20261201-150936`) ran 27.1 fps, 37.1 ms at
9,569 draws, its line at 9,000 draws 36.3 ms (record, section 9). `play-20261204-002052` runs 30.4 fps, 33.1 ms
at 9,345 draws, 31.2 ms on the walk and 35.2 on the drive at 9,500 (section 18).

| What | Before | After | Runs, record section |
|---|---|---|---|
| The texture passes' time bounded, then ordered (allowance, one walk, kept order) | slowest second 71.5 ms; line at 9,000 draws 36.3 ms | no second over 42 ms; 30.9 ms | `-201247` to `-213214`, section 9 |
| The texture passes on a thread of their own | title textures 1,613 ms from write to screen, a tenth over 8 s | 74 ms, nine tenths under 66 ms; the walk's frame the same, the drive's 1.3 ms more (accepted) | `-150300`, `-191006`, `-194149`, section 10 |
| A look leaves a broken write guard open | guards set 56.6 a frame on the walk, 29.8 on the drive; the walk's preparing 5.9 ms | 2.1 and 8.9; 4.7 ms | `-192011`, `-195019`, section 10 |
| Page moves between fixed frames (no move fence on the shared reservation) | in two minutes: 132 waits for a move, 221 Wine faults waiting for `virtual_mutex`, 140 slow submits, 435 waits for the reservation | 0; 3, then 2 in the run after; 4; 348, then 121 | traces of `-235539`, `-012813`, `-021016`, section 9 |
| A batch's pages in one copy | 1.4 pages a copy, 0.7 to 1.0 s of every 10 s waiting for a copy slot, place calls 25 to 37 ms | 25 pages a copy, no wait, 4.5 to 7.5 ms in 19 of 24 lines | `-132409`, section 9 |
| A copy on the card beside the page's own memory; a page the card writes stays in RAM once the CPU came back | longest touch wait 30.7 ms (mean of the lines); about 5,500 pages up whole in two minutes; 11 to 24 s moving | 3.4 to 14.0 ms; 64 to 98; 7.0 to 7.8 s | `-203523`, `-204700`, `-211919`, section 10 |
| A fault makes its page before it takes the guards' lock | all threads waited 3.3 ms a frame for the lock on the drive, 28 to 31 ms at the longest | 0.21 ms, none over 6.1 ms | `-172854`, `-173829`, section 14 |
| Staging blocks stay 120 s and are 16 MB | 13 stalls by a block's making on a traced drive; 15 makings of 1 ms and more | 3; none | traces of `-201026`, `-211406`, section 15 |
| A root view's stretch onward at 64 MB | copies taken away held the driver's lock 366 to 1,107 ms in 10 s; maps waited 332 to 547 ms | 16 to 66 ms; 66 to 288 ms | `-203925`, `-205207`, `-210227`, section 15 |
| The driver's index of shown ranges | 1.2 to 1.8 ms of the lock for a copy taken away | 0.9 to 1.2 ms (the frame did not move) | `-191915`, `-193128`, section 15 |
| The records' copy on the card | a title dispatch behind a waiting barrier 13.1 microseconds | 11.5 (0.85 ms of compute a frame) | `-161748`, `-164231`, section 9 |
| The clamp pass in one group | 5.4 microseconds a pass on the floor | 2.3; about 0.5 ms a frame [inference in the record] | section 8 |
| RADV's pipeline key pinned | a Mesa rebuild made all 99,323 pipelines again, about 10 minutes | 0 to make, 8 s | section 10 |
| One `ExecuteCommandLists` for a joined submission | not separated: the set it came in ran 38.2 and 33.3 ms at 9,000 draws in two runs of one code | 18 to 20 calls a frame with 22 to 52 joints | `-193034`, `-195036`, section 9 |

Built, measured and rightly taken out (each kept under `docs/tried/` or as a setting not to use):

| What | What its run showed | Where |
|---|---|---|
| A touched page watched before it moves down | 3,240 of the pages touched again within 2 s; 19.9 s moving where 19.3 | `-131010`; `watch-before-down.patch` |
| A texture's upload held back for its stream | 13 slots a frame, no figure of the frame moved | `-215841`; `stream-uploads.patch` |
| Title memory off the card for the textures (`VICTORY_TITLE_VRAM_MB=1536`) | 6 to 7 ms a frame more; the textures at their line again | `-221522` |
| The profile for a 20 GB card | 3.5 ms a frame more | `-145200` |
| The residency's thread at normal priority | no figure for it | `-191915`; `residency-normal-priority.patch` |
| A driver thread that writes ranges ahead | woken 16 to 71 times in 10 s, met the same wait | `-202114`; `radv-write-ahead-thread.patch` |
| The stretch onward at 16 MB | a tenth fewer `GEM_VA` calls, as many stalls, more flicker, sound cut | `-211406` |
| Pages shown only when asked for lately | a tenth fewer ranges on the drive, more flicker | `-212938`; `show-when-asked.patch` |
| Root views held to their kind and buffer | as many pages shown, 1 ms slower, more stutter | `-231102`; `root-view-extent.patch` |
| `RADV_LAZY_L2_WRITEBACK=2` | at most 0.75 ms a frame on the floor [inference in the record] | section 6 |
| Resolved records, state templates, a host compute queue (sized on the floor or by a count, not built) | 0.1 to 0.67 ms; a loss under 3.5 records a run; 13 turns a frame | section 10 |

### The earlier research, read again

- `docs/RESEARCH-VICTORY-PERF.md` and `docs/RESEARCH-UNIFIED-MEMORY-STACK.md` (2026-12-02) had the main thing
  right, and 15 more runs agree: the card is the limit of the mean, the memory layer costs hitches and not the
  mean, no single change gives a large gain.
- Right and built: a copy in RAM and a copy on the card (6.C of the memory report); it took the touch waits
  from 30.7 to 3.4 to 14.0 ms.
- Wrong: the first candidate of the first report, a texture cache on the card, would not have reached its
  target (the record checked it before building, section 10); and that title memory in RAM costs 0.7 to
  2.6 ms for all of it (pool 1 alone cost 6 to 7 ms).
- Sized and dropped since: resolved records, state templates, the compute queue, fewer full waits of our own
  (0.13 ms a frame).
- `docs/RESEARCH-SHOWN-AT-ONCE.md` (2026-12-03) led to the 64 MB stretch, which paid in the driver's lock, and
  to two changes that did not (16 MB, shown when asked).
- What none of the three had: the kernel's pool as the holder (found by the third trace); the frame line as
  one second in five; any figure per frame; the new shadow maps, bakes and first binds in long frames.
- `docs/CHANGES-FROM-UPSTREAM.md` is of 2026-12-02 and does not have the fourth round (the menu, HDR,
  `VICTORY_KEEP_HOST_BUFFERS`); the record's section 18 does.

## 9. Opportunities, ranked

Ranked by what they may give against what they cost and risk. "Basis" says where the gain's figure comes from.

| # | What | Source | Aims at | Expected gain; basis | Cost | Risk |
|---|---|---|---|---|---|---|
| 1 | Per-second figures and the overshoot count in `tools/analyze.py`; `VICTORY_PRESENT_TIMING=1` in measured runs; the longest frame of the second on the `stats: clock` line | new: this report | every later judgment | none by itself; it shows the 3 to 4 % of frames over 60 ms that no figure of the record sees; measured here | hours, a script; a few lines for the longest frame | none |
| 2 | Fewer draws by the switches in the tree (`VICTORY_LOD_SCALE`, `VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`, the shadow and distance switches, `VICTORY_PRESET`) | a setting; record section 12; issue 11 | the mean; room under the cap | 1.2 ms for each 1,000 draws; the record's slope, 15 runs here | none to build; one run a setting | pop-in, the user's eyes |
| 3 | The translator round: e5243e4 with f0fc990, da45c04, 8b4ec00, 47f5223, 36df108, ca165e7; with it the port of 34b9685 and e09d42e (records carry places and ranges) | issue 21, items 1 and 2 | the blinking glass; the record chain behind a wait | glass mended at its cause (upstream's account); 0.1 to 0.67 ms a frame, sized on the floor | a day; `shaders` and `warm` for everyone | a wrong texture if the port reads past the records' copy |
| 4 | Pages shown to the card: which root views keep the full stretch (issue 20, step 1, from a diagnostics listing) | issue 20 | flushes of 20 to 55 ms | up to the 45 to 50 pool stalls of a drive; traced | a session of the diagnostics build, then a design | the card reads zeros or stale bytes if the bound is wrong (seen at 16 MB) |
| 5 | The kernel's pool at 4 MiB (`amdgpu_ib_pool_init`, one constant) | kernel; record section 15 | the same stalls | the same; a pool four times as large holds a burst of 2,000 calls [inference] | a kernel build on an image-based system; no parameter exists | a private kernel to keep |
| 6 | One session with crashes and a zone marked: every present, `top -H`, the scope's memory files | new | physics lag, zone loads, issue 15 | decides items 7 to 10 | one session, no build | none |
| 7 | Check that thread priorities reach the kernel (`ulimit -He`, `ps -L`) and fix where the game is started | issue 15, draft 3 | late submissions when processors are short | unknown; read in Wine's source by the issue | minutes to check | none to check |
| 8 | Pools by cores, not logical processors | issue 15, draft 4 | lock waits, slow seconds | unknown; `list::thin` time doubles in heavy capped seconds, measured here | a day, one run | translating a tenth dearer |
| 9 | `power_dpm_force_performance_level=high`, set before the game | issue 16, item 2; a setting | the mean | 1 to 2 % [inference]; 3.2 % of samples under 2,000 MHz, measured here | a line with sudo, one run | a hang was suspected once when set mid-run |
| 10 | Only a bake's own sources before a bake: a2c8b12 with 83cfa8a, off by default | issue 21, item 3 | long frames at bakes | bakes are in 14.4 % of long frames and 0.9 % of the others in one run; measured coincidence | a pick, one run with the switch | a source baked as nothing, once a run |
| 11 | The rule that lets texture copies go (issue 2): first the count of copies made again (`VICTORY_TEXTURE_LEDGER=1`) | issue 2 | late textures and the drive's slow seconds | texture bytes at 15 MB a frame in 50 % of slow drive seconds against 27 %; measured here | one run to count, then a rule | textures refused for want of room |
| 12 | New shadow maps: time what a frame with one does (the per-frame line, the diagnostics timeline) before anything is built | new | long frames | in 31.5 % of long frames of one run; cause not known | reading and the session of item 6 | none yet |
| 13 | `VICTORY_DSTORAGE_LIBDEFLATE=1`; fewer DirectStorage workers | a dependency already in; a setting | zone loads | little on this route [inference]: 72 to 111 MiB/s decoded is under one worker's rate | one run each | none |
| 14 | `amdgpu.sched_hw_submission=4` | kernel parameter; record section 4 | the card's idle time | at most the 0.4 to 0.6 ms a frame the card stands idle; measured here | a boot parameter, one run | low |
| 15 | Issues 4, 5, 7, 8, 9 as they stand | the fork's issues | the drive's preparing, upload bytes, RAM | each bounded at about 1 ms or unknown | a count or a read each | low |
| 16 | CPU drafts that need no game: `rep movsb` skews, a wider `memcmp`, the processor recognised once | issue 15, drafts 1, 2, 6 | our own processor time | unknown until the timing tests | hours each, no session | low |
| 17 | Transparent huge pages `always` for the session | issue 15, draft 5; a setting | preparing and translating | unknown | two sysfs writes with sudo, one run | compaction stalls |
| 18 | Frame generation without the proxy, with the interface plane | a setting; record section 12 | shown frames | 58 shown a second where 29; measured | none | ghosting on fast objects (seen) |

### 1. Measure frames, not seconds

- Evidence: section 4. The frame line is one second in five; the record's "slowest window" is the slowest of
  24 samples; 146 frames over 60 ms in 130 s of the one per-frame log lie in seconds whose mean looks usual.
- What to do, in order: (a) `tools/analyze.py` takes the frame count of every second (M1) and prints the mean,
  the 95th and 99th second and the count of overshoots of 45, 60 and 80 ms; every run already in `local/run`
  can be read again so. (b) `VICTORY_PRESENT_TIMING=1` for measured runs, and the same script prints the
  frames' percentiles and the 1 % low; the switch is read in the present path (`host.rs:8771`), and lines
  with generation not armed are in `-155525`, but a run without frame generation has not been made with it
  [inference that it logs the same]. (c) Later, if the per-frame line costs frame time: the longest frame of
  the second on the `stats: clock` line.
- What one measurement settles it: the first run with the switch and `run.conf` as it is. It says whether the
  3 % over 60 ms of this report is right.
- Cost of the line itself is not known: 60 log lines a second.

### 2. Fewer draws by the switches already in the tree

- Mechanism: the frame is a row of pieces; fewer pieces, shorter row. The switches came with upstream's
  features (record, section 12; `README.md:421-422`), with presets (`potato` to `ultra`), and no run of this
  machine has any of them set.
- Evidence: 1.2 ms for 1,000 draws in the record's fits; 1.0 to 1.5 ms for 1,000 executions on the walks of
  the 15 runs (M5). Issue 11 (RX 7900 XTX, 5700X3D) ran 6,460 to 6,950 draws with `VICTORY_LOD_SCALE=0.35`
  and `0.5` and the rest where its baseline ran 7,170 to 8,530, on routes that differ; its gain cannot be
  split from two other switches it set.
- Expected: 1,500 draws less is about 1.8 ms: uncapped 31.5 fps where 30; under the cap half again as much
  room [inference from the slope; the switches' effect on draws here is not measured].
- First step: one capped run on a road with a zone change, with one preset or `VICTORY_LOD_SCALE=0.5
  VICTORY_SMALL_CULL=2.5`; compare the share of seconds under 28 fps (7.5 % now) and the `draws` figure.
- Risk: what is seen. Nothing else.

### 3. The translator round, with the records' places and ranges

- Issue 21 has both in full. e5243e4 gives every shader a new key; in the same pass the three translator
  commits left out before are free, and 34b9685 with e09d42e can be tried at the price of one more key only
  when their switches are set.
- Evidence for the second: the floor's `floor_records` rows (record, section 10): 0.18 microseconds a waiting
  dispatch with the skipped lines cached, 0.81 if both probes miss; 0.1 to 0.67 ms a frame. Upstream gives
  instruction counts only (scalar ALU 631 to 487 in a pixel program).
- A setting that tests the first without a round: `RADV_PERFTEST=pswave32` gives pixel programs waves of 32,
  the console's (`deps/mesa/src/amd/vulkan/radv_instance.c:130`, `radv_physical_device.c:2838-2849`). If the
  bands go with it, the diagnosis holds [inference: not tried; it changes compiled shaders, so the pipelines
  are made again under it].
- What settles it: one measured run beside `play-20261204-002052`, and the glass by eye.

### 4 and 5. The flushes that sleep in the kernel's pool

- Mechanism, read here in the kernel's source at v7.3 (the running kernel is a distribution's 7.3.5, whose own
  patches were not read): page table updates are jobs of at least 256 words, 1 KiB
  (`drivers/gpu/drm/amd/amdgpu/amdgpu_vm_sdma.c:28`, `:53`), taken from the delayed pool
  (`amdgpu_vm_sdma.c:46`), which is 1 MiB, a constant in the function (`amdgpu_ib.c:368-373`). A full pool
  waits for a job's fence (`drivers/gpu/drm/drm_suballoc.c:386`). The record counted 1.97 askings a `GEM_VA`
  call, so about 500 calls fill it; the trace found the waits from 300 calls a flush on, in 8 of 9 flushes of
  600 and more (section 15).
- No parameter changes the size, in v7.3 or in the kernel's main line of today (7.4-rc5, the same three
  constants). A newer kernel does not help.
- `amdgpu.vm_update_mode=3` exists and looks like the way round the pool: the processor then writes the page
  tables itself (`amdgpu_drv.c:459`, `amdgpu_vm.c:2622`). It is not: an unmapping is synced to every
  submission of the address space (`amdgpu_vm.c:1304-1308`), and the processor's path waits for that sync
  inside the call (`amdgpu_vm_cpu.c:57`) where the SDMA path only makes the job depend on it. Every unmap would
  wait for the card's work in flight [inference from the source: not tried].
- So two ways are left, as the record says: fewer calls (issue 20) or a larger pool (a kernel build).
- Issue 20's next step needs no design: which root views are in no title buffer or belong to a stage that
  follows addresses, from a frame listing of the diagnostics build on the drive.
- What would settle how much is there: the per-frame line and the trace in one session (section 10, the
  second). It says what share of the long frames are these flushes. If it is small, both items fall down the
  list.

### 6 to 8. The CPU side, and the session that decides it

- Evidence that processors are short at moments: under the cap, seconds under 28 fps have 86.6 ms of list
  translation a frame against 45.1 at 15 % more calls; on the uncapped drive 59.7 against 52.1 in the slow
  seconds (computed here). The record has no figure of the title's threads.
- Issue 15 has the reading: `SetThreadSelectedCpuSets` is empty in Wine, priorities reach the kernel only if
  the process may raise its own, and about 35 pooled threads of ours share 8 cores with the title's. The one
  call meant to keep threads on chosen cores (`cores.rs:209`) is that empty function, and no other call in
  `crates` sets an affinity.
- The session of item 6 costs nothing to prepare and answers which threads are at a full processor when the
  frame is late, at a crash and at a zone.
- After it, in order: priorities applied (draft 3), then pools by cores (draft 4) if the list threads or the
  title's are the ones.

### 9. The card's clocks held up

- Evidence: 106 of 3,362 samples in play under 2,000 MHz; the level is `auto`.
- The memory clock needs nothing: at its top level in every sample (issue 16 asked).
- What settles it: one run with the level set to `high` before the game, the samples' share under 2,000 MHz
  and the frame at 9,500 draws beside `-002052`.

### 10 to 12. What is in the long frames

- Bakes, new shadow maps and first binds are counted in one run's frames and in 15 runs' seconds (section 4).
  They are coincidences. A frame with a new shadow map may be long because the title draws more in it, which
  nothing of ours can take away.
- The bake switch is upstream's and off by default; with the per-frame line its run says at once whether
  frames with a bake get shorter.
- For the shadow maps nothing should be built before a frame with one has been timed inside: the diagnostics
  build's timeline (`crate::timeline`) has spans for it.
- Issue 2's first step is the count the issue asks for; its run also shows whether the drive's slow seconds
  go with copies made again.

### 13 to 18. Small or already bounded

- libdeflate: its author's figures are from a flight on another machine (24.8 ms where 28.1; record, section
  16). Here DirectStorage's decoded stream is 72 to 82 MiB/s over a run, 123 at the most in 5 s, against
  688 MB/s of one thread's inflate and 135 to 244 MB/s of BCPack (`README.md:395`, issue 15, draft 7): the
  workers are far from full on this route [inference: decoded bytes, not their compressed input, and bursts
  shorter than 5 s are not seen]. One run with the switch is free.
- `sched_hw_submission`: the record put its ceiling at 3.9 ms of idle card a frame (section 4); the idle
  time is 0.4 to 0.6 ms now.
- Other dependencies: the hot paths use zlib-rs, blake3, memchr, mimalloc, the standard library's locks, one
  `rep movsb` for every copy (`safecopy.rs:31`) and an SSE2 `memcmp` of our own. No log shows hashing,
  allocation or lock code as hot: the texture hash is 0.05 to 0.24 ms a frame (`texture_ms`). The two with
  a reason to look are issue 15's: the copy's weak case on Zen 4 and the compare's width. Both are timing
  tests, no session.
- Mesa: 26.3.1 is the pinned release; what a newer Mesa changes for this card was not read. The driver is
  built without LTO or a processor target; its work runs on threads that are not the limit, so nothing is
  expected from that [inference]. vkd3d-proton's own options were not read.

### Tempting, and the record or the source says no

- More room for textures by taking title memory off the card: +6 to 7 ms (`-221522`).
- All title memory in VRAM, or all in RAM; userptr; the kernel's own buffer moves; sparse binding (record,
  `docs/PLAN.md`, "Dropped").
- A lower render resolution for frame rate: about 3 ms from quality to performance.
- `nosam`: no faster without it beyond the noise, and more flicker with it (section 9 of the record).
- `RADV_LAZY_L2_WRITEBACK=2`, the 20 GB profile, the stretch under 64 MB, a thread that writes page tables
  ahead, the residency at normal priority, a newer kernel for the pool, `vm_update_mode=3`.
- AMD's proxy swap chain for frame generation: 10 ms a rendered frame (`-154918`).
- A second queue for the title's compute, state templates for mesh draws: both wait for the counts of issue 8.
- PCIe: nothing to gain; the link is at its full speed and 2 % used.

## 10. What cannot be answered, and the measurements that would

| Question | Why not from the data | Smallest measurement |
|---|---|---|
| The 1 % low of a normal run | no per-frame line in any run without frame generation | session 1 |
| What a given long frame holds | lines per second or per 5 s; the trace and the per-frame line never ran together | session 2 |
| Which thread is short of a processor, at a crash or anywhere | no per-thread processor time in any log | session 1 |
| What a physics event costs | no run with one marked | session 1 |
| Where a zone load's time goes | no mark, no DirectStorage line in play | session 1 |
| Whether the scope's memory limit is reached | never read | session 1 (two files) |
| What the LOD switches give here | never run on this machine | session 3 |
| The card's stall at barriers on this build | the register sample is of 2026-12-01 | `local/perf/gpu-status.py` beside any session |
| The title's own processor time, physics included | nothing counts it | `top -H` in session 1, by thread name |

Three sessions, none needs a change to the game:

1. **Frames and threads.** `./run.sh play VICTORY_PRESENT_TIMING=1`, `run.conf` as it is. Beside it, started by
   the agent: `tools/sample.sh`, `top -H -b -d 0.5 -p <pid>` into a file, `ps -L -o tid,ni,psr,comm` once, and
   the scope's `memory.events` and `memory.pressure` at the go mark and at the end. The user walks 60 s,
   drives 60 s, drives into a part of the map not seen in the session, and crashes three times, saying "now"
   each time. It gives the 1 % low, the lines in long frames, the threads at a full processor at each mark,
   whether priorities are applied, and whether memory is reclaimed.
2. **Frames and the kernel.** The same with `sudo ./local/perf/wine-trace.sh` before the game. It gives, for
   every frame over 60 ms, whether a flush slept in the pool, a buffer was made or the reservation was waited
   for. It sizes items 4 and 5.
3. **The draws.** One capped run with FSR performance and one LOD setting, on the road with the zone change
   of session 1. It gives the draws, the room and the seconds under 28 fps beside the 7.5 % of today.

What needs no session: item 1's script on the logs there are, issue 15's timing tests, `ulimit -He`.

## 11. Sources and how the figures were made

Methods (each over the log with colour codes stripped, from the go mark to the last `stats: frame` line with
over 1,000 draws and under 60 fps):

- M1, frame time per second: the time between two `stats: clock` lines, divided by the frames between them.
  The frame count is the whole number that makes the `stats: sender` values (`submissions`, `joined`,
  `presents`, `values`, each a count divided by frames and rounded to two places) whole; among the numbers
  that fit, the one nearest `idle_ms / (1 - busy_percent / 100)` when busy is 99 % or less and idle 0.3 ms or
  more, else nearest the relay line's waited plus landing plus 0.45 ms. Checked on every fifth second against
  that second's `frame_ms`: over the 15 runs 353 of 368 equal within 0.02 ms, 14 more within 0.1 ms, one is
  0.9 ms off.
- M2, the frame line is a second: read in `crates/victory-gpu/src/host.rs:7794-7870`, `:7911`, `:8106-8120`.
- M3, walk and drive: the first and the second half of the seconds between the go mark and the end.
- M4, at 9,000 executions: a second's frame time less 1.2 ms for each 1,000 `indirect executions per frame`
  over 9,000 (draws come only with the frame line; executions are about 4 % fewer than draws).
- M5, slow seconds: a line of frame time against executions fitted for each run and half (three rounds,
  leaving out seconds over 3 ms above it); slow is 4 ms and more above. A flag is taken from the same second's
  lines (`the guards' lock per frame` for page making, the mapping call, `Um::state` and the lock; event lines
  by their time), from the next `picked_textures` and frame lines within 5 s, or the next driver line within
  10 s.
- M6, overshoot: the time between two `stats: clock` lines less one second. The expected count for a set of
  frame lengths L is the sum of (L - x) over frames longer than x, divided by 1,018 ms.
- M7, frames of `play-20261203-155525`: the times of consecutive `present timing` lines with `kind="real"`,
  from 14:57:26 to the last frame line of play.
- M8, traffic: the difference of the counters "MiB read and MiB written through pool windows" (`lazy pages:`),
  "MiB streamed from VRAM" (`unified memory:`), "pages moved up" (`page residency:`) between the go mark and
  the end, divided by the seconds; `texture_mb` and `copy_mb` times `fps` of each frame line.
- M9, capped runs: every second with over 3,000 executions; no go mark but for `-153456`.

Runs used: the 15 runs; the capped `play-20261202-224823`, `-225140`, `-230806`, `play-20261203-001609`,
`-002553`, `-003609`, `-153456`, `-215039`, `-221431`; `play-20261202-225819` and `-223930` (performance
against quality); `play-20261203-155525` (every present); `play-20261203-211406` with
`local/perf/wine-trace-20261203-201408.log`; `local/perf/samples-*.csv` of each;
`local/perf/gpu-status-20261201-022210.txt`. The other figures are the record's, by the run and section
named beside them.

Read: `AGENTS.md`; `docs/ARCHITECTURE-PERF.md` (sections 1 to 9 nearly whole; of 10 to 18 every run's part
and what each section ends on, not every "Built" paragraph); `docs/PLAN.md`;
`.claude/session-summary.md`; `.claude/memory/corrections.tsv`; `docs/RESEARCH-VICTORY-PERF.md`,
`docs/RESEARCH-UNIFIED-MEMORY-STACK.md`, `docs/RESEARCH-SHOWN-AT-ONCE.md` (their headings, summaries and
open questions; not every section); `docs/tried/` by name; `run.sh`, `run.conf`, `setup.sh`, `build.sh`,
`Cargo.toml`, `README.md` (the settings rows); `crates/victory-gpu/src/host.rs` (the lines' makers),
`host/awake.rs`, `resource.rs:1670-1716`, `framegen.rs:1580-1592`; `tools/analyze.py`, `tools/sample.sh`.

Issues of the fork (Tim-van-Oudheusden/VIctory-xmem-RDNA3), fetched with their comments on 2026-12-04: 10,
11, 12, 15, 16, 17 and 21 read whole or nearly; 2, 4, 5, 7, 8, 9, 13 and 20 by their summaries, their
figures and their comments; the closed 3, 6, 14 and 18 by their closing comments and the record's sections
on them; issue 1 by its title only. Upstream: `git log origin/main`, at 1152b9c, the commit the fourth round
ended at; nothing newer is in the local copy, and it was not fetched.

Kernel source, torvalds/linux at tag v7.3 unless said:
[`amdgpu_ib.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_ib.c) (368-373),
[`amdgpu_vm_sdma.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_vm_sdma.c)
(28, 46, 53),
[`amdgpu_vm.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_vm.c)
(1304-1308, 2622),
[`amdgpu_vm_cpu.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_vm_cpu.c)
(57),
[`amdgpu_drv.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/amd/amdgpu/amdgpu_drv.c)
(178, 459, 488),
[`drm_suballoc.c`](https://github.com/torvalds/linux/blob/v7.3/drivers/gpu/drm/drm_suballoc.c) (386); the
main line (7.4-rc5 on 2026-12-04) for the pool's sizes, `amdgpu_ib.c:336-339`. Other first-party pages:
[PCI-SIG's PCIe 4.0 questions](https://pcisig.com/faq?field_category_value%5B%5D=pci_express_4.0),
[the kernel's cgroup v2 guide](https://docs.kernel.org/admin-guide/cgroup-v2.html). Mesa: `deps/mesa` at
26.3.1, `src/amd/vulkan/radv_instance.c:127-141`, `radv_physical_device.c:2838-2849`.

Not read or not determined: what a newer Mesa or vkd3d-proton changes; the patches of the running
distribution kernel; AMD's own documentation on FSR and on the 7800X3D (nothing in this report rests on
them); the diagnostics-only lines of older logs; `docs/DESIGN-*.md` beyond what the record says of them.
