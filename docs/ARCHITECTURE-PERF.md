# What is left for frame rate, and what each option would take

Status: final, 2026-12-01, branch `perf`. Written at the end of the measurement session recorded in `docs/PERF-PLAN.md` (steps 1 to 16), then revised after six reviews of the draft (issue 1 of the fork). The merged findings, three independent verdicts on each and the tally are in `docs/reviews/issue-1/`; a finding was worked in when at least two of three verdicts found it true. When it was written nothing in it was built. Built since, the same day: the instrument of section 5 step 2, option A's counters, option G's count and switch, and the floor test with option B's variants; section 8 lists them, and section 6 has the floor's numbers. Where a statement is an inference and not a measurement, it says so.

The documents this record names as `PERF-PLAN.md`, `RESEARCH-*.md` and `docs/reviews/issue-1/` are no longer in the tree: what they found is worked in here or was dropped. Their last state is in the history, `git show 71955de:docs/<name>`.

## Goals (the user's, 2026-12-01 evening)

The core goals, in this order of attention and all three at once:

1. Stable fps: frame times close together, run after run.
2. More fps: the mean frame shorter.
3. Less hitching: no long frames and no windows where the card waits for work.

How the work goes from here:
- Only frames and what makes them are looked at: frame times, their spread, hitches, and what the CPU and the card do around them.
- No A/B runs with switches. A change is built completely and on by default, checked offline, and then shown in one run of the route.
- Visual faults, the texture flicker of the set's runs among them (section 9), are left for later. The diagnostics built so far are enough to single them out then.

## 1. Where we are

The target: a steady 30 fps in the busy area, a frame of 33.3 ms at 9,000 to 10,000 draws. Normal play is capped at 30 (`run.conf`), and builds of this port are compared at a stable 30 fps on the Series X profile with frame generation off (buildwatch.online). Normal play on this machine (RX 7900 XT, FSR quality at 1440p, ray tracing off, 7,500 to 10,000 draws a frame) is about 27 fps: 35 to 40 ms a frame, and 41 to 43 ms in the worst tenth of frames (steps 2 and 6). So the mean needs 2 to 7 ms a frame and the worst frames 8 to 10.

What the card's time goes to, from the stamped diagnostics run of step 11 (every dispatch timed and one in 32 draws; 9,400 draws a frame; 18 fps, because the stamps add waits):

| Work in one frame | Count | Time when run alone | Each |
|---|---|---|---|
| Title compute dispatches | 2,860 | 18.9 ms | 6.6 microseconds |
| Title mesh draws | 8,150 | 15.4 ms | 1.9 microseconds |
| Title ordinary draws | 1,350 | 3.9 ms | 2.9 microseconds |
| FSR | 1 | 1.25 ms | |

- The sum of these times is about 38 ms, and a normal frame at the same draw count is about 37 ms. That fits a card that runs these roughly 12,000 pieces one after another, and does not prove it: the two numbers are from different runs, and every time in the table was taken with a wait behind it (section 6).
- What shows it directly is step 12, sampled in normal play. The card's command processor is held at a barrier's drain in a third of all samples (35.6 %, about 11 ms of a 32 ms frame), and at an end-of-pipe event in another 12 %. A shader stage is busy in 80 % of samples. Board power is 57 %. So something runs almost all the time, little of the card at once, and for a third of the frame nothing new may start.
- Render resolution barely changes the frame rate. Draws per frame do: about 31 to 37 fps at 5,000 draws, about 25 at 9,000.

Tried, one run each, and not shown to gain. The rows are not equally firm:

| Idea | Step | What the run showed | How firm |
|---|---|---|---|
| Where title memory lives (page moves, a VRAM copy of the descriptor records) | 2, 6 | fps higher by 2 to 7 % in each of the four draw bands compared, 0.7 to 2.6 ms a frame, which one run cannot tell from noise | Bounded, not ruled out. Not run: the committed heaps (step 9), and the driver's own buffers, which `nosam` keeps in system memory (section 6). Decided by option B's memory variants, not by more game runs |
| Waiting only for stages that wrote something | 13 | The case it was built for happens 1.5 times a frame; the share of time held at a drain did not move | Firm for tracking by stage. Tracking by resource has not been tried |
| The barrier's own cache flush | 11 | 0.76 ms a frame for all barriers | Measured |
| The cold cache a barrier leaves | 14 | The L2 stayed warm across 95 % of the barriers; frame 35.4 ms at 8,000 draws against 33.8 before, and 35.1 ms at 7,500 to 8,500 draws in the control run on the same driver (section 9) | Settled, no gain in play. The floor under the mode (section 6, "The floor with `RADV_LAZY_L2_WRITEBACK=2`") shows which loads a barrier makes dearer by the refill and which not, and bounds the refill at about 0.75 ms a frame [inference]. The mode stays off |
| Fewer clamp passes (116 instead of 174) | 15 | Share of time held at a drain unchanged; frame 36.6 ms at 8,000 draws | Open until the control run, for the same reason; three switches were on in that one run |
| Joining consecutive indirect draws | 15 | 0 of 7,516 can join | Settled: a count, not a frame time |

What the compute time is made of, from the step 11 log: no single pipeline matters. The largest one takes 0.86 ms of the 18.8. The six to eight that the log names per report add up to about 4 ms. The rest, about 2,300 dispatches and 15 ms, sits in pipelines that each take less than the twelfth entry of the list, about 0.45 ms. That means at least 30 more pipelines, none above 2.5 % of the compute time [inference from the list's cut-off]. A dispatch costs between 2 and 40 microseconds depending on the pipeline. The cheapest frequent one costs 2.0 microseconds, 424 times a frame.

The diagnostics run of step 16 (a later run than the table above) lists every pipeline with its count, its time, its shortest single dispatch and, where the title gives them directly, its thread groups. Section 6 has those numbers.

## 2. What an option has to change

The frame is a sum of small pieces in a row. Three things can make that sum smaller:

1. Fewer pieces in the row: run some of them beside the others.
2. Cheaper pieces: less time for each dispatch or draw.
3. Fewer pieces at all: ask the title for less.

Everything tried so far worked on what lies between the pieces (waits, flushes, clamps, caches). What was measured there gave nothing. It is not used up: the plan and the deep dive still list items there that are not built or not measured, and section 4 names them. Each is estimated at 2 ms or less. That was little against a search for 10 ms and is not little against a target of 2 to 7 [inference].

## 3. Options

### A. Run the title's compute beside its drawing (a second queue)

What the title does itself: it creates a compute queue of its own (`{COMPUTE, pipe 1}`, `crates/victory-gpu/src/queue.rs`) and orders it against its graphics queue with fence waits (its compute queue waits for the depth the graphics queue draws). The host has one direct queue and puts the lists of every title queue on it in one line (`host.rs`, `queue/behind.rs`). So compute that the title meant to run beside its drawing runs in the row here. How much of the 2,650 dispatches a frame arrives on that queue has not been counted.

What, in two forms:

1. Give the title's own compute queue a host compute queue, with the title's fence waits as the hand-overs. What may run beside what is then the title's own decision.
2. Send stretches of the graphics queue's compute dispatches to a second queue, so the card works on them while the graphics queue draws.

What we know: nearly every title barrier follows a dispatch (step 13), so the compute steps depend on each other in chains. What we do not know is how the chains and the draws interleave: whether compute comes in a few long stretches that later draws depend on only at their end, or in thousands of short ones between draws.

Gain: at most the overlap of 19 ms of compute with 19 ms of drawing, so a frame of about 20 ms in the ideal case. The real figure depends on the dependencies and could be near zero.

Hard parts:
- A hand-over between queues costs a kernel round trip (tens to hundreds of microseconds), so it only pays for long stretches.
- Every resource a stretch touches must be safe to use from two queues at once. Title memory read in place and the clamp's scratch buffers are in that set.
- An order mistake means a draw reads arguments before they are written. The clamp bounds the values, but the clamp pass itself has to be ordered too. This is the kind of mistake that hung the card before, so it needs a verify mode from the first day.

Effort: weeks. Risk: high.

First step, no risk: counters in the diagnostics build, read in one run.

- Lists and dispatches per title queue: how much work is on the title's own compute queue. This decides form 1.
- Compute-only stretches per list, weighted by their time and not by their count: the share of the compute time that sits in stretches of N dispatches or more.
- How each stretch ends: at a barrier that names indirect arguments final (`Asked::finals` in `waits.rs`), at another waiting barrier, or at none.
- Dependence, by a stated proxy. The host reads only the scope of a title barrier and no resource (`Asked::of` in `waits.rs`), so it cannot tell which draw reads what a dispatch wrote. The proxy: a draw depends on the stretch before it when a waiting barrier that names compute lies between them. That counts too much dependence, so it shows less room for overlap than there is. Reading the resources out of the title's barriers is the exact form, for barriers that name one, and is the next step if the proxy leaves the question open.

What the counters decide. If little of the compute time sits in long stretches, form 2 is dead. A median of stretch lengths does not show that: a thousand stretches of one dispatch and five of three hundred have a median of one and most of the work in the long ones. Long stretches are needed and do not decide it either: a long stretch whose result the very next draw reads gives no overlap.

### B. Make every piece cheaper

Because no pipeline stands out, a fix has to be something every translated dispatch or draw has in common:

- What the translator adds to each shader: the indirection through descriptor records, bounds checks, the way title memory is addressed.
- What each dispatch and draw sets before it runs: a block of root constants per stage on every draw, not compared with the last values; root views set again on every draw; and in the driver a copy of the push data into an upload buffer whose address the shader then has to load.
- The floor of the stack itself: what a trivial dispatch followed by a barrier costs through vkd3d-proton and RADV on this card.

Gain: section 6 has the numbers. The title's small dispatches cost far more than a trivial dispatch on this stack: about 12 ms of the 18 ms of compute a frame lies above the floor timed on the card [inference; not calibrated, section 6 names what it rests on]. Whatever the gap turns out to be, it is a ceiling on what this option can gain and not the gain: part of what lies above the floor is the title's own work, which no fix here removes. The stand-ins of step 3, stacked on every waiting dispatch, come to about 2 ms of it (section 6) [inference, a rough estimate and not a bound].

First steps, none needs the game:
1. Done: the floor on the card (section 6).
2. Done: the two sides made comparable. `rtstamps` resolves once per list at close (section 8), and the floor test is stamped both ways (section 6): a resolve after every dispatch, as the game was stamped, adds 0.83 microseconds to each.
3. Done for stand-ins (section 6): what lifts a dispatch from the floor, with variants of the same test, one change at a time. Every variant ran with the card's clocks held up and the clock recorded. The variants:
   - a direct `Dispatch(1, 1, 1)` in place of the indirect one: the floor is all indirect, and most of the title's small dispatches are direct (134 of the 976 listed ones a frame take their size from a record);
   - a barrier alone between two dispatches, with no clamp dispatch, in the kinds the title sends and on a list with precise barriers as in the game. No row of the floor test has this: its barriers are legacy ones and come with a clamp;
   - another pipeline for every dispatch;
   - root constants and tables set before every dispatch as `State::bind` does, in front of a shader that reads them. RADV passes the constants a shader reads to it in registers, as many as it has free and 32 at most, and uploads the block only for a shader that reads more than that or reads at a computed place (`radv_shader_info.c`, `radv_shader_args.c`). A shader that ignores its constants, or reads a few, uploads nothing and loads nothing, and the variant would clear a cost it never met. So the shader reads all it is given, at the sizes translated pipelines really get, with one case past the register limit, and the variant runs with `nosam` too, which puts that upload in system memory as in the game;
   - a shader that loads from memory the CPU shares, against card memory;
   - loads that depend on each other, built like the translator's own chain: the record, then a row of the records' table (`record_range` in `crates/victory-shader/src/emit/lower.rs`) or two probes of the places table (`record_slot`), then the data;
   - last, all of them together in the title's mix. If the single costs do not add up to the combined one, or the combined one not to the title's, something is still missing. They do not: section 6.
4. Done: the same test for small indirect mesh draws (section 6).
5. Next. From the run's list, read three pipelines of the small frequent kind in translated form next to the title's original: loads from memory per thread and what depends on what. Then run two or three of them as translated in the harness, with made-up records. That times the real shader alone and not a stand-in. Section 6 says where to pick them: most of the gap is in about 120 listed small pipelines.
6. Then fix what the variants point at: skip state that did not change, or change how translated shaders reach their data. The floor's first pointer is `nosam` with push data past the register step (section 6).

Effort: days per finding. Risk: low to medium, and of the visual kind.

### C. A native Vulkan backend

VKtory does this. It owns barriers, render passes and indirect draws directly. But its own capture of this title on an RDNA4 card shows the same picture as ours: long chains of small mesh draws running one at a time with almost no waves in flight. So a different backend alone does not remove the row of pieces. It is a different project, measured in months. Not proposed. Worth watching.

### D. Ask the title for less

Frame rate follows draws per frame. A setting that lowers how much the title draws or computes is the cheapest gain there is.

One such setting exists outside the title's menu: the console profile. `run.sh` starts the title as Series X; `CONSOLE=series-s` starts it as Series S (README). In this build it cannot be measured (section 9): with FSR on the loader refuses it (`FSR requires Series X mode`); with `VICTORY_FSR=0` the title stops at an assert of its own right after the device is made; with `VICTORY_OUTPUT=native` as well it shows the loading screen and then a black picture in play.

Still to check: whether the title's own menu has a setting of this kind (a performance mode, a detail distance).

### E. Frame generation

`run.sh` turns the frame generation layer off (`DISABLE_LSFGVK=1`) and clears the FSR frame generation variables. Shown frames could double at the cost of latency and artifacts, with no change to how the title's frame is made. Why it is off is not recorded: the lines came with upstream commit `2773fdf` (2026-11-29, "some offline mining"), together with `nosam`, with no comment beside them and no word about them in the commit message, and nothing else in the repository or in upstream's issues mentions them. Only that commit's author can say why. To check here: whether the layer works with this presentation path. One test run.

### F. Stop here for frame rate, fix what is seen

Every run tonight showed late textures, flicker and odd shadows, all older than this session.

One lead from the logs is the frame line's `dropped` figure, 145 to 215 draws a frame. It counts what the host does not record at all, on the CPU: a draw or dispatch whose pipeline is skipped or has no host form, a stage of the ray-tracing builder while that is off (as in every test run here), or one that could not be bound (`draw.rs`). Which of these make up the figure has not been split. It does not count what option G is about: the deep dive (section 1.3) linked the two, and that link is wrong.

### G. The clamp's rule for mesh records

The batch clamp sets y and z of a mesh record to `min(v, 1)` (`crates/victory-gpu/src/indirect/batch.rs`). A record of the form `[x, 0, 0]` then runs no thread group and draws nothing. The console's mesh dispatch is one-dimensional and the title leaves y and z at 0: VKtory's clamp shader documents `[1593, 0, 0]` as a filled record, and that the mangrove bank, the sea of the boat intro and their shadows were never drawn until it ran such records as (x, 1, 1) (its port of a VIctory-NVIDIA change). This tree still has the old rule.

Such a record is not in any counter. It is bound, clamped and executed, and draws nothing.

This is correctness, but it is here and not under F for two reasons. It is hours of work, not days: a count of the mesh records the clamp zeroes, then the changed rule behind a switch. And it changes the frame that every other option is measured on: with the missing geometry drawn the frame has more to do and will be longer, not shorter. So it should be in before the mesh draws are measured in the game, and frame times before and after it are not comparable.

## 4. How the options compare

| Option | Possible gain | Effort | Risk | Decided by |
|---|---|---|---|---|
| A. Second queue | 0 to 17 ms a frame | Weeks | High, hangs | Form 1: how much work the title's own compute queue carries. Form 2: the share of compute time in long stretches and what reads their results. Stretch length alone does not decide |
| B. Cheaper pieces | A ceiling of about 12 ms a frame in compute [inference, not calibrated]; the gain is some part of it. The floor's stand-ins come to about 2 ms of it by a rough estimate; small indirect mesh draws cost twice as much with `nosam` (section 6) | Days per finding | Low to medium | The title's own shaders in the harness (first step 5); the run without `nosam` |
| C. Native backend | Unknown, not the row itself | Months | High | Not proposed |
| D. Title settings | Whatever fewer draws give | One run for the console profile; an hour for the menu | None | The `draws` figure with `CONSOLE=series-s`; looking in the menu |
| E. Frame generation | Shown frames, not real ones | One run to try | Low | One test run. Why it is off is not recorded |
| F. Correctness | No frame rate | Days | Low | Your priority |
| G. Clamp rule for mesh records | None: a fuller frame costs more | Hours | Low | The count of such records on the frame line, then `VICTORY_MESH_ONE_DIMENSIONAL=1` (section 8) |

Open between the pieces. None of these is built or measured here; the estimates are the plan's and the deep dive's own:

| Item | Where it is described | Estimate | State |
|---|---|---|---|
| Lighter barriers around our own placed and alias copies | `PERF-PLAN.md` step 8 and step 15; deep dive fix 6 | Unknown. 25 to 32 placed copies a frame, each between two or three of the heaviest barriers; about 84 copies with the alias copies | Not built. The barrier after a copy needs a Mesa change |
| One submission per flight (about 55 kernel jobs a frame become about 17) | Step 8; deep dive fix 7 | 0.3 to 1.5 ms a frame | Not built. A wrong order at a cut can hang the card |
| Page-table edits once per frame | Step 7 as the deep dive corrected it; fix 8 | 0.3 to 2 ms a frame | Not built |
| The committed GPU heaps (2.3 GB) movable | Step 9 | Unknown | Not built |
| A higher limit of lists in flight (`VICTORY_LATE_MOST`) | Step 15 | Unknown; it lets the sender run ahead and gives the card no more to do | The switch exists; no A/B yet |
| Skip root constants and views that did not change | Deep dive section 5, solution 6 | On the card unknown and expected small; on the CPU a few ms a frame [inference there]. Another fork ships such a filter (`VICTORY_BIND_FILTER`, PedroRBC/RDNA2-proton-cherrypick) | Not built. Also option B's step 6 |
| Merge barrier calls with nothing between them | Deep dive section 5, solution 7 | Unknown until counted. ReVIctory measured 0.85 to 1.34 ms in a replayed frame on an RX 9070 XT | Not built. First a counter |
| More jobs in the graphics ring (`amdgpu.sched_hw_submission=4`) | Deep dive section 5, solution 8 | At most the 3.9 ms a frame the host sees with nothing queued | A boot parameter, not tried |
| Context rolls | Step 12 | The engine is held by one in 7.5 % of samples | No option targets them. They come from pipeline changes and render pass restarts, not from root constants and views (deep dive, section 5), so they belong with the draws. First count them for one frame with `MESA_VK_TRACE=ctxroll` |

## 5. Proposed order

1. Done: the diagnostics run of step 16 and the floor test are in section 6.
2. Done (section 8): the instrument (`rtstamps` resolves once per list, counts empty dispatches and keeps a small histogram per pipeline) and the floor test stamped both ways; then option B's variants (first steps 3 and 4), with the card's clocks held up, and with and without `nosam`. Results in section 6. The lead held: the title's small dispatches cost far more than any stand-in, and the next step of B is the title's own shaders (first step 5).
3. Done (section 9): the control run, the first on GE-Proton 11-16.
4. Done (section 9): without `nosam`, and with `VICTORY_MESH_ONE_DIMENSIONAL=1`. Series S could not run.
5. Done (section 9): the diagnostics run with the new instrument.
6. Then choose. B as far as the variants carry. A in its first form if the title's own compute queue carries real work, in its second if compute time sits in long stretches whose results are not read at once. The open items of section 4, which now count against a target of a few ms. Otherwise F. E can be tried at any point; it costs one run. Section 9 ends with what the runs say about this choice.

## 6. Numbers from the diagnostics run of 2026-12-01

Run `local/run/play-20261201-023547.log`, 125 reports of 5 s in play, with `VICTORY_RT_STAMPS=1` and `VICTORY_PASS_SAMPLE=1`. It ran at about 19 fps (53 ms a frame at the median). The sampled totals a frame: compute 18.4 ms in 2,650 dispatches, mesh draws 13.2 ms in 6,377, ordinary draws 3.8 ms in 1,256.

### How the stamps were taken, and what an interval is

- For every title dispatch the list holds: a stamp, the dispatch, a stamp, and at once a resolve of the pair (`rtstamps::after_weighted`). vkd3d-proton turns the resolve into a copy of the query results with the wait bit. RADV then waits for the end of the pipe, invalidates the shaders' vector caches, and does the copy as a small compute dispatch of its own (`radv_query.c`).
- So in this run no title dispatch ran beside the title dispatch before it. Each was held until the one before was done.
- What a dispatch can run beside is the copy dispatch of the resolve ahead of it. Nothing waits for that copy, and the next start stamp is written when the copy is done.
- An interval is therefore counted from the end of that copy, or of a barrier's wait if one is in front, to the end of the dispatch.
- The sums were taken under a wait per dispatch that a normal frame does not have. Which way that errs is not known: no overlap between title dispatches and cold vector caches make a dispatch look dearer, overlap with the copy makes it look cheaper. The deep dive takes the sums as upper bounds.

How to read a pipeline's shortest dispatch and its mean:

- A shortest near zero is a dispatch that was done no later than the copy ahead of it, or one that had nothing to do. A direct dispatch with a zero in its sizes, or one whose record holds zero groups, is stamped like any other: the shortest takes it, and the thread groups column does not count it. How many dispatches are empty is not known. A shortest near zero does not say the dispatch ran beside the title's dispatch before it.
- A long interval is a dispatch that outlasted the copy ahead of it. It holds the dispatch's own latency, what vkd3d-proton writes to the card at the dispatch (push data, descriptor state: that comes after the start stamp), and a start on vector caches the resolve had just invalidated. Behind a title barrier the wait is over before the start stamp, so the interval is the whole latency, on those cold caches.
- So the swing between shortest and mean does not tell "overlapped" from "alone behind a barrier" in the title's own stream, and no cost of a barrier's latency can be read from it.

What checks this: the resolve once per list; and the frame timeline of `VICTORY_CARD_TILES`, which stamps every draw and dispatch without a wait behind each and resolves once per list. Its stamps are end-of-pipe times too, so overlap is still read by comparison, and it has no analysis script yet. The only direct view of overlap is a capture of the card's wave activity, which took the machine down in step 10.

What the next diagnostics build should print, with the resolve once per list: a small histogram per pipeline in place of a shortest and a mean; the count of dispatches with zero groups; for each dispatch whether a waiting barrier came before it; and session totals with no cut and without the host's own scopes.

### The pipelines

The new line lists 96 entries per report: about 91 title pipelines and the host's own `port:` scopes in the other places. Over the run that is 179 different pipelines. The title's pipelines in the list add up to 13.1 ms in 1,016 dispatches a frame. The other 5.4 ms and 1,630 dispatches are in pipelines below the cut, each under about 0.05 ms a frame (the smallest listed one), so there are at least a hundred of those [inference; the cut was mine]. They cost 3.3 microseconds a dispatch on average. Half of the compute time takes 39 pipelines.

Two kinds stand apart among the listed ones:

| Kind | Pipelines | Dispatches a frame | Time a frame | Each |
|---|---|---|---|---|
| Large, about once a frame (thousands to 51,360 thread groups) | 61 | 44 | 5.6 ms | 126 microseconds |
| Small and frequent | 118 | 976 | 7.7 ms | 7.9 microseconds |

- The large ones are steady: for the 27 with a fixed size the mean is 1.18 times the shortest. Against work of this size what the stamps add is small [inference], so this is read as the shader's own work, on a full card. Nothing to gain there short of changing the shaders.
- The small ones are not. Of the dispatches whose size the title gives directly, 59 % ask for one thread group and 83 % for 64 or fewer. Among the 14 pipelines with a steady size (609 dispatches a frame) the median mean is 6.2 microseconds and the median shortest 1.9; in 10 of the 14 the shortest is under a third of the mean. The most frequent pipeline of all (`e30970f1727063fd`, 424 times a frame, one group) has a mean of 2.0 microseconds and a shortest near zero. That the same work at the same size takes such different times is measured; why, the intervals do not say (above).
- `512416d975ace48b` is a case with no short ones: 6 groups, never under 9.6 microseconds, 31.7 on average.
- 26 small pipelines (134 dispatches a frame) take their size from a record; for those the spread decides nothing.
- Everything that is not one of the 44 large dispatches is taken as small below: 12.8 ms in about 2,600 dispatches. For the 1,630 below the cut that is an assumption. A pipeline that runs a middling dispatch once in several frames can sit there; the average of 3.3 microseconds bounds how much of that there can be.
- Where the cost is: the 976 listed small dispatches cost 7.9 microseconds each, the 1,630 below the cut 3.3. So most of what lies above the floor is in about 120 listed pipelines.

### The floor of the stack

`indirect::tests::batch_costs` on the card: 2,355 indirect dispatches of one thread group, all of one pipeline whose single thread adds one to a shared word (`InterlockedAdd`). Through a plain D3D12 list with legacy barriers, vkd3d-proton and RADV. Wall time of the whole submission on the CPU, best of six. The test was started through `build.sh`, not `run.sh`, on a card with nothing else to do: each timed burst of 0.5 to 28 ms follows a pause in which the CPU records the next one, there is no warm-up, and nothing holds the clocks up. The clock was not recorded.

| Row | What is recorded for one dispatch | Whole | Each |
|---|---|---|---|
| 1 | The dispatch. Once per 48 of them: a batch clamp pass (a barrier and a transition, its bindings, 4 thread groups, a transition), then the worker's root signature, pipeline and view again | 0.48 ms | 0.2 microseconds |
| 2 | A barrier and a transition; the single clamp's root signature, pipeline, 6 constants and 4 views; its dispatch; a barrier and a transition; the worker's root signature, pipeline and view; the dispatch | 6.77 ms | 2.9 microseconds |
| 3 | Row 1's batch clamp pass before every dispatch: a barrier and a transition, 7 root views (the job table in memory shared with the CPU), 4 thread groups of 64 threads, a transition; then the worker's root signature, pipeline, view and the dispatch | 28.2 ms | 12 microseconds |

Reading:

- Row 1 is the rate of a stream of equal dispatches with state set once per 48, not the latency of one dispatch.
- Row 2 is two dispatches, two changes of pipeline and root signature and two barrier calls. Half of it, about 1.45 microseconds, is a rough figure for one dispatch that waits, bindings included [inference: it takes the two halves as equal].
- The title's small dispatches cost 5 to 8 microseconds each on average. The mix used so far: about one waiting barrier per three dispatches (about 830 waits for about 2,600 small dispatches), so at the floor about 830 times 2.9 plus 1,800 times 0.2 microseconds, 3 ms a frame, against 12.8 ms (18.4 less the 5.6 of the large ones). That puts about 10 ms of compute a frame above the floor [inference].
- What that figure rests on:
  - The 830 are the waits of step 13 over the whole frame: about 660 behind compute and 169 behind draws. That they stand one in front of every third small dispatch is an assumption; nothing counts waits by what follows them.
  - Row 2 is charged for each wait, but a title wait is one barrier and the title's dispatch, with no clamp dispatch and no second barrier call. That makes the floor too high and the gap too small.
  - The title's side was stamped with a wait after every dispatch, the floor's was not (above).
  - The two sides ran with different driver settings (`nosam`, below).
  - The floor's clocks were not controlled. This card idles at a shader clock of 10 to 42 MHz against 2,735 in play (`local/perf`), and the driver lowers the clocks over pauses of a millisecond or two: a captured frame whose lists take 30 ms sent in one go takes 38 to 40 ms with such pauses between its submissions (`host/awake.rs`). So the floor figures are likely too high, by an amount nobody measured, and bursts of different length did not run at the same clock, which matters most when variants are compared with each other.
  - Row 1's 0.2 microseconds holds when nothing is set between dispatches. The title changes pipeline and bindings before nearly every dispatch (step 15: 4,458 of 7,516 indirect executions follow a binding change, 1,710 a pipeline change), and its shaders load from memory. Which of these makes up the gap is what the variants in option B measure.
- So the figure is not calibrated, and its errors point both ways. Whatever it is, it is a ceiling for option B: what lies above the floor includes the title's own work.
- Where it can sit: in what a small step of the title does and the test's trivial one does not. That is what its shader loads and through how many steps (the chain through the descriptor records), and what is set before it. Where the title's memory lives is a small candidate at most: the game was run twice with it changed (steps 2 and 6, 2 to 7 % that one run cannot tell from noise), and reads of title memory by address cost 0.3 ms a frame (step 11). Not tried is where the driver's own buffers live.
- The floor figures are timed on the CPU over the whole submission, with its sending and the wait for it, so they are upper bounds.
- Row 3 is a lead and no more. Against row 2 it changes the clamp's shader, its bindings, the group count, the barriers and the table's memory at once. And its pass is heavier than the same pass in the game, which runs about 1.4 thread groups a pass on a list with precise barriers and no wait in front (this run: about 160 passes and 220 groups a frame).

The driver setting. `run.sh` adds `nosam` to `RADV_PERFTEST` for every game run (it came with upstream commit `2773fdf`, with no reason given). With it RADV puts its command buffers, and the upload buffer that holds push data, in system memory and not in VRAM (`radv_amdgpu_cs_domain`). A shader that reads push data beyond its inline registers then loads it from there. The floor test ran without `nosam`. So one game run without it, and the floor variants with it, are cheap A/Bs. The deep dive's sentence that the upload buffer is in VRAM on this machine holds only without `nosam` and is corrected there.

### The floor timed on the card, with option B's variants

`indirect::floor::floor_compute` and `indirect::floor::floor_mesh` (`crates/victory-gpu/src/indirect/floor.rs`, ignored tests), run later the same day on the RX 7900 XT, without and with `nosam`. One variant is one list of 2,355 dispatches (or mesh draws) of one thread group, timed on the card by one timestamp pair around the whole list. 32 warm-up lists, then 8 timed ones, all sent back to back; best of the 8. Shaders are DXIL (`deps/dxc`). The numbers below are from the pass with a keep-awake load on a second queue (its own load is in them); the shader clock, read from sysfs while the lists ran, was 2,600 to 2,790 MHz in that pass, at a median of 2,750 or more in every row. Warm-up alone did not hold the clock up for the light rows: they ran at about 1.6 GHz, and the floor read 0.071 microseconds against 0.041. vkd3d-proton puts its upload heap in VRAM in both settings on this machine, so memory the CPU shares is the custom write-back heap, as title memory read in place is.

Microseconds a dispatch, without and with `nosam`:

| Variant | Off | On |
|---|---|---|
| Floor: indirect, one pipeline, state set once | 0.041 | 0.041 |
| Stamp pair around every dispatch, resolved after each (the game until now) | 0.870 | 0.865 |
| The same pairs resolved at the list's end in runs of 8 to 128, 22 calls (`rtstamps` now) | 0.130 | 0.130 |
| Direct `Dispatch(1, 1, 1)` | 0.007 | 0.007 |
| Precise barrier after every dispatch (`waits::after(COMPUTE)`) | 0.438 | 0.417 |
| Precise barrier after every third | 0.147 | 0.139 |
| Precise barrier on draws after every dispatch (`waits::after(DRAWS)`), every third | 0.451, 0.166 | 0.439, 0.161 |
| Precise barrier on every shader after every dispatch (`waits::after(SHADERS)`), every third | 0.506, 0.182 | 0.495, 0.180 |
| Legacy UAV barrier after every dispatch | 0.747 | 0.821 |
| Another of 8 pipelines every dispatch | 0.106 | 0.106 |
| 8 to 40 root constants and views, all read, set every dispatch | 0.054 | 0.054 |
| 16 or 64 words loaded, any heap; dependent chains | 0.041 | 0.041 |
| All together: indirect, precise barrier every third, 8 pipelines, 40 constants and views, loads from shared memory, four record chains | 0.729 | 0.866 |
| Indirect `DispatchMesh` of one group, one small triangle or none | 0.198 | 0.388 |
| Direct `DispatchMesh` of one group | 0.017 | 0.017 |

Without a wait between them, one-group dispatches overlap and hide what each one loads. So every cost was measured again behind a precise barrier after every dispatch, against that barrier alone (0.438 off, 0.417 on). What each adds:

| Behind a barrier, added to each dispatch | Off | On |
|---|---|---|
| Another of 8 pipelines | +0.03 | +0.04 |
| 4 or 8 root constants alone | 0 to +0.01 | 0 |
| 16 to 60 root constants alone, set once or every dispatch | +0.01 to +0.12 | +0.56 to +0.59 |
| Views alone (a constant buffer, two one-view tables, a root SRV and UAV) | +0.13 | +0.13 |
| 8 to 40 root constants and the views | +0.26 to +0.35 | +0.83 to +0.88 |
| 16 words from card memory, a new line each | +0.27 | +0.27 |
| 16 to 64 words from shared write-back memory | +0.60 to +0.83 | +0.58 to +0.79 |
| Record chain, four times (record, row of the records' table, data) | +0.49 | +0.49 |
| The same twelve loads, independent | +0.02 | +0.02 |

Reading:

- The floor of section 6 above was the CPU's wall time over whole submissions, without held clocks. On the card a dispatch that waits costs about 0.42 microseconds with its barrier, and one that does not 0.04. Rows 1 to 3 of `batch_costs` (0.2, 2.9, 12 microseconds) measure the clamps and the CPU, not the floor.
- The game's stamps cost 0.83 microseconds a dispatch by themselves; the resolve once per list costs 0.09. The row of resolves in runs and the `after(DRAWS)` and `after(SHADERS)` rows come from a second pass, `floor_followup`, in which `after(COMPUTE)` read 0.430 and 0.420 and the clock was 2,490 to 2,780 MHz.
- `nosam` makes push data past a certain size cost about 0.56 microseconds a dispatch that waits, whether it is set once or every time, and about 0.86 with views beside the constants. It is a step, not a slope, and it follows the size of the root signature, not the count of constants: nothing at 10 words (8 constants and a root UAV), the full cost from 16 words on (8 constants with the views, or 16 constants alone), the same up to 62. Without `nosam` the same rows cost 0.01 to 0.35. [Inference: past the step RADV loads the push data from its upload buffer, which `nosam` puts in system memory, and the barrier's cache flush makes every dispatch fetch it again. Where the step sits does not match the 32 words of `radv_shader_info.c`; vkd3d-proton's push layout, or RADV's register budget for this shader, probably moves it. Not checked.]
- Small indirect mesh draws cost 0.20 microseconds each back to back, and 0.39 with `nosam`; direct ones 0.017 either way. [Inference: if most of the title's 6,400 to 8,150 mesh draws a frame are indirect, as step 15's 7,516 indirect executions suggest, and the rate carries over to the game, `nosam` costs about 1.2 ms a frame in mesh draws alone.]
- The precise barrier is cheaper than the legacy UAV barrier (0.44 against 0.75), and `nosam` adds 0.08 to each legacy one and nothing to a precise one.
- The gap of section 6, worked out again [inference]: the floor of the mix is about 830 times 0.42 plus 1,800 times 0.04 microseconds, 0.4 ms a frame. The title's 12.8 ms are sums of intervals stamped the old way; on the floor, that way lengthens an interval by about 0.14 microseconds (a mean of 0.21 against 0.07 resolved once per list), 0.4 ms over 2,600 dispatches. So about 12 ms of compute a frame lies above the floor.
- The stand-ins come to little of it [inference, a rough estimate]: stacked behind every one of the 830 waits, constants and views with `nosam`, loads from shared memory and a record chain add about 2.1 microseconds each, 1.8 ms a frame. Dispatches without a wait showed no cost from any of them. The rest is the title's own shaders, which first step 5 of option B times.
- Not covered: the test's shaders run one thread on zeroed data, and the chains read the same cached lines every time.
- The rows behind a barrier were run again on 2026-12-03 with the L2 kept across barriers: the next part.

### The floor with `RADV_LAZY_L2_WRITEBACK=2` (2026-12-03, no game run)

The question (issue 14 of the fork): are the costs behind a barrier above refills of the L2 the barrier emptied, or latency a wait lays bare? Step 14 kept the L2 across 95 % of the title's barriers and gained nothing in play; the reading above puts the `nosam` step down to the barrier's flush; the floor had never run under the mode.

What changed: the header of a floor pass prints `RADV_LAZY_L2_WRITEBACK` beside `RADV_PERFTEST` (`floor.rs`, `header`). Nothing else: the mode is an environment variable of the built driver.

What it should show, as the issue put it before the run: the rows fall to near the figures without a barrier, and the cost is the refill; or they hold, and it is latency. Read from the test before the figures were looked at, not written down before the run: a row that reads a new line every dispatch cannot be served from the L2 in either mode and should hold, so only the rows that read the same lines again can tell the two apart.

How it ran: `indirect::floor --ignored --nocapture --test-threads=1`, four passes one after another from 15:17:18 UTC, nothing else on the card: mode unset and 2, each without and with `nosam`. Output in `local/perf/floor-l2-20261203-151718/`. Every header names its mode. Figures are from the keep-awake part of each pass, best of 8 lists; the shader clock while the lists ran was at a median of 2,770 to 2,822 MHz in every row of all four passes (lowest single reading 2,425). With mode 2 stderr has "radv: RADV_LAZY_L2_WRITEBACK=2: barriers that name no image keep the L2 unless an RB wrote a misaligned image." and the last counts line of a pass reads 12,582,912 wrote back only, 12,572,911 kept the L2, 0 invalidated it (RB dirty): no barrier of the pass, `floor_mesh` included, emptied the L2. The passes with the mode unset repeat the pass of record of 2026-12-01 within 0.03 (the barrier alone 0.416 and 0.403 where 0.438 and 0.417 were).

Microseconds a dispatch, added to the precise barrier after every dispatch of the same pass:

| Behind a barrier, added to each dispatch | Unset, off | Unset, `nosam` | Mode 2, off | Mode 2, `nosam` |
|---|---|---|---|---|
| The precise barrier alone (`waits::after(COMPUTE)`), whole | 0.416 | 0.403 | 0.359 | 0.353 |
| Another of 8 pipelines | +0.03 | +0.04 | +0.03 | +0.04 |
| 4 or 8 root constants alone | 0 to +0.02 | 0 | 0 to +0.02 | 0 |
| 16 to 60 root constants alone, set once | +0.01 to +0.03 | +0.57 to +0.58 | +0.01 to +0.03 | +0.01 to +0.03 |
| 16 to 60 root constants alone, set every dispatch | +0.05 to +0.12 | +0.57 to +0.58 | +0.08 to +0.18 | +0.36 at 16, +0.62 from 24 |
| Views alone, set once | +0.13 | +0.13 | +0.07 | +0.07 |
| 8 to 40 root constants and the views, set once | +0.26 to +0.27 | +0.85 to +0.89 | +0.14 | +0.14 to +0.15 |
| 8 to 40 root constants and the views, set every dispatch | +0.31 to +0.35 | +0.83 to +0.86 | +0.21 to +0.29 | +0.46 at 8, +0.62 at 16, +0.76 from 24 |
| 16 words from card memory, the same line | +0.01 | +0.01 | +0.01 | +0.01 |
| 16 words from card memory, a new line each | +0.27 | +0.27 | +0.26 | +0.27 |
| 16 or 64 words from shared write-back memory, the same line | +0.60, +0.61 | +0.57, +0.58 | +0.01, +0.04 | +0.01, +0.04 |
| 16 or 64 words from shared write-back memory, a new line each | +0.79, +0.80 | +0.77, +0.80 | +0.78, +0.80 | +0.76, +0.78 |
| Record chain, four times (record, row of the records' table, data) | +0.49 | +0.49 | +0.31 | +0.31 |
| The same twelve loads, independent | +0.02 | +0.02 | +0.01 | +0.02 |
| Resolved records, four times (record, data; `floor_records`) | +0.29 | +0.29 | +0.18 | +0.17 |
| Slot chain with both probes at new lines, four times (`floor_records`) | +1.11 | +1.11 | +0.81 | +0.81 |

Rows the mode did not move, whole: the floor (0.040 in all four), another pipeline every dispatch without a barrier (0.104), indirect mesh draws (0.195 off, 0.384 with `nosam`), the precise barrier `after(DRAWS)` (0.437, 0.423, 0.436, 0.430) and `after(SHADERS)` (0.492, 0.478, 0.492, 0.485). Moved a little: the legacy UAV barrier (0.714 and 0.803 to 0.685 and 0.784), the stamp pair resolved after each dispatch (0.856 to 0.820), the row of all together (0.874 and 1.020 to 0.689 and 0.855), the clamp pass in one group over 256 jobs (2.29 and 2.42 a pass to 2.23 and 2.32).

Reading:

- Neither of the two answers alone. A load of lines read before, from system memory, is a refill: the same line of shared write-back memory costs 0.60 behind a barrier and 0.01 with the L2 kept, and push data past the step under `nosam`, set once, costs 0.57 and then 0.01 to 0.03. The inference in the reading above (the barrier's flush makes every dispatch fetch the push data again) is measured now for constants set once.
- A load of a line not read before holds, from the card (0.27) and from shared memory (0.79), as it must. So do constants set every dispatch under `nosam`: 0.976 whole in both modes from 24 constants on. [Inference: each set writes a new place in the upload buffer, a first read from system memory whatever the L2 holds.]
- The same line from card memory costs 0.01 behind a barrier that empties the L2, a new one 0.27. So a refill from the card is close to free on the floor and one from system memory is not. Why a line not read before costs 0.27 from the card when a refill costs 0.01 was not looked into.
- The record chain falls by 0.18 of 0.49, the resolved records by 0.11 of 0.29: about two fifths of a chain's cost is refill, the rest is the latency of loads that depend on each other, which the wait lays bare. The independent loads cost 0.02 either way.
- The barrier itself is 0.06 cheaper when it writes back and does not invalidate. `after(DRAWS)` and `after(SHADERS)` did not move; why was not read in the driver.
- Step 14 against this [inference]: what the mode saves on the floor, stacked behind every one of the about 830 waits of a frame, is the barrier (0.06), a line of shared memory read again (0.60), a record chain (0.18) and the views (0.07): 0.9 microseconds, 0.75 ms a frame, as a ceiling, under the 1.3 ms by which single runs differ (section 7). Step 14 ran with `nosam` [inference: `run.sh` added it to every game run until the set of section 8], and the title sets constants before nearly every dispatch (step 15), the case that holds. A title dispatch behind a waiting barrier takes 13 microseconds (section 9) against at most 1.53 for any row here in either mode: the refill is not what fills that gap.
- So step 14 is settled and the mode stays off: no gain in play, a ceiling of 0.75 ms a frame on the floor, against its risk of stale texels (step 14). A cold L2 is a cause for loads read again from system memory behind a wait, and a small one; it is no cause for first reads. A game run on `main` with the mode is the user's to ask for.
- Not covered, as before: one thread on zeroed data, and nothing here says how many of the title's loads behind a wait are read again and how many are first reads.

## 7. Open questions

- With the resolve once per list: is the shortest dispatch of each pipeline close to its mean? If yes, the cost is the shader's own. If not, is it because its dispatches differ in size (the thread groups column), or does the same work take longer some of the time? Only the second would change option B. Pipelines dispatched from a record have no group count and stay undecided.
- How many dispatches are empty? Answered in part (section 9): no direct one; the clamps count about 1,200 indirect dispatch records of no group a frame, a count that also holds unfilled slots of windows.
- How many thread groups does a typical dispatch ask for? A handful means each dispatch is one or two waves and its time is latency, not throughput.
- How much of the title's compute arrives on its own compute queues? Answered (section 9): four of them, about 980 dispatches a frame, a third of all. Their time is not counted apart.
- Do the 961 executions the joining kept alone and the 2,860 dispatches come in stretches, and how much of the compute time is in the long ones? Answered (section 9): 30 % of the stamped compute time is in stretches of 64 dispatches or more, all of them ending at the list's end.
- What does `nosam` cost in the game? One run without it (section 9) is no faster beyond the noise, and flickers much less. A second run settles both.
- How many mesh records does the clamp zero a frame, and what does the frame cost with them drawn? About 30 a frame at the test spot; drawn, the frame was about 1 ms longer in one run (section 9).
- Did the rebuilt Mesa driver or its remade pipelines cost 2 to 3 ms, or was it the area? The control run is 1.3 ms slower than the runs before the rebuild at 7,500 to 8,500 draws, within the spread of single runs.
- Why does the `dropped` figure stand at 320 to 340 draws a frame in every run of section 9, against 145 to 215 before?
- Why does a title dispatch behind a waiting barrier take 13 microseconds, against 0.42 for the floor's (section 9)?
- How much card time do the title's compute queues take? Answered (section 9, run Q): about 2.7 ms a frame of 12.3.
- Why did upstream turn frame generation off? The history does not say (commit `2773fdf`); only its author can.
- Where does the step in the cost of push data under `nosam` sit, between root signatures of 10 and 16 words, and how many of the title's translated pipelines are past it?
- How much of the 12 ms above the floor do the title's own shaders take, timed alone in the harness (option B, first step 5)?

## 8. What is built

All in the diagnostics build unless said otherwise; none of it changes what is drawn while its switch is off.

- `rtstamps` (`VICTORY_RT_STAMPS=1`, `crates/victory-gpu/src/host/rtstamps.rs`). A list's stamp pairs are resolved once, when the list is closed, in one call for each run of the ring it took, and read back some frames later; no dispatch waits for its pair any more. The frame line gives, per frame: the title's dispatches by kind, the direct ones of no group, those behind a waiting barrier and their time, and pairs not written; the 12 slowest pipelines, each with a histogram of single dispatches by microseconds (under 1, 2, 4, 8, 16, 32, 64, and more). The host's own scopes (`port:` with `VICTORY_PORT_TIMES=1`, the sampled `game:` ones with `VICTORY_PASS_SAMPLE=1`) have a line of their own and are never mixed into the pipelines. Every 12th line gives the session's totals: every title pipeline by time, uncut, with its shortest dispatch, groups, empty and waited dispatches and its histogram.
- Option A's counters, on the same switch. The compute-only stretches of each list: runs of the title's dispatches with no draw between them, by length (1, 2 to 3, 4 to 7, up to 128 and more), weighted by their stamped time, with how each ends (a barrier naming arguments final, another waiting barrier, none, the list's end) and the stretches and time whose next draw depends on them by the proxy of section 3 A. The title's barrier groups and its legacy barriers both count as barriers here. And the title's queues: runs sent (a submission, or its part between waits for memory values), host lists, dispatches and draws per frame, by queue and its list type, with the stamped time of each queue's dispatches and of those behind a waiting barrier. A list's time goes to the queue that sent it, read some frames after it ran; a list with stamped dispatches that was not sent within 30 frames counts as "not seen sent".
- Option G (every build). Both clamps count mesh records of x groups with y or z at 0 and dispatch records of no group: the clamp of one execution each record it bounds (a window clamped ahead of its executions once, its unfilled slots too), a batch once for each execution that reads the record. The frame line of indirect mesh dispatches gives both a frame. `VICTORY_MESH_ONE_DIMENSIONAL=1` ran such mesh records as (x, 1, 1); off by default then, so the frame was drawn as before. Since the merge of upstream 39a15b3 (branch `perf-upstream`) they run so by default, and `VICTORY_MESH_ONE_DIM=0` gives the old way.
- The floor test with option B's variants: `indirect::floor` above. Run it by name: `PKG=victory-gpu ./build.sh test --lib --no-run` in the build box, then the test executable under wine with `indirect::floor --ignored --nocapture --test-threads=1`, once more with `RADV_PERFTEST=nosam`. It needs `deps/dxc` (`VICTORY_DXCOMPILER` names another directory).
- The runtime. `env.sh` picks the newest GE-Proton by version, not the first by name: GE-Proton11-16 since this day. [Its release notes](https://github.com/GloriousEggroll/proton-ge-custom/releases/tag/GE-Proton11-16) list a fix for a pointer offset that 11-15 brought under Xwayland while the pointer is held in the window; whether this title met it was not checked. This project uses its own vkd3d-proton, Mesa and DXGI, so 11-16's newer DXVK and vkd3d-proton do not apply. `./setup.sh fsr4` takes the FSR 4 bridge from the Proton in use. After a change of runtime, `./setup.sh prefix fsr4` puts this project's libraries and the new bridge into the prefix again. Tests under wine need the native libraries as `run.sh` asks for them: `WINEDLLOVERRIDES="d3d12,d3d12core,dxgi=n;d3dcompiler_47=n,b"`.
- `run.sh`: `nosam` is left out of `RADV_PERFTEST` unless `NOSAM=1` (it was in by default until the set below); the log's first line names what `RADV_PERFTEST` was.
- The set of `docs/RESEARCH-FRAME-RATE-HOST.md` section 4, every build, on by default, each with a switch that turns it off:
  - One `ExecuteCommandLists` per joined submission (`host.rs`, `joint` and `joined`): a list of ours with one full barrier stands between two parts. `VICTORY_ONE_EXECUTE=0` sends the parts in calls of their own.
  - The batched clamp pass in one group with a prefix sum, sized by a direct dispatch (`indirect/batch.rs`). It charges the budget with one compare-and-exchange, as a group of 64 did. At its first use it runs beside the old pass over a table of hard records; a byte that differs puts the session on the old pass. `VICTORY_CLAMP_SCAN=0` brings back the groups of 64. Wide tables (1,024 jobs, 8 sources) are off: `VICTORY_INDIRECT_BATCH_WIDE=1`. On the card (`indirect::floor::floor_clamp`) a pass with its wait costs 5.4 microseconds as groups of 64, 2.3 in one group over 256 jobs and 3.2 over 1,024. At about 168 passes a frame, one group saves about 0.5 ms a frame against groups of 64 [inference: the floor's costs times the control run's count]. The check covers lanes 0 to 63 only: groups of 64 race for the budget, so the old pass's bytes are fixed only for one group.
  - The records copy (`VICTORY_RECORDS_COPY=0` turns it off) and `nosam` off (`NOSAM=1`).
  - Counters on the frame lines: `ExecuteCommandLists` calls and joints a frame, the host's own barriers (full waits, alias buffer transitions, prelude transitions), and why clamp batches end.
- The passes over textures picked by index (`draw.rs`, `heap_textures`) run on the threads that record the frame, several at once, and take their time from one allowance: 3 ms for every 33 ms of the clock, at most 9 ms saved up (`INDEX_PASS_MS`). A pass takes from it as it spends, for its look at what is due and slot by slot; one that finds it spent is left out until a later frame. Passes before a bake keep their own bytes and time and stop when the allowance is spent too: the bake's own sources come after the pass whatever it got to (`bring_bake_sources`). (They took up to 250 ms a pass; a time per frame did not hold across threads.) The `picked_textures` line gives their time a frame, the longest pass, the passes cut short and left out, the time before their slots, the longest single slot, the time of passes before a bake, and each phase's time a frame and longest call.

## 9. The runs of 2026-12-01, afternoon

GE-Proton 11-16, the normal build unless said otherwise, FSR quality at 2560x1440, no frame cap, ray tracing off, the test spot and route of `PERF-PLAN.md` (stand, walk about 60 s, drive about 60 s). Read with `local/perf/analyze.py` from the user's signal to the end of driving. One run each.

| Run | Log | Windows | fps | Frame | Draws | Frame time at 8,000 / 9,000 / 10,000 draws (fit) | Spread around the fit |
|---|---|---|---|---|---|---|---|
| 1. Control (`nosam`) | `play-20261201-150936` | 24 | 27.1 | 37.1 ms | 9,569 | 34.9 / 36.3 / 37.7 ms | 2.2 ms |
| 2. Without `nosam` | `play-20261201-151736` | 25 | 29.4 | 35.5 ms | 8,952 | 36.6 / 36.4 / 36.1 ms | 4.5 ms |
| 4. Mesh records run as (x, 1, 1) | `play-20261201-152903` | 24 | 26.5 | 38.3 ms | 9,542 | 34.9 / 37.1 / 39.3 ms | 4.4 ms |
| 5. Diagnostics build, `VICTORY_RT_STAMPS=1`, `VICTORY_PASS_SAMPLE=1` | `play-20261201-153532` | 35 | 24.4 | 41.5 ms | 10,001 | | |

The fit is frame time against draws over a run's windows of more than 5,000 draws. Run 2's mean fps holds one window at 3,000 to 4,000 draws (66 fps).

- Control. At 7,500 to 8,500 draws 35.1 ms a frame (8 windows), against 33.8 before the Mesa rebuild and 35.4 and 36.6 in steps 14 and 15. The clamps counted about 31 mesh records a frame with y or z at 0 (median 9, up to 123), and about 1,200 indirect dispatch records of no group. No record was refused for want of budget.
- Without `nosam`. At equal draws no faster beyond the noise: 0.1 ms slower at 9,000 draws, crossing the control's line, with twice its spread; the card was waited for 2.2 ms a frame less (`gpu_wait_ms` 11.3 against 13.5). The user saw much less flicker than in the control. [Inference: a flicker that changes with where RADV keeps its command buffers and push data is a race between draws whose timing that setting moves.]
- Series S. Not measurable (section 3 D).
- Mesh records run as (x, 1, 1). About 1 ms a frame longer at equal draws (0.8 at 9,000, 1.6 at 10,000), with twice the control's spread, so not firm. The counts of such records matched the control's (29 a frame), so the same place was seen. The user saw flicker just after loading and none noticeable later, and noticed no new geometry at this spot.
- Diagnostics. 24.4 fps, where the same build with the old stamps ran at about 19: the stamps now cost about 4 ms a frame, not about 16 [inference: from the control's 37.1 ms].

What the diagnostics run says, per frame, averaged over its 178 reports of one second in play:

- The title's compute, by its own stamps: 11.8 ms in 2,840 dispatches. The step 16 run, stamped the old way, gave 18.4 ms in 2,650: the old stamps added about 6.6 ms. Mesh draws (sampled) 13.3 ms in 8,550, ordinary draws 3.5 ms in 1,420: the same as in step 16, so the old stamps lengthened only the dispatches.
- Behind a waiting barrier: 560 dispatches, 7.4 ms, 13 microseconds each on average. The other 2,280 take 4.4 ms, about 1.9 each with the large ones among them. On the floor a dispatch behind a barrier costs 0.42 (section 6). The average hides two kinds. In the session totals (8,874 frames, menus and loading included, so the per-frame counts are lower than in play), pipelines averaging 32 microseconds or more take about half of the waiting time in few dispatches (32 a frame there), and pipelines under 32 microseconds the other half in many (349 a frame, about 7 microseconds each). The heavy ones are large dispatches doing their work; the light ones are where a small dispatch costs many times the floor's 0.42 [inference: scaled to play, about 500 light waiting dispatches a frame take about 3.5 ms, the heavy ones the rest of the 7.4]. The light ones spread over many pipelines: the five most frequent (`3b471c122be79b3e`, `764ca63daec9c616`, `6d7fe7745ab9c6d8`, `a53a7977fe762268`, `2fe078146e7045ff`) take a small part of it.
- Most dispatches cost almost nothing on their own: over the session, 77 % of the title's dispatches took under one microsecond, and among the small pipelines with five or more dispatches a frame the shortest is near zero for nearly all (median shortest against mean 0.00). The spread between shortest and mean asked about in section 7 is real, and it follows the waits.
- No direct dispatch asked for no group. The 1,200 empty records of the clamps are all indirect.
- The title's queues: its direct queue sent about 1,860 dispatches and 9,960 draws in 209 lists; four compute queues sent about 240 to 250 dispatches each, in about three lists each and no draws. A third of the title's dispatches were meant to run beside its drawing. That is option A's first form, and it has work to carry.
- Compute-only stretches, by length, as a share of the 11.8 ms: 1 dispatch 2 %, 2 to 3 4 %, 4 to 7 18 %, 8 to 15 10 %, 16 to 31 11 %, 32 to 63 24 %, 64 to 127 6 %, 128 and more 24 %. All stretches of 64 or more (8.7 a frame, about 2,050 dispatches, 3.6 ms) end at the end of their list. The compute queues' 12 lists a frame, with their 980 dispatches and no draws, are among the stretches that end there; the rest come from the direct queue. By the proxy, the next draw depends on stretches taking 2.6 ms of the 11.8, 1.9 of it in stretches of 32 to 63.

What this means for the choice of section 5 step 6 [inference]:

- A, first form. Run Q (`play-20261201-161748`, diagnostics build with `VICTORY_RT_STAMPS=1` only, 126 reports of one second from the user's signal, 25.7 fps) gives the time by queue, per frame: the direct queue 9.6 ms stamped in 1,930 dispatches (6.0 ms of it in 400 behind a waiting barrier); the four compute queues 0.65 to 0.72 ms each, 2.7 ms in all, in about 1,140 dispatches (1.7 ms of it in 180 behind a waiting barrier), in about 3.6 runs each. Every stamped list was seen sent. So giving the title's compute queues a host queue of their own can overlap at most about 2.7 ms a frame with the drawing, less the hand-overs: about 15 runs a frame, each behind the title's fence waits [inference: the stamped intervals are the time each dispatch took in line on one queue; beside the drawing they may take longer].
- B. The light waiting dispatches are the target: about 3.5 ms a frame against a floor of about 0.2 ms for them [inference, as above]. What makes them slow is the title's own shaders after a wait; first step 5 of option B times them alone. Their time spreads over many pipelines, so a fix that helps has to be one they share (how the translator reaches records and title memory), not one shader.

  First step 5 of B, the reading. The three most frequent light waiting pipelines are the title's GPU culling and binning passes: `3b471c122be79b3e` is `meshlet_culling: CS_BatchCullMeshlets`, `764ca63daec9c616` its paraboloid-shadow form, `6d7fe7745ab9c6d8` `sr_tracing: CS_RaytraceVBuffer_RayBinning…`. The culling passes write the indirect mesh records, which fits a pass that waits, is sized from a record and often has nothing to do. Their code, the title's native code (`victory shader-info --disasm`) against RADV's final code for our translation (`RADV_DEBUG=shaders` on `victory translate --pipelines`; the three matched to their dumps by size and stores), counted in the code and not per run, without `s_nop` and `s_delay_alu`:

  | Pipeline | Instructions | Scalar loads | Vector loads | Waits for memory (`s_waitcnt`) |
  |---|---|---|---|---|
  | `3b471c…` | 2,106 → 3,664 | 58 → 137 | 23 → 72 | 75 → 259 |
  | `764ca6…` | 7,366 → 13,828 | 168 → 241 | 71 → 264 | 227 → 855 |
  | `6d7fe7…` | 8,859 → 27,331 | 168 → 891 | 406 → 1,042 | 520 → 1,747 |

  The translation waits for memory about 3.5 times as often as the original [inference: the chains it adds to reach descriptor records and title memory, each a load whose address the next one needs]. How much of that runs, and what it costs, a replay of a captured frame would measure; the frame was captured, but its replay does not fit this PC (below). The shaders and their text lie outside the repository (game-derived); `indirect::floor::dxil_listing` makes the text of translated shaders that `victory translate --list` dumps with `VICTORY_EMIT_DUMP`.

  Run R, the capture for that replay (`VICTORY_RECORD`, diagnostics build, armed at the test spot by its `go` file), failed twice the same way (`play-20261201-163039`, `play-20261201-163605`). The recorder armed, captured the next frame and wrote about 22 GB (4.6 to 5.8 GB of contents, 16.6 to 17.2 GB of deltas of what the processor wrote); about 30 s later the title stopped with an access violation in its own code, both times at `victory-image+0x23cf683`, a write to address 0. `frame.bin` was never written, so neither capture can be replayed.

  The write to address 0 is the title's own hang watch: a thread that sleeps a second at a time and stops the title after thirty sleeps without a new frame; a sleep that took over two seconds starts the count again. Our stack dump at 20 s shows the recorder still comparing what the CPU wrote. With `VICTORY_RECORD` set, the title's sleeps of 500 ms or more now last while a capture runs (`replay/sleep.rs`). Run R2 (`play-20261201-172006`) captured the frame so: 47 submissions, 293 lists, 4.0 GB of the card's memory, 23.0 GB written by the CPU, 555 s, nearly all of it comparing what the CPU wrote.

  The frame cannot be replayed on this PC (30 GB). Of the 23.0 GB, 21.8 GB is title memory as the first submission found it, in 35 windows of 3,840 MB, each opened from title memory; the later submissions add about 20 MB each. A replay puts all of it into memory of its own on the PC; the first one took the desktop session down. Only 5.7 GB of the 21.8 GB is different content, and the windows do not share their bytes, so they cannot be folded into fewer. The replay now refuses a capture that would leave less than 4 GB of the PC's memory free.

  Two existing switches, one diagnostics run each with `VICTORY_RT_STAMPS=1` against run Q, the same routine, every figure over the play window only (the session totals at the end less those at the user's signal):

  | | Run Q | `VICTORY_RECORDS_COPY=1` | `VICTORY_SHADER_OPT=127` |
  |---|---|---|---|
  | Log | `play-20261201-161748` | `play-20261201-164231` | `play-20261201-165753` |
  | Title compute a frame | 12.16 ms in 3,050 | 11.30 ms in 3,060 | 12.37 ms in 3,020 |
  | Dispatches behind a waiting barrier | 586 at 13.1 µs | 593 at 11.5 µs | 597 at 13.1 µs |
  | The others | 1.81 µs | 1.81 µs | 1.88 µs |
  | `3b471c…` | 21.5 a frame at 9.8 µs | 21.4 at 8.7 µs | 21.8 at 9.9 µs |
  | `764ca63…` | 13.5 at 15.3 µs | 14.5 at 14.6 µs | 13.7 at 16.1 µs |
  | `6d7fe77…` | 2.8 at 31.8 µs | 2.9 at 22.5 µs | 2.9 at 32.8 µs |
  | fps (mean of 5 s windows) | 25.7 | 25.7 | 24.5 |

  - Reading the view heap's records from a copy on the card makes the waiting dispatches about 12 % cheaper (0.85 ms of compute a frame), beyond the 3 % that check C and E differed by at one place. The first link of the chain, a record read from system memory, is part of the cost and not most of it: a culling dispatch still takes about 9 µs against the floor's 0.42.
  - Merging the words of one console load into one read changes nothing.
  - Both switches change the translation: each run first made all 99,319 pipelines again, about 10 minutes.
  - Next, by agreement with the user: no more switches; the translator's chain itself is worked on, from the code of these shaders.
- `nosam`. One more run without it, to settle both the frame time and the flicker.
- G. Drawing the records costs about 1 ms here and showed nothing new at this spot. Where the missing geometry is (the mangrove bank, the sea of the boat intro) is the place to look before it becomes the baseline.

The flicker of run 5. The user saw much more lighting and shadow flicker in run 5 than in the control, constant through the run. Short checks followed at the house, the same sunny afternoon each time, about a minute of standing and walking, judged by eye:

| Check | Build | Switches | Flicker |
|---|---|---|---|
| A | normal | none | none noticeable |
| B | diagnostics | none | slight |
| C | diagnostics | `VICTORY_RT_STAMPS=1` | slight, as B |
| D | diagnostics | `VICTORY_PASS_SAMPLE=1` | slight, as B |
| E | diagnostics | both | worse; less than run 5 |
| F | diagnostics | `VICTORY_PASS_SAMPLE=1` | slight, as B |

- Run 1 and check A ran the same normal build and differed (usual flicker against none), so a single run decides nothing. E between D and F, each with one switch, is the one bracket: both switches together raise the flicker, either alone does not.
- Run 5 also drove the sunny main road; the checks stayed by the house, where shadows are dense.
- [Inference: the two switches together put a timestamp between nearly every two of the title's commands; that moves when its draws and dispatches run against each other, and a race between a write and a read of lighting or shadow data shows more often. The normal build has no such timestamps, but the race itself is in it; it is a lead for option F.]
- The dispatch numbers do not move with the draw sampling. Per frame, over the reports with more than 1,500 dispatches: check C (per-dispatch stamps only, at the house) 12.1 ms in 3,070 dispatches, 590 behind a wait at 13.2 microseconds each, the rest 1.74; check E (both, at the house) 12.0 ms in 3,060, 590 at 13.0, the rest 1.75; run 5 (both, the route) 11.6 ms in 2,800, 560 at 13.2, the rest 1.88. What the draw sampling moves enough to raise the flicker does not show in the dispatches' own times. How much the per-dispatch stamps themselves move them, against no stamps at all, no run can say.

The runs of the set of section 8 (release build, everything on, the test spot and route; the fit as above):

| Run | Log | Windows | fps | Frame | Draws | Fit at 8,000 / 9,000 / 10,000 draws | Spread | Card busy (log), lines under 90 % |
|---|---|---|---|---|---|---|---|---|
| Control | `play-20261201-150936` | 24 | 27.1 | 37.1 ms | 9,569 | 34.9 / 36.3 / 37.7 ms | 2.2 ms | 96.5 %, 9 of 121 |
| Set, first | `play-20261201-193034` | 23 | 26.6 | 38.4 ms | 8,515 | 38.6 / 38.2 / 37.7 ms | 6.5 ms | 94.4 %, 19 of 111 |
| Set, pipelines made again | `play-20261201-195036` | 24 | 28.8 | 34.9 ms | 10,880 | 32.5 / 33.3 / 34.1 ms | 2.1 ms | 95.9 %, 10 of 119 |

- Every item was on in both: about 18 to 20 `ExecuteCommandLists` calls a frame with 22 to 52 joints, the clamp pass in one group (its check passed), `RADV_PERFTEST` empty, the records copy.
- The title sent 68 to 71 submissions a frame in the first run and about 49 in the second, against 38 to 48 in every run before. Why is not known.
- No pipeline was made in play in either run, so making them again cannot explain the difference between the two. The two runs of the same code differ by about 5 ms at 9,000 draws: one run decides nothing.
- In the first run's slowest windows the card was busy 64 to 89 % of the time, against 99 to 100 % in its fastest: the card waited for work there.
- The user saw much more texture flicker in the second run. Suspects: the records copy (a slot changed without a mark is read stale until the audit reaches it, `PERF-PLAN.md` step 6), one call per submission (the driver moves textures into their first layout at the start of the call), `nosam` off (the run without it flickered less). By the user's decision it is left for later (see Goals).

Hitches. Every second of the three runs above, set against its frame time (the report lines from the user's signal on): in the slow seconds the card had no work for a large part of the frame, and the passes over textures picked by index looked at and uploaded the most.

| Run | Seconds | Frame, mean / slowest | Card idle a frame, slow seconds (over 42 ms) against fast (under 34 ms) | Looks at uploaded textures a frame, slow against fast |
|---|---|---|---|---|
| Control | 24 | 37.1 / 42.6 ms | 2.1 against 0.3 ms | 376 against 201 |
| Set, first | 22 | 38.6 / 56.1 ms | 11.3 against 0.4 ms | 752 against 267 |
| Set, second | 23 | 34.8 / 41.9 ms | no slow second | |

- In the first run the card's idle time correlates with frame time at +0.91, the looks at +0.90, the changed textures found at +0.84, the time our threads take to translate the title's lists at +0.67.
- The pass runs on a thread that records the frame, and nothing measured how long it took [inference: it is part of what the card waited for]. It now has a time per frame and is measured on the frame line; textures that do not fit come a frame or more later.
- Correction, found after the runs below: the pass's figures "a frame" (pass, setup, bake and phase times, passes cut, left out and run) are five times too high in every run of this section. Their line comes every 5 s and gathers 5 s of passes, but was divided by the frames of the last second only. Read 52 ms a frame as about 10, 14 as about 3, and so on. Fixed in the build after the last run here. The same divisor made these figures follow frame time by construction: the last second's frames are 1,000 / frame time, so each figure was its 5 s total times the frame time. Every correlation of the pass's figures with frame time in this section says nothing about the passes. The other counters on the 1 s lines (card idle, looks, present) are taken every second and are not affected.

The run with the first bound (`play-20261201-201247`, from 19:14:48 UTC; 24 windows, 29.6 fps, 35.1 ms at 8,975 draws; fit 33.3 / 35.1 / 36.9 ms at 8,000 / 9,000 / 10,000 draws, spread 8.8 ms; the slowest second 71.5 ms):

- The passes took 52 ms a frame, summed over the threads that ran them, and the longest single pass 275 ms. The bound held only in the passes without a budget of their own: those before a bake had 1,500 ms a frame, and the time before a pass's slots was not bounded at all.
- Over the seconds, frame time follows the card's idle time (+0.96), the title's time in present (+0.95) and the looks at uploaded textures (+0.90). (The passes' time, +0.84, is the divisor's doing: see the correction above.) In the slow seconds the passes took 89 ms a frame and the longest 196 ms; in the fast ones 32 and 38 (the first two five times too high).

The run with the second bound (`play-20261201-202128`, from 19:23:48 UTC; the bound per frame and the bake passes inside it, not yet the allowance): 25 windows, 30.0 fps, 33.7 ms at 9,301 draws; fit 31.5 / 33.2 / 34.8 ms at 8,000 / 9,000 / 10,000 draws, spread 3.2 ms; the slowest second 42.0 ms, the worst window 26.7 fps. The user found it the steadiest run so far, with more visual faults.

- The passes still took 50 ms a frame over all threads, 10.5 ms of it before their slots. No pass was left out: passes on other threads began before any had spent, and the bound per frame went back to nothing whenever a thread began the next frame. Hence the allowance above.
- A single slot took 30 ms on average at its longest in a second, and up to 51 ms. Which phase of it is not known yet; the frame line now gives each phase's time.

The run with the allowance (`play-20261201-203138`, from 19:35:39 UTC): 24 windows, 31.7 fps, 31.9 ms at 9,105 draws (median 30.7 ms); fit 30.0 / 31.7 / 33.3 ms at 8,000 / 9,000 / 10,000 draws, spread 3.0 ms; one second over 42 ms (43.3), the worst window 28.7 fps. The best run of the day, past the target of 33.3 ms at 9,000 to 10,000 draws.

- The passes took 14 ms a frame over all threads, down from 50; a single slot about 2 ms, at most 34 ms once.
- 11 of the 14 ms were the look at what is due (phase 0, `texture_slots_wanted`: every due slot and the queue's census, under the queue's lock), in about five passes a frame, of which all but one were cut short at once. (The pass time followed frame time over the seconds, +0.97, by the divisor alone.)
- Built after it: one pass a frame for each heap (`HostHeap::index_pass_frame`, the newest frame kept with `fetch_max`, as frames are recorded overlapping); a second one is left out.

The run with one pass a frame for each heap (`play-20261201-204956`, from 19:53:11 UTC): 25 windows, 33.2 fps by the windows' mean, 31.5 ms a frame (median 30.8 ms) at 9,242 draws; fit 31.8 / 32.2 / 32.6 ms at 8,000 / 9,000 / 10,000 draws, spread 4.7 ms; one second over 42 ms (50.7), the worst window 28.0 fps.

- Nothing changed in the passes: 14.7 ms a frame, 12.9 of it the look at what is due, 4.7 cut short and 0.8 left out a frame. So the repeats are not one heap's passes in one frame [inference: several heaps, each with a pass and a queue of its own].
- Built after it: the look walks the queue once for what is due and its census (it walked it twice, under its lock), and only the slots a pass can take are put in order, picked out in linear time (all due slots were sorted for every pass; a test holds the order to the old one). The frame line counts the passes that ran.

The run with the cheaper look (`play-20261201-205925`, from 20:03:16 UTC): 26 windows, 31.1 fps, 32.4 ms a frame (median 31.3 ms) at 9,654 draws; fit 30.3 / 31.5 / 32.8 ms at 8,000 / 9,000 / 10,000 draws, spread 2.5 ms; no second over 42 ms (the slowest 38.7), the worst window 26.9 fps. The steadiest run of the day by spread and slowest second. The user crashed into other cars twice while driving at the end, which does not usually happen [not explained: the frame times show no hitch there].

- The look at what is due took 9.8 ms a frame (12.9 before); about 4.6 passes ran a frame and every one was cut short.
- 4.6 passes a frame each spending about 2 ms is far more than the allowance gives (3 ms for 33), yet few were left out: passes on several threads began together while the allowance was barely above nothing [inference]. Built after it: a pass claims 2 ms of the allowance at its start, at once for all threads, and begins only if that much is there; the frame line gives the lowest the allowance was at a pass's start. [With the figures five times too high (correction above), the passes were about 0.9 a frame at about 3 ms in all: within the allowance. The claim was not needed for that; it is kept, as it still stops passes that begin at once.]

The run with the claim (`play-20261201-211407`, from 20:16:57 UTC): 26 windows, 30.1 fps, 34.8 ms a frame (median 32.3 ms) at 9,807 draws; fit 32.8 / 33.9 / 34.9 ms at 8,000 / 9,000 / 10,000 draws, spread 10.1 ms; one 5 s window at 77.8 ms (20:18:47), the worst window 25.4 fps.

- The claim holds: the allowance was as low as −27 ms at a pass's start, and 1.7 passes a frame were left out. Still 4.0 passes ran a frame, 8.2 ms of setup.
- The queue line showed 23,700 to 27,000 slots, 22,700 to 25,800 of them due, the oldest written 10,400 frames before (the census of whichever heap last ran a pass, so not one queue over time). The passes spent much of the allowance on the walk. The user hit two cars while driving in the run before; textures that late may include traffic or the road [inference, not shown by the log].
- Textures written by the title, from write to screen, over each run's window (from the `texture_late` lines; the line's own mean is since the start of the game):

| Run | Shown in the window | Mean wait |
|---|---|---|
| Control (`150936`) | 172,474 | 25 ms |
| One pass a frame for each heap (`204956`) | 15,687 | 41.4 s |
| Cheaper look (`205925`) | 39,002 | 7.3 s |
| Claim (`211407`) | 66,635 | 4.5 s |
| Kept order (`213214`) | 103,736 | 2.7 s |

- With nearly all slots due, an index by due frame alone saves nothing. Built after it: the order a walk makes (its first 1,024 slots) is handed out again for 250 ms. Each pass puts in front of it, newest write first, the new writes since the walk; slots looked at before whose backoff ran out (most of those that come due each frame) go behind it. Both are found without a walk: slots written or due sooner are noted, and an index of slots by due frame (kept where a slot is put in, taken out or its due frame changed) gives those whose frame came. Slots served or changed since leave it. A bake's walk (65,536 slots) does not replace it.

The run with the kept order (`play-20261201-213214`, from 20:37:41 UTC): 26 windows, 31.4 fps, 32.0 ms a frame (median 32.0 ms) at 10,063 draws; fit 29.9 / 30.9 / 31.9 ms at 8,000 / 9,000 / 10,000 draws, spread 1.8 ms; no second over 42 ms (the slowest 37.2). The best fit and the smallest spread of the day, at the most draws.

- The look at what is due fell to a third (4.4 against 8.2 in the line's units, five times too high; about 0.9 ms a frame). The queue line showed 1,463 of 25,337 slots due at the start and 25,624 of 26,164 at the end; it is the census of whichever heap last ran a pass (bake passes included, counted a few frames ahead), so the two are of different queues and say nothing of a backlog growing or shrinking.
- Title textures came to the screen 2.7 s after their write on average over the window, 104,000 of them (table above); the control showed 172,000 at 25 ms.
- A single slot still took up to 18 ms (33.7 ms once) inside a pass.
- Built after it: the pass's figures a frame are divided by the frames of their 5 s.
- Also built after it, chosen by the user: the allowance is 5 ms for every 33 (it was 3), for title textures to come sooner.

The run with the allowance at 5 ms (`play-20261201-215941`, from 21:02:20 UTC): 28 windows, 30.0 fps, 33.5 ms a frame (median 33.6 ms) at 9,992 draws; fit 31.3 / 32.4 / 33.5 ms at 8,000 / 9,000 / 10,000 draws, spread 2.0 ms; no second over 42 ms (the slowest 40.9).

- Title textures: 166,907 came to the screen in the window, 1.3 s after their write on average (104,000 at 2.7 s with 3 ms; the control 172,000 at 25 ms).
- The fit is 1.5 ms over the run at 3 ms (32.4 against 30.9 ms at 9,000 draws), with the same spread [inference: between runs the fit has moved by about 1 ms without a change, so part of it may be the route].
- The passes took 5.1 ms a frame (true units), 1.1 of it setup, about one pass a frame, 0.1 left out. The pass time a frame still follows frame time (+0.88) by construction: the allowance is by the clock, so the time a frame is the allowance's rate times the frame time.
- A single slot took up to 19 ms (46.6 ms once); the longest calls are in making the host texture and its view (phase 3, 20-28 ms).
- The processor read 57 MB/s of title memory on the card during play, as in the run before.
- Built after it: a host copy of a texture the title fills is no longer made by the texture pass on the thread that records a frame. The pass hands it to a thread of its own (`resource::make_aside`, at most 64 waiting, each texture once) and looks at the slot again from the next frame; a bake's pass still makes it at once. The frame line counts them (`made_aside`, `made_aside_ms`, `longest_made_aside_ms`, `aside_full`). Draws that read a texture with no host copy still make it where they are.
- And: the pass's check for a copy not made yet does not wait on the copy's lock, which the making holds throughout (`resource::host_copy_pending`).

The run with host copies made aside (`play-20261201-221810`, from 21:20:21 UTC): 23 windows, 30.1 fps, 33.4 ms a frame (median 33.8 ms) at 8,433 draws; fit 33.1 / 33.9 / 34.8 ms at 8,000 / 9,000 / 10,000 draws, spread 2.6 ms; no second over 42 ms (the slowest 41.7). Title textures 1.3 s late on average (124,524 in the window). No gain over the run before.

- Making host copies is cheap: about 3,350 were made aside in each 5 s, 46 ms in all (14 µs each); the longest 9 ms. About 21 asks in 5 s found the queue full.
- The pass's longest single calls did not go: phase 3 still 10-25 ms, phase 1 (the fingerprint) 13-40 ms. So the long calls of phase 3 are not the making of the copy (the inference above was wrong), but one of the other two calls in it (`HostHeap::mirror`, `placed_texture`, which takes `PLACED_TEXTURES`' lock) or a wait. The longest values (20.6 to 39.9 ms) are not whole ticks of the system timer (15.6 ms).
- Built after it, chosen by the user: the thread that made host copies aside is taken out again (no gain). A run to measure: phase 3 is three phases now (3 the host slot's view, `HostHeap::mirror`; 9 `placed_texture`; 10 the host copy, `resource::host_resource`). The frame line gives the longest wait for the three locks they take (`longest_lock_wait_ms`: the map of placed textures, a host slot's, a host copy's) and the longest fingerprint with its size and whether it lay on the card (`longest_print_ms`, `longest_print_mb`, `longest_print_on_card`). The thread's processor time is not taken: Wine gives it in 10 ms steps, read from `/proc` at each call.

The run to measure (`play-20261201-223027`, from 21:33:12 UTC): 23 windows, 29.9 fps, 34.3 ms a frame (median 32.3 ms) at 9,014 draws; fit 34.3 ms at 9,000 draws, spread 6.8 ms. Nothing changed in what runs; the figures are for the 5 s lines:

- `placed_texture` (phase 9) took up to 18.7 ms, and the wait for the placed textures' lock up to 21 ms in the same windows: those calls wait for that lock.
- The wait for a host slot's lock (`HostHeap::mirror`, draws included) reached 20-25 ms in five windows; the host copy's lock at most 2.9 ms. Phase 3 itself (the pass's own `mirror` calls) stayed under 3 ms.
- The fingerprint's longest calls (25-34 ms) were of textures of 0.4 MB and less, nearly all on the card; it reads at most 48 KiB. So its time is not the reading of bytes [inference: `inplace::texture_stamp`, `follow_texture`, or a fault in the memory it reads].
- The sweep that lets host copies go walks the table of title textures under its lock (`resource::let_go_idle`): about 7 ms a walk, 26 ms at the longest, some 0.6 walks a second. `texture_at` makes a new texture with the placed textures' lock held, and making one puts it in that table: it waits for the walk, and every lookup of a placed texture waits behind it [inference: the chain behind the 21 ms waits].
- Built after it: a new texture goes into a list of its own, put into the table the next time the table is taken (`resource::TEXTURES_NEW`); making one no longer waits for the sweep. The frame line gives the longest wait for the table too (fourth of `longest_lock_wait_ms`) and the longest of each part of a fingerprint (`longest_print_parts_ms`: stamp, follow, read).

The run with new textures out of the sweep's way (`play-20261201-224340`, from 21:45:51 UTC): 24 windows, 30.3 fps, 34.3 ms a frame (median 32.0 ms) at 8,910 draws; fit 34.6 ms at 9,000 draws, spread 9.2 ms; one second at 75.6 ms. Title textures 1.2 s late on average (136,583 in the window).

- The placed textures' lock: waits at most 9.8 ms (21 before), `placed_texture` at most 8.6 ms (18.7). The table of textures: waits of 12-26 ms in 11 of 23 windows, now only for those that still take it (a texture let go, the walks).
- The fingerprint's long calls are its read: 13-34 ms for at most 48 KiB, the stamp and the following of writes under 5 ms.
- Pages of title memory move between card and PC in waves (`um::residency`, a wave a tick): 1,150-1,280 pages in 10 s, 0.3-0.4 s of moving, about 200 µs a page. A wave holds the lock that the title's first touch of a page waits on (`lazy::materialize`) from its first move to its last [inference: the long reads of title memory, the fingerprint's among them, are first touches that waited for a wave].
- Built after it: a wave moves its pages 16 at a time, the lock held for one such chunk (some 3 ms). The frame line gives the longest hold of that lock and the longest wait of a first touch for it (`longest_moves_held_ms`, `longest_touch_wait_ms`).

The run with moves in chunks (`play-20261201-225351`, from 21:56:44 UTC): 25 windows, 30.6 fps, 32.8 ms a frame (median 32.5 ms) at 9,232 draws; fit 32.2 / 32.7 / 33.2 ms at 8,000 / 9,000 / 10,000 draws, spread 2.7 ms; no second over 42 ms (the slowest 39.2). Title textures 1.1 s late on average (148,900 in the window).

- The fingerprint's read still took 23-34 ms in most windows, where a first touch waited for moves 0-3 ms: the wave was not what it waited for (the inference above was wrong for those).
- While driving, 13,500 pages moved up in two minutes (4.0 s of moving), and a chunk of 16 held the lock up to 38 ms, with first touches waiting as long: some moves of one run take far longer than 200 µs a page.
- Slot locks (`HostHeap::mirror`): waits of 20-28 ms in 6 of 24 windows still.
- Built after it: a first touch of lazy title memory by our own copies (`crate::safecopy`) makes that page alone; the title's code goes on making up to 16 pages ahead (`watch::touched`) [inference: the fingerprint's three pieces each made 16 pages]. The frame line gives the longest first touch (title's, ours), the longest fallback of a copy that read on piece by piece, and the longest single move of a run of pages (`longest_first_touch_ms`, `longest_copy_fallback_ms`, `longest_page_move_ms`).

The run with our copies' first touches alone (`play-20261201-230507`, from 22:07:15 UTC): 25 windows, 29.6 fps, 34.1 ms a frame (median 32.9 ms) at 9,530 draws; fit 32.5 / 33.5 / 34.6 ms at 8,000 / 9,000 / 10,000 draws, spread 3.4 ms; the slowest second 43.5 ms. Title textures 1.3 s late on average (141,859 in the window).

- Our copies made no lazy page in a fault at all (0 ms in every window): the change above did nothing, and the inference behind it was wrong. A copy that read on piece by piece took at most 3 ms (35 once).
- The fingerprint's read still took 17-41 ms in most windows, with no fault and no fallback: the read itself, or its thread put aside [not known which].
- The title's own first touches of lazy memory took 30 to 52 ms in 23 of 24 windows: a thread of the title waiting in our fault handler while it makes the page and up to 15 after it.
- While driving, single moves of a run of pages took up to 42 ms (`um::place`), the lock held as long, and first touches waited up to 43 ms for it.
- Built after it: a first touch makes its own page in the fault; the pages after it are made on a thread of their own (`watch::make_ahead`). A page the title reaches before that thread does it makes itself. The frame line's `longest_first_touch_ms` gives the fault's wait and the making ahead.

The run with the pages ahead made aside (`play-20261201-231717`, from 22:20:13 UTC): 24 windows, 30.2 fps, 34.5 ms a frame (median 32.5 ms) at 9,485 draws; fit 33.5 / 34.2 / 34.9 ms at 8,000 / 9,000 / 10,000 draws, spread 11.0 ms; one second at 84.9 ms. Title textures 1.3 s late on average (156,284 in the window).

- The making ahead took 0.2-3 ms (35 ms twice, while driving). The fault's own wait did not change: 24-47 ms in every window, for one page. So the pages ahead were not the cost (the inference above was wrong). The thread that makes them (`watch::make_ahead`, commit 7c7e524) gave nothing measured, and it is started from inside the fault handler: a candidate to take out again.
- Four different things stall for the same 20-47 ms, in windows where no lock of ours was held that long: a first touch of one lazy page, the fingerprint's read of 48 KiB with no fault of the lazy kind and no fallback, a single move of a run of pages (`um::place`, up to 42 ms), and a host slot's lock (20-27 ms).

Where to pick up [inference, not measured yet]: what these share is Wine's memory bookkeeping. In Wine every access fault, and every call that maps, protects or queries memory (`VirtualAlloc2`, `VirtualProtect`, `VirtualQuery`, write watches, the driver's mappings), takes one process-wide lock. A call that holds it for 20-40 ms, such as a write-watch question over a large region (`watch.rs`, `GetWriteWatch`) or a query that walks a big pool, would stall all four. Next step, in one build: time each write-watch question (`GetWriteWatch` in `watch.rs`) and each step of a first touch in the fault (`open_touched`, `inplace::texture_write`, `port_descriptors::faulted`, `lazy::touched`), and see whether the longest question lines up with the stalls.

### The run to find the 20-47 ms stalls

Research: `docs/RESEARCH-WINE-MEMORY-LOCKS.md` (Wine's side, source of GE-Proton11-16: Valve's tree at `0be231deb686`) and `docs/RESEARCH-WINE-MEMORY-KERNEL.md` (Linux 7.3, amdgpu/TTM, the patched RADV). Two holders stay in the running, each read in source, neither measured:

1. **Wine's `virtual_mutex`, held across a write-watch scan.** Write watches here are the kernel's (userfaultfd write-protect and the `PAGEMAP_SCAN` ioctl), and `NtGetWriteWatch`/`NtResetWriteWatch` run the scan with `virtual_mutex` held and the kernel's `mmap_lock` taken for read. The scan's cost grows with the size of the range. Every access fault takes `virtual_mutex` (`virtual_handle_fault`), so one long scan stalls every fault, and every `VirtualAlloc2`/`VirtualProtect`/`VirtualQuery`, of every thread. It cannot explain the fingerprint's read with no fault.
2. **The GPU driver's move fence.** Every unified memory page is a buffer that shares the reservation of the process's GPU address space. A page move (`GEM_OP SET_PLACEMENT`, then the kick) is carried out at the next submit, as a copy that waits for all GPU work already queued, and it removes the CPU mappings of the moved page. Until the copy is done, a CPU fault on any unified memory page waits in `ttm_bo_vm_fault_idle`, and the kick waits for its own submit (`radv_amdgpu_um_kick`, up to 1 s). This fits all four stalls, the read with no fault of ours included (its fault is the kernel's, never seen by Wine), and their common length of a frame or so.

Measurement, in one run of the current build, no change to the game: `local/perf/wine-trace.bt`, started by `sudo ./local/perf/wine-trace.sh` (bpftrace, root, attaches to the game when it starts). Every event of 5 ms and more is printed with its UTC time, to line up with the frame line's longest calls in the same 5 s; every 5 s the longest of each kind:

- Wine: wait for and hold of `virtual_mutex`, by the memory call that holds it (`NtGetWriteWatch`, `NtResetWriteWatch`, `NtQueryVirtualMemory`, `NtProtectVirtualMemory`, allocations, frees, section maps, image maps, server calls under the lock), the user stack of a hold of 5 ms and more, and the fault path's own wait and hold; round trips to wineserver (`server_call_unlocked`) by the memory call that made them (the runs use GE's own wineserver: `PATCHED_WINESERVER` is not set).
- Kernel: waits for and holds of the game's `mmap_lock` (read and write), with the syscall that holds it; slow `mmap`/`mprotect`/`munmap`/`madvise`/`ioctl` (write-watch and DRM); user page faults of 5 ms and more with their kernel stack.
- GPU driver: GEM faults, waits for a buffer's reservation in a fault, waits in `ttm_bo_vm_fault_idle`, fence waits inside a fault, slow submits, buffer moves, userptr invalidations.
- RADV: moves and maps of unified memory pages (`radv_amdgpu_winsys_bo_alias_map`) and the kick (`radv_amdgpu_um_kick`).

Reading it: a stall in the frame line (`longest_first_touch_ms`, `longest_print_parts_ms`, `longest_page_move_ms`, slot lock waits) at time T is matched with the trace's events covering T. A `VM-HOLD` by `NtGetWriteWatch` names holder 1; `FAULT-IDLE`/`FAULT-FENCE` with a `KICK` names holder 2; `MM-HOLD` names a kernel holder. The probes slow the game a little (a few µs a probe hit) [inference: not measured]; this run's frame rate is not compared with others.

### What the trace run found

The run (`play-20261201-235539`, go at 22:58:10 UTC, trace `local/perf/wine-trace-20261201-225541.log`): 24 windows, 29.9 fps, 36.7 ms a frame (median 32.3 ms), with the probes on. In the two minutes, events of 5 ms and more:

| Kind | Count | Median | Longest |
|---|---|---|---|
| A CPU fault on a GPU-driver page (`amdgpu_gem_fault`) | 567 | 17.6 ms | 42.9 ms |
| Such a fault waiting for the shared reservation (`ttm_bo_vm_reserve`) | 435 | 15.4 ms | 42.9 ms |
| Such a fault waiting for a move to finish (`ttm_bo_vm_fault_idle`) | 132 | 27.7 ms | 40.0 ms |
| The game's `mmap_lock` held for read by a fault | 136 | 27.7 ms | 40.1 ms |
| Waits for `mmap_lock` (munmap, mprotect, faults behind them) | 209 | 21.6 ms | 38.6 ms |
| A RADV page move with its kick (`radv_amdgpu_um_kick`) | 105 | 38.4 ms | 57.0 ms |
| Slow GPU submits (`amdgpu_cs_ioctl`) | 140 | 21.8 ms | 40.1 ms |
| Wine's `virtual_mutex` held (all by `NtAllocateVirtualMemory` of the title's threads but one) | 52 | 25.5 ms | 38.6 ms |
| Wine faults waiting for `virtual_mutex` | 221 | 25.3 ms | 38.0 ms |
| Write-watch scans (`NtGetWriteWatch`) over 5 ms | 0 | | |
| Slow wineserver round trips | 1 | 6.4 ms | |

- Holder 1 (a write-watch scan holding Wine's lock) is ruled out: no scan took 5 ms.
- Holder 2 explains most of the long stalls. Page moves of unified memory (the `page residency` thread, about one move a second, each with its kick waiting some 38 ms for the GPU) line up with them: 77 % of the waits for a move to finish, 74 % of the long `mmap_lock` holds, 79 % of Wine's long lock holds and 84 % of Wine faults waiting for it overlap a kick, where kicks cover about 3 % of the time. The two most frequent kinds overlap less: 38 % of the waits for the shared reservation (166 of 435) and 47 % of the GPU-driver page faults (267 of 567). The rest wait for ordinary submits holding the shared reservation; whether those faults come from earlier moves (a move removes the page's CPU mappings, so its next touch faults later) is not known [inference]. The same trace with `VICTORY_PAGES=0` would tell.
- The chain: a CPU fault on a GPU-driver page waits for the move (or for a submit holding the shared reservation) while it holds `mmap_lock` for read. A `munmap` or `mprotect` queues behind it for write, and every fault that needs `mmap_lock` queues behind that. The title's `NtAllocateVirtualMemory` waits for `mmap_lock` (its kernel stack: `lock_mm_and_find_vma` in a page fault) with Wine's `virtual_mutex` held, so every Wine fault of every title thread waits for it too: several title threads at once for 22 ms in one example (22:58:20.354).
- In the same two minutes the residency moved 13,568 pages up (9,464 of them only seen by the card, never touched by the CPU) and 6,147 down because the CPU touched them.
- The earlier runs with page moves on and off (`docs/PERF-PLAN.md`, results step 2) showed no fps gain from the moves: 27.0 fps on against 28.8 off, at fewer draws off.

### Built after it: page moves by frame swap

Design: `docs/DESIGN-UM-PAGE-MOVES.md`, chosen by the user over turning moves off or making them rarer. Commit adb0438.

- A page no longer moves by `GEM_OP SET_PLACEMENT`. Each page points at a 64 KiB frame that stays in VRAM or in RAM; a move takes a frame of the other kind, switches the page's GPU addresses, copies the 64 KiB with a submit of our own, and gives the old frame back after the copy. No move fence lands on the reservation all unified memory shares.
- Every submit waits for the last pending copy; the copy waits for earlier GPU work.
- A page being moved is held off the CPU on its own: a first touch, a copy through its window or a DirectStorage write waits for that page alone (a per-page bit, in place of the lock all first touches shared). Waits log after a second and go on.
- Checked: the card test moves 128 MiB of patterned pages up and back down and checks the bytes from the CPU and the card; reads of four other pages during the moves took 138 µs while the copies ran some 20 ms more. Suite: 290 passed, the 11 known failures.
- Some pages no longer move (a view that cannot be kept off the CPU, a write-watched view); the residency line counts them.
- The next run: the same trace (`local/perf/wine-trace.bt`, its probes moved to the new place, settle and copy calls). `FAULT-IDLE` should fall to about none, waits for the shared reservation and slow submits should fall, and the 20-47 ms first touches and reads with them [inference until measured].

The run with frame swap and the trace (`play-20261202-012813`, go at 00:43:34 UTC, trace `local/perf/wine-trace-20261202-002815.log`): 25 windows, 28.0 fps, 40.1 ms a frame (median 35.4 ms) at 9,945 draws; fit 40.8 ms at 9,000 draws, spread 18.7 ms; one second at 113 ms. Worse than every run before it. No copy waited a second.

- The stall that held up everyone is gone. Against the trace before (same two minutes, events of 5 ms and more): waits for a move to finish 0 (132), Wine faults waiting for `virtual_mutex` 3 (221), holds of `virtual_mutex` 3 (52), long `mmap_lock` holds 18 (136), slow submits 4 (140), waits for the shared reservation 348 at a median of 12.1 ms (435 at 15.4 ms).
- A new stall of our own replaced it: a title thread that touches a page being moved waits for the whole wave of moves to settle, not for its page's copy. Those waits took 64-255 ms at the longest in every window, growing over the run (the frame line's `longest_touch_wait_ms`); the fingerprint's reads waited as long.
- Moves got slower: 13.5 s of moving in the two minutes (4 s before) for about 14,000 pages up and 7,400 down. Single place calls took 11 ms at the median, 31 ms at the longest.
- 1,031 pages were not moved as a view of theirs could not be kept off the CPU.
- Next: end a page's wait when its own copy is done (settle each run, not each wave), and keep a wave short enough that a wait stays within a frame.

### Built after it: settle per batch (commit 11fb300), and its run

- The residency settles each batch of up to 32 pages and frees their moving marks at once; a wave's moves are queued and drained with 8 ms of moving a tick. Copy addresses are made once per frame; free RAM frames are kept; GPU-address updates of moved pages are no longer delayed into our copy submit (it held the shared reservation for the batch's page-table work). A reviewer checked in kernel source that the undelayed updates still wait for earlier GPU work and that the copy runs after them.

The run (`play-20261202-021016`, go at 01:24:31 UTC, trace `local/perf/wine-trace-20261202-011018.log`): 24 windows, 29.4 fps, 34.4 ms a frame (median 33.6 ms) at 9,707 draws; fit 32.3 / 33.5 / 34.7 ms at 8,000 / 9,000 / 10,000 draws, spread 3.2 ms; the slowest second 43.6 ms. Title textures 0.96 s late on average (142,066 in the window), the least since the cap went in. No copy waited a second. The pipelines were compiled again before it: the driver rebuild changed the cache key (`pipeline/known.rs` `fingerprint`, through the serialized pipeline library's driver id).

- Back to where the runs before frame swap were (fit 32.4-34.6 ms), with the shared stall still gone: in two minutes, waits for the shared reservation 121 at a median of 10.0 ms (348 and 435 before), Wine faults waiting for `virtual_mutex` 2, its long holds 7, long `mmap_lock` holds 9.
- A title thread touching a moving page still waits 26-65 ms at the longest in each window (one batch: place, copy after the GPU queue, settle; settle 29 ms at the median, 53 at the longest). The fingerprint's read waited as long in about half of the windows.
- Moving costs much: 19.3 s of the residency thread's two minutes, 9,500 pages up (6,300 of them only seen by the card) and 4,450 down because the CPU touched them. `GEM_VA` calls over 1 ms: 247 (5.8 ms at the median, 37 at the longest); buffer creates over 1 ms: 151.
- So the frame swap removed the stall that held up every thread, and made the moves themselves and a touch of a moving page the cost. No fps gain yet. Where to go from here: `.claude/session-summary.md`.

### Built after it: a touched page on the card is watched before it moves down

Why not let reads of a moving page go to its old frame: the title's submits made after the address switch write the new frame, and each ends after the copy. A read-only view of the old frame that is still mapped then (between the copy's end and the residency thread taking it away) misses those writes: a readback after its fence could read the bytes of before. Nothing of ours can order "view taken away" before "a later submit is done" without holding submits back. So the page's CPU views stay off it for the whole move, and the moves that meet a touch are cut instead.

- A page on the card that the CPU touches no longer goes down at the next wave. Its views are taken from the CPU and it stays (`um/residency.rs` `watch_up`). A touch within the next 2 s (`PROBATION` ticks) sends it down as before; with none the watch ends, and a later touch starts a new one. A page the title fills once and leaves to the card is not moved at all, down or up again [inference: most of the 4,450 down moves were such pages; the run will tell].
- A page seen by the card and never touched by the CPU goes up only after three waves (3 s) in that state (`SEEN_HOLD`): a page the title fills soon after the card first sees it is not caught by its first touch in a move.
- A page the CPU uses on still goes down once, and a touch during that move waits for its batch as before.
- The residency line counts the pages watched up at a first touch; the frame line gives how many touches waited for a move (`touch_waits`) beside the longest (`longest_touch_wait_ms`).
- Rust only: no Mesa rebuild, the pipeline cache stays valid.
- Checked: builds; the card test (`um::tests::pages_move_between_ram_and_card_with_their_bytes`) passes. No test drives the residency's plan; the run has to show it.
- The run should show: far fewer pages "down when the processor touched them again" than 4,450, fewer seen-only up moves than 6,300, seconds moving well under 19, `touch_waits` few, and the fingerprint's long reads rarer (fewer moves to meet).

The run (`play-20261202-131010`, go at 12:11:47 UTC, no trace): 24 windows, 28.9 fps, 35.0 ms a frame (median 33.8 ms) at 10,272 draws. No copy waited a second.

- It did not do what was expected. In the two minutes: 11,900 pages up (7,300 of them only seen by the card; 9,500 and 6,300 before), 3,240 down when the CPU touched them again (4,450 before), 5,480 watched up at a first touch, 19.9 s moving (19.3 before).
- So about 2,200 pages stayed up after one touch, and 3,240 were touched again within the 2 s and went down: most touched pages are used on by the CPU, not filled once (the inference above was wrong for those). The 3 s hold did not cut the seen-only up moves.
- Touches that waited for a move: 279 in the two minutes (3 to 30 a window), 32-62 ms at the longest in each window. The fingerprint's read took 17-31 ms in 4 of 24 windows (about half before).
- The seconds moving do not follow the demand: the plan is never empty, and a tick moves one batch whatever it holds (a settle of 28-49 ms against a budget of 8 ms). The driver's line gives about 1,300 pages in 950 copies each 10 s: 1.4 pages a copy, with 0.7-1.0 s waiting for a copy slot and 0.5-0.75 s pointing GPU addresses.
- Frame rate as before (29.4 fps at 9,707 draws in the run before; more draws here).
- Taken out again (the user's choice: nothing got better). The change is kept as `docs/tried/watch-before-down.patch` (applies to commit 7c8ef33), with the `touch_waits` count of the frame line in it.

### Built after it: a batch's pages in one copy

- The residency gave the driver one call for each run of neighbouring pages, and each call made a copy submit of its own: 1.4 pages a copy in the runs. The 17th copy of a batch waited for the first to end (16 copy slots), the settle then for the last: two waits for the GPU's queue in a batch.
- Now a batch's pages go to the driver in one call for each way (down, then up), as a list of runs of any pools (`Um::place_runs`, RADV `radv_amdgpu_um_place`), and the driver makes one copy submit for the list (up to 73 pages a submit). Title submits are held off once for the list, not once for each run.
- The lock that keeps new views off the pages (`Um::state`) is held for the whole call one way, where it was held run by run: a first touch of any lazy page can wait for it that long [inference: about the time of pointing the GPU addresses, 0.5 ms a page; the frame line's `longest_page_move_ms` gives it].
- Checked: the card test passes, with scattered runs of two pools moved up and down in one call each and their bytes compared.
- The run should show, in the driver's line: pages a copy near 30, the wait for a copy slot near none; in the frame line: `longest_touch_wait_ms` and `longest_settle_ms` nearer one wait for the GPU's queue; in the residency line: fewer seconds moving for as many pages, or more pages moved. The pipelines compile again before it (Mesa rebuilt).

The run (`play-20261202-132409`, go at 12:38:51 UTC, no trace): 24 windows, 29.6 fps, 34.6 ms a frame (median 33.7 ms) at 9,658 draws. No copy waited a second, none was refused. One window at 16.1 fps: the frame clock stood still for about 0.7 s at 12:40:04 (the two runs before have one and two such gaps; cause not known).

- The driver's line: about 1,300 pages in 51 copies each 10 s, 25 pages a copy (1.4 before). No wait for a copy slot (0.7-1.0 s before); pointing GPU addresses 0.1-0.24 s (0.5-0.75 s); waiting in settle 0.9-1.3 s (0.25-0.5 s): 1.1-1.5 s in all, against 1.6-2.1 s.
- The longest place call one way: 4.5-7.5 ms in 19 of 24 windows, 30 ms at the worst (25-37 ms in every window before). So the lock that first touches share is held far shorter, though it is held for a whole call.
- A touch of a moving page waited 22-49 ms at the longest in each window (32-62 ms); the settle 35-49 ms (28-49 ms). The fingerprint's read took 12-35 ms in 8 of 24 windows.
- In the two minutes: 10,900 pages up (6,800 of them only seen by the card), 5,550 down when the CPU touched them, 16.8 s moving (19.3 and 19.9 before). As many pages as before: a tick still moves one batch, and the plan is never empty.
- Frame rate as before (29.4 fps at 9,707 draws).

### The run of `perf-upstream`: the chosen parts of upstream, seen-only moves off

What the branch holds: "What came from upstream and from RDNA-proton-line" below. The run (`play-20261202-140534`, go at 13:21:45 UTC, no trace): 26 windows, 30.2 fps, 33.8 ms a frame (median 32.6 ms) at 8,983 draws. No copy waited a second, none was refused. One window at 17.5 fps (13:23:08-13, the frame clock went on; cause not known).

- Frame rate as on `perf` for its draws: 33.8 ms at 8,983 draws here, 34.6 ms at 9,658 in the run before, about the 1.2 ms for each 1,000 draws of the earlier fits. Fewer draws though mesh records of (n, 0, 0) now run (2.9 a frame): the route differs more from run to run than they add.
- With the seen-only up moves off, in 132 s: 4,430 pages up (10,900 before), 3,450 down when the CPU touched them (5,550), 9.6 s moving (16.8). While walking the mover had little to do (about 260 pages in 22 copies each 10 s); while driving it ran at its rate (about 1,200 in 48).
- So most of what still goes up comes down again: 3,450 of 4,430. The warm pages (read by the card lately, kept off the CPU for 2 s) are mostly pages the CPU uses too.
- A touch of a moving page still waited 24-43 ms at the longest in every window; the settle 27-45 ms; place calls 7-14 ms (20 once). The fingerprint's read took over 20 ms in 2 of 26 windows.
- The card's free memory at the end: 1,842 MB (2,167 MB in the run before), with the frames now in the driver's tally.

### The run of `perf-rdna` with the 20 GB profile: the mover had no room

What the branch holds: "What came from upstream and from RDNA-proton-line" below; `run.conf` held their profile for a 20 GB card (`config/profile-20gb.conf` at commit 2239aa3). Twelve commits and five settings changed at once, so the run shows the whole, not its parts. The run (`play-20261202-145200`, go at 13:56:13 UTC, no trace): 25 windows, 27.4 fps, 36.7 ms a frame (median 36.0 ms) at 9,354 draws; windows from 22.2 to 31.2 fps. No copy waited a second, no device lost, no gap in the frame clock.

- Slower: about 34.2 ms was to be expected at 9,354 draws from the two runs before (33.8 ms at 8,983, 34.6 ms at 9,658), so about 2.5 ms a frame more. The card was busy 99.1 % of the time (97.4 %).
- No page moved: 37 pages up since the start, none in the window, 0 s moving, and 16,770 pages "not moved as a view of theirs could not be kept off the CPU" in the window, 128 for each wave (106 to 313 in the whole run before). With `VICTORY_TITLE_VRAM_MB=3072` the title's second write-combined pool (710 MB) was left in RAM (the log: "write-combined title memory starts in RAM, the card's room for title memory is taken"; on the card in the run before), and 2,201 MB of title memory was on the card against 3,431 MB. The card was not short of room for moves by the residency's own count [inference: about 680 MB]. [inference: a write-combined pool's pages become candidates to go up without the checks other pools get (`tick`: `if !combined`), the card read 250 MB of that pool lately, so its pages are the 128 warmest of every wave, and each is refused in `move_batch`; they take the wave's whole budget and nothing else is planned. Which check refuses them was not read out.]
- So this run is also a run without moves: no touch waited for a move, no settle, and the fingerprint's read never took 17 ms (2 to 8 windows of the runs before had one). The long reads of the fingerprint came from moves.
- What made it slower is not shown by this run [inference: the 710 MB pool, of which the card read 250 MB lately, now read from RAM; the card is the limit at 99 % busy]. The settings that stay changed beside the room (texture room 68/78, `VICTORY_TEXTURE_KEEP=line`, `VICTORY_LATE_MOST=512`, `VICTORY_BVH_IN_PLACE=0`) and the twelve commits are not told apart either.
- For a later look: pages refused in `move_batch` take the wave's budget again at every wave; a refused page should stand back for a while.
- `gpu_wait_ms` fell from 14.4 to 0.75 ms a frame [inference: `VICTORY_LATE_MOST=512`, the sender no longer waits for lists in the air].
- The card had 5,628 MB free at the end (1,842 MB before): what the profile is for. Lines of "no room for new" textures: 60 in the window; the run before had 124 in its whole log, so not new.

### The run of `perf-rdna` with the settings of before: the twelve commits by themselves

`run.conf` as in the runs before the profile (kept as `local/run.conf.before-rdna-profile`; the profile's as `local/run.conf.rdna-profile`). The run (`play-20261202-150300`, go at 14:06:54 UTC, no trace): 26 windows, 30.4 fps, 33.2 ms a frame (median 32.9 ms) at 9,354 draws; windows from 24.0 to 34.4 fps. No copy waited a second, no device lost, no gap in the frame clock.

- About 1 ms a frame better than the runs before for its draws: brought to 9,354 draws at 1.2 ms for each 1,000, the four runs before stand at 33.9 to 34.2 ms, this one at 33.2 ms. One run; the spread from run to run is not much smaller than that.
- On the threads the commits are for: preparing 4.28 ms a frame (4.48 in the run of `perf`), copies 1.48 ms (1.72). The wait for the card as before (14.0 ms; 14.5).
- The mover as on `perf`: in 132 s 4,790 pages up, 3,740 down when the CPU touched them, 11.0 s moving (4,430, 3,450 and 9.6 s); a touch of a moving page waited 20-42 ms at the longest in each window, the fingerprint's read took 17 ms and more in 4 of 26 windows. The 710 MB pool was on the card again.
- Against the profile run at the same 9,354 draws: 33.2 ms here, 36.7 ms there. The profile's settings cost about 3.5 ms a frame on this code; they kept 5.6 GB of the card free where this run left 2.5 GB.

### What came from upstream and from RDNA-proton-line

The branches named in the runs above (`perf`, `perf-upstream`, `perf-rdna`) were merged into `main` on 2026-12-02 and deleted.

From upstream `origin/main` (d044248), cherry-picked with `-x`:

- Taken: build and setup fixes (PR 48, 78, 132); pipelines (PR 81, 98, 100, 114, 1b517fd); card memory (ce61ce3, PR 49, PR 110, 7df1fdd); rendering (dbd059f, b3cc597, b73c5c5, PR 56, 00fbdd8, PR 99, 1ccb580, 51ada78); pads (PR 50, PR 129); `VICTORY_WARM=0` (PR 101); switches off by default (0bab220, e6ac069, 914276d, fd19a20).
- 39a15b3 (mesh records of (n, 0, 0) run as (n, 1, 1)): we had it as a switch, off. Now on by default under upstream's name, `VICTORY_MESH_ONE_DIM=0` for the old way; `VICTORY_MESH_ONE_DIMENSIONAL` is gone. It draws more (option G: about 1 ms a frame).
- Ported by hand: frames count in RADV's memory tally (d08da1a; `radv_amdgpu_um_frame_track`), so the budget vkd3d-proton sees no longer shrinks by every page on the card [inference: host textures may take more of the card; watch the free MB of the residency line]. Pages only seen by the card go up only with `VICTORY_PAGES_SEEN=1` (from PR 93).
- Skipped: the old mover's changes (518bc1b; the residency part of 2039e43; the rest of PR 93, neutral here by `local/pr93-review.md`), 8aec563 (maps every lazy page to the card at once), 2039e43 as a whole (31 conflict hunks, needs splitting), 1704446 (native pipeline variants), the FSR and interface plane work (e949bdb, 3f7cddd, PR 51, PR 60: to look at apart, it overlaps ours), the menu (PR 118, 42a9205), frame generation (b76f277, PR 128), pillarbox (PR 139), LOD switches (PR 133), the replay comparison (eb51227).
- PR 48 changed how `env.sh` compares a dependency's tree with its patch; `deps/vkd3d/.git/um-patch` was written again for it (its tree had no changes of its own).

From https://github.com/kroeeee-eeee/RDNA-proton-line (a fork of PRBC's RDNA2-proton-cherrypick on our merge base, tested on an RX 7900 XT), cherry-picked with `-x`, no Mesa change:

- For the submitting and recording threads: 62227be (`card_dirty` takes only the copies touched since its last call; `VICTORY_CARD_DIRTY_SCAN=1` for the walk), 70e865b (our own SSE2 `memcmp` under Wine), 5db4d9d (`make_waiting` skips its locks when nothing was made), 4504aba (the heap's buffer ranges kept packed), 0d916d9 (the shadow refresh compares with AVX2), 175fc0e (the idle texture sweep wraps), be5b5da (lists the title submitted are translated first; `VICTORY_THIN_URGENT=0`), 49aacaa (DirectStorage: oldest batch first, one worker woken per read; `VICTORY_DSTORAGE_ORDER=fair`, `VICTORY_DSTORAGE_WAKE=all`).
- Fixes: 1d9165e (one transition per resource in a barrier call), 0fedcc2 (records reclaim race), 08d877d (fence references), d6a92d1 (16 MiB helper stacks).
- 5db4d9d's two tests sat inside a function there and never ran; they are in the test module now and pass.
- Two switches of theirs, off unless set: `VICTORY_TITLE_VRAM_MB` (the `um.rs` part of 1fbd812) and `VICTORY_TEXTURE_KEEP=line` (f00684a). Their profile for a 20 GB card was run and dropped (above).
- Not taken: `VICTORY_THIN_ORDER` (ca76822, vegetation at its farthest detail for a frame, about 1.5 ms), b97c80a (the early depth test wherever asked; changes the shader cache key), 17d812f (launches of no group not sent). The map of all 161 commits against the tree of that day (clean, 3-way, conflict): `local/research/rdna-proton-line-map.txt`.
- Their figures that bear on ours: seen-only pages cost them about 3 fps on an RX 6700 XT; 3 GB of title room on the card measured as 4 GB there (ours is 8 GB).

## 10. The research of 2026-12-02 and what was built from it

Two reports, read from source and from this record, nothing run: `docs/RESEARCH-VICTORY-PERF.md` (large changes in VIctory itself) and `docs/RESEARCH-UNIFIED-MEMORY-STACK.md` (what RADV, vkd3d-proton, Wine and the kernel allow for title memory on a card apart from RAM). Their citations were not checked line by line.

### RADV's pipeline cache key pinned

- What changed: `setup.sh` builds Mesa with `-Dradv-build-id` (`RADV_BUILD_ID`), so RADV hashes that id into its cache UUID in place of the build id of each build (`deps/mesa/src/amd/vulkan/radv_physical_device.c`, `radv_device_get_cache_uuid`). The id is the build id of the driver built at 13:49 that day, so the key of that build stays.
- The guard: beside the id stands a hash of the Mesa version and of the patch outside `winsys/`, `radv_device_memory.c`, `radv_radeon_winsys.h`, `radv_um.h` and `radv_cmd_buffer.[ch]` (today `radv_shader.c` and four files of `src/compiler`). `step_mesa` stops when it differs and prints the hash to set with a new id. That the left-out files cannot change a compiled shader is [inference] from what they hold, not shown by a test.
- Checked: before the rebuild `pipelineCacheUUID` df1efd88-82ca-9fdc-6751-b5e62ca0d4ba at build id 94a2da49…; after it the same UUID at build id 4c0379fb…; `./run.sh warm`: 99,323 pipelines known, 99,323 made before (c2eb9287206050cc, the key of `play-20261202-150300`), 0 to make, 8 s.
- No run: not a change to frame time.

### Counters for the diagnostics run the two reports ask for

What changed (nothing that is drawn, and no page's placement):

- First touches by kind, every build (`um/residency.rs` `faulted`, called from the fault handler in `watch.rs`): a fault at a page the CPU is kept off is counted as a read or a write, apart for pages on the card and for watched pages, per pool. The new `page touches:` line stands beside the `page residency:` line, totals since the start. Only a page's first access faults: a page read first may be written after, and the other way round.
- The audit, `VICTORY_PAGE_AUDIT=1`, every build (`um/residency.rs` `sum`, `going_up`, `compare`, `reaching`): a page is summed in RAM as it goes up, and again from the card through the pool's window when the CPU first reaches it (`lazy::materialize`) or when it comes down unreached. A sum that differs is a write on the card. A write of ours through the window (`safecopy.rs`) takes the page out of the audit and is counted. The reads from the card are timed, pages of even index with plain loads and of odd index with streaming loads: this machine's rate for CPU reads of the card. With it on, a touch of a page on the card waits for a 64 KiB read from the card too, so touch waits are not to be compared with other runs.
- Scopes of the host's own passes, diagnostics build with `VICTORY_PORT_TIMES=1`: `port: clamp pass` (`indirect.rs`), `port: placed copy` with its full waits (`host/place.rs`), `port: joint` (`host.rs`, whose list is now closed through `rtstamps::close`).

Checked: `victory-gpu` 310 passed and the 11 known failed, `victory-hle` 156 passed and the 5 known failed, the card test passed; the diagnostics binary's `warm` had 0 pipelines to make (key c2eb9287206050cc).

The run: the diagnostics binary with `VICTORY_PORT_TIMES=1 VICTORY_PAGE_AUDIT=1`, the route of `play-20261202-150300`. It is not a frame-time comparison. What it should show, beside that run (4,790 pages up and 3,740 down at a CPU touch in 132 s; about 93 full waits, 172 clamp passes, 30 placed copies and 21 joints a frame):

- First touches of pages on the card: about as many as pages down at a CPU touch [inference]. No figure before for reads against writes; mostly writes would let such pages stay on the card under a write-combined view, mostly reads would not.
- The audit: no figure before. Pages reached by the CPU that the card changed near 0 would let pages of that pool have a copy in RAM and a copy on the card (`docs/RESEARCH-UNIFIED-MEMORY-STACK.md`, 6.C); a large share rules that out for the pool.
- CPU reads of the card: VKtory measured 20 MB/s on an RX 9070 XT; not measured here before.
- Scopes: a clamp pass at about 2.3 microseconds on the floor would be about 0.4 ms a frame for 172 [inference]; no figure before for placed copies and joints.

The run (`play-20261202-170019`, go at 16:02:26 UTC, the diagnostics binary of 2fa6df9 with both switches; 122 s, 25 windows): 29.3 fps, 34.4 ms a frame at 9,588 draws, the card busy 98.3 %, the host waiting for it 13.65 ms a frame. Not a frame-time comparison. From the go mark to the end:

| | Pool 7 | Pool 15 | Both |
|---|---|---|---|
| First touches of pages on the card: reads / writes | 5 / 806 | 2,252 / 843 | 2,257 / 1,649 |
| First touches of watched pages: reads / writes | 1,005 / 2,275 | 8,039 / 454 | 9,044 / 2,729 |
| Audit, pages on the card the CPU reached: held what they went up with / changed on the card | 688 / 0 | 1,290 / 8 | 1,978 / 8 |
| Audit, pages left out as written by us through the window | 0 | 3,396 | 3,396 |

- Pages: 5,555 up, 3,604 down at a CPU touch, none down cold or for room, 11.4 s moving. No page came down unreached, so the audit has nothing for such pages.
- First touches of pages on the card were 3,906 beside 3,604 pages down at a CPU touch: as expected.
- Reads against writes: pool 7's pages on the card are first written (806 of 811), pool 15's first read (2,252 of 3,095). The pages that bounce are mostly pool 15's, so a write-combined view on the card does not serve them.
- The audit: 8 of 1,986 pages the CPU reached had been changed on the card (0.4 %), all in pool 15. The card writes next to none of the pages that bounce, among those audited. Not audited: 3,396 pages of pool 15 that our own code wrote through the pool window while they were on the card; which code writes them was not read [inference: the copies of `safecopy.rs` into title memory whose view is off the CPU]. They are more than the pages audited in that pool, so the finding covers the smaller part of pool 15's pages that went up.
- CPU reads of the card on this machine: 27 MB/s with plain loads (63 MB read), 437 MB/s with streaming loads (61 MB read; 565 MB/s up to the go mark). The plain figure is near VKtory's 20 MB/s.
- The host's own passes, card time a frame (mean of 125 lines): clamp passes 0.57 ms in 169 (3.4 microseconds each, where 2.3 on the floor gave 0.4 expected), placed copies with their full waits 0.11 ms in 34, joints 0.02 ms in 22, alias copies 0.11 ms in 80, prelude transitions 0.06 ms in 73, the upscale 1.25 ms. Full waits were 95.7 a frame. A pair measures to the end of the scope's own work: what a full wait costs the work after it is not in these figures.
- With the audit on, the longest touch wait of a window was 12 to 46 ms (median 36), the longest settle 28 to 68 ms; no copy of a second and more.

What it decides:

- Fewer full waits of our own (`docs/RESEARCH-VICTORY-PERF.md`, F): the scopes hold 0.13 ms a frame for placed copies and joints together. Not worth building on this evidence.
- Pages by touch kind (the same report, E): for pool 7 only; pool 15's pages are read first, at 27 MB/s from the card.
- A copy in RAM and a copy on the card (`docs/RESEARCH-UNIFIED-MEMORY-STACK.md`, 6.C and 6.G): its condition held for 99.6 % of the audited pages. Open before it is built: what the 8 changed pages are, and who writes the 3,396 pages through the window (a copy on the card would have to be told of those writes).

### Who writes pages on the card through the window, and the 8 changed pages (read in source, no run)

- The writers of title memory through a pool window are DirectStorage's, and one fill of zeros:
  - `dstorage.rs` `into_bound`, when the destination's window is on the card: the decoded bytes go by `lazy::put`, which is `safecopy::copy` through the window. This is the path the run counted (3,396 pages).
  - `dstorage.rs` `into_pages`, when the destination's pages are on the card: `xmem::write_physical` copies into the window directly.
  - Both, when the window is not on the card: written in place through the window (`into_bound`, `PageWindow::bytes`).
  - `host.rs` `zero`: zeros for what a title copy's source could not give, at most two 4 KiB pages a call.
  So the 3,396 pages are DirectStorage requests landing in pages the card already reads [inference for the share: the run did not count by caller]. They are writes we make, at a known place and length: a copy on the card can be told of each.
- The audit of 2fa6df9 had a gap: it took a page out only in `safecopy::copy`. `write_physical` wrote pages on the card without telling it, and the in-place paths check "on the card" before they hold the pages, so a page that went up in between was written untold as well. A page written so shows as "changed on the card". The 8 changed pages can be these; the run cannot tell them from writes of the card [inference].
- Closed in the commit after: every write through a window tells the audit (`um::window_written`, called in `safecopy.rs`, `xmem::write_physical`, `PageWindow::bytes`, `dstorage.rs` `into_bound`), and the `page touches:` line names the first 16 changed pages by title address, each with whether a title buffer the card uses in place is there. With that, a page still found changed was written by the card. It needs a run with `VICTORY_PAGE_AUDIT=1` to show; none was made yet.

### The texture cache on the card, checked against the record before building it

`docs/RESEARCH-VICTORY-PERF.md` (4 C) puts a compute-shader detile and compare first, to take the byte work out of the passes over textures picked by index and so end the need for their allowance. The last normal run (`play-20261202-150300`, means of its last 26 frame lines) does not carry that:

| Per frame | Time |
|---|---|
| The pass, all of it (`pass_ms`) | 5.0 ms; 88 % of passes cut for time |
| Phase 1, the 48 KiB fingerprint of a slot looked at again | 0.77 ms |
| Phase 4, the whole source read and compared (`compare_source`) | 0.63 ms |
| Detile and hash at submission (`texture_ms`, 5.0 MB a frame) | 0.14 ms |
| Byte work a shader could take: the three above | 1.5 ms |
| Phases with no byte work: 0 setup 0.52, 5 `ahead::take` 0.20, 6 `readable` 0.83, 9 and 10 the placed texture and host copy 0.51 | 2.1 ms |
| Not in any phase (slot bookkeeping, locks) | about 1.4 ms |

- The detile itself is 0.14 ms a frame on the submitting thread, which works 4.3 ms and waits 14 ms a frame: moving it to the card gains nothing measurable.
- With all byte work on the card the pass would still take about 3.5 ms a frame of the recording threads [inference: the phases are independent], and 88 % of passes are cut for time today, so the allowance would still be needed and textures would still be late.
- The looks are nearly all for nothing: 41 a frame found the texture as it was, 0.24 found it changed. Slots are made due by ranges written under texture views (66 a frame).
- So the report's first candidate does not reach its target as written. What the figures point to instead: the pass does not belong on the threads that record the frame. First uploads of untouched placed textures already run on threads and a queue of their own (`texture/ahead.rs`); the looks need no list at all (`draw.rs`, the branch of `texture_slot_checked` that ends in `texture_slot_recheck`). Not designed yet, nothing built.

### Built: the passes over textures picked by index on a thread of their own

The design is `docs/DESIGN-TEXTURE-PASS.md`. What was built, and where it differs from the design:

- `crates/victory-gpu/src/texture/pass.rs`: the thread `texture pass`, woken once a frame by whoever first records into the frame (`draw.rs`, `State::bind` and `heap_buffers`, where the pass was called). It runs `State::heap_textures` with a host list of its own (four at most), closes it, and leaves it for the next submission.
- `host.rs` `send_late` takes the waiting lists and puts them ahead of the title's in the same submission: their steps run with the submission's, their preludes and lists go in the same `ExecuteCommandLists`. No call of its own. A list is reset by the thread once its submission has finished (`host::submissions`).
- `heap_textures` is no longer a method of the draw state. A pass of the thread takes nothing from the allowance and does not stop for it. It runs 4 ms at most (`OWN_PASS_MS`), so that what it uploaded goes with the next submission, and a pass cut for its time is followed by the next at once, eight in a row at most (the design had one pass a frame; with one, a backlog would have stayed).
- The once-a-frame guard per heap (`HostHeap::index_pass_frame`) is gone: the thread runs one pass at a time and passes a host heap once for each waking unless cut.
- The pass before a bake is as before: in its draw's list, with its budget, within the allowance.

Checked: `victory-gpu` 310 passed and the 11 known failed, `victory-hle` 156 passed and the 5 known failed, the card test passed. No test runs the thread or a submission that takes its lists: the first use is the run.

What the run should show, beside `play-20261202-150300` (33.2 ms a frame at 9,354 draws; the pass 5.0 ms a frame, 88 % cut for time; `written_to_shown` 1,483 ms on average, a tenth over 8 s; longest lock waits 4 to 38 ms):

- `texture_late written_to_shown`: mean far below 1,483 ms, toward the 25 ms of the control run without a bound.
- `picked_textures`: `pass_ms` is the thread's time now and may be above 5 ms; `cut_for_time` counts passes that ran their 4 ms, each followed by another.
- Frame time at its draws not above the run before; the host's wait for the card not below 14 ms a frame (a recording thread no longer does the pass) [inference].
- `longest_lock_wait_ms` not above the run before: the pass and the recording threads take the same locks.
- Seen: textures arrive and sharpen sooner; no new flicker.

The run (`play-20261202-191006`, go at 18:13:00 UTC, the release binary of bdde1c2, the settings of the run before; 136 s, 27 windows): 30.2 fps, 33.8 ms a frame at 9,539 draws; the card busy 97.8 %, the host waiting for it 13.8 ms a frame. Beside `play-20261202-150300`:

| | Before | This run |
|---|---|---|
| `written_to_shown`, the session's mean | 1,613 ms | 74 ms |
| the same, half / nine tenths / 99 in 100 under | 66 ms / 8 s / 16 s | 16 ms / 66 ms / 2 s |
| Frame at 8,000 / 9,000 / 10,000 draws, the whole run | 31.7 / 32.8 / 33.9 ms | 33.4 / 34.0 / 34.7 ms |
| the same, the walk (first half) | 29.9 / 31.3 / 32.6 ms | 29.7 / 31.1 / 32.4 ms |
| the same, the drive (second half) | 33.2 / 34.2 / 35.3 ms | 35.9 / 36.7 / 37.6 ms |
| Texture bytes brought up a frame, walk / drive | 4.4 / 5.7 MB | 5.1 / 14.0 MB |
| Preparing submissions a frame, walk / drive | 4.2 / 4.3 ms | 5.1 / 7.2 ms |
| The host's wait for the card a frame, walk / drive | 14.9 / 13.2 ms | 15.4 / 12.3 ms |
| The pass, a frame (now the thread's time), walk / drive | 4.8 / 5.3 ms | 6.2 / 13.6 ms |
| Looks that found the texture as it was, a frame, walk / drive | 65 / 17 | 191 / 383 |
| Longest lock waits of a window (mean of the four locks) | 4.0 / 7.5 / 2.1 / 10.2 ms | 4.3 / 5.5 / 1.7 / 7.5 ms |
| Longest touch wait of a window, mean | 34.2 ms | 34.5 ms |

- Textures: as expected, and more. The mean from a write to the screen fell from 1.6 s to 74 ms, and the tenth that took over 8 s is gone. The user, before the figures: "the best the game has felt".
- Frame time on the walk: the same (31.1 against 31.3 ms at 9,000 draws).
- Frame time on the drive: 2.5 ms a frame more at the same draws. The expectation "not above the run before" was wrong there. The drive streams: 2.5 times the texture bytes now go up a frame (they waited before), preparing a submission takes 2.9 ms more and the host waits 0.9 ms less for the card, so in those seconds the submitting thread holds the frame. What in the preparing grew is not in the figures: the detile and hash are 0.16 ms a frame (`texture_ms`), as before [inference: the uploads' other steps, or locks shared with the thread, which runs 13.6 ms of every frame there].
- Lock waits: not above the run before.
- The thread's passes are cut for their 4 ms 1.3 times a frame and followed at once; no pass was left out.
- Kept: textures on time for 2.5 ms a frame while driving. Open: what the 2.9 ms of preparing on the drive are (the diagnostics build splits the preparing).

### The diagnostics run for the drive's preparing, with the audit

`play-20261202-192011`, go at 18:25:21 UTC, the diagnostics binary of 54b416f with `VICTORY_PAGE_AUDIT=1`; 133 s, 27 windows, 29.7 fps, 33.9 ms a frame at 9,904 draws. Beside it the diagnostics run from before the thread (`play-20261202-170019`, which had the audit and `VICTORY_PORT_TIMES=1` on). Not a frame-time comparison. The first half of each is the walk, the second the drive.

The submitting thread's preparing, ms a frame (the line `preparing per frame, the submitting thread`):

| | Before, walk | Before, drive | Now, walk | Now, drive |
|---|---|---|---|---|
| Waiting for the submission lock | 0.93 | 1.04 | 1.18 | 1.20 |
| Waiting for flights | 0.69 | 0.67 | 0.77 | 0.81 |
| The heaps' records and what is swept | 0.56 | 0.50 | 0.66 | 0.64 |
| Asking the write watch | 0.10 | 0.11 | 0.42 | 0.22 |
| The lists' steps | 3.54 | 3.58 | 4.22 | 5.46 |
| of them the refreshes | 1.28 | 1.39 | 2.06 | 2.62 |
| Waiting for the heaps' records | 0.82 | 1.14 | 1.20 | 1.64 |
| Sending the lists | 0.60 | 0.78 | 0.48 | 0.70 |

- Where the drive's preparing grew: the lists' steps by 1.9 ms (the refreshes of title buffers 1.2 of it, the rest of the steps 0.7), the wait for the heaps' records by 0.5 ms.
- The refreshes copy the same bytes as before (`copy_mb` 0.12 a frame both times) in twice the time (`copy_ms` 2.6 against 1.3). So the time is not more work of the submitting thread: it waits, or runs slower, beside the thread [inference: the thread looks at 331 textures a frame on the drive where 14 were looked at, each a 48 KiB read of title memory through the kernel (`host::copy_mapped`), and takes the journal of the heaps' records shared 59 times a frame where it was 18; what the two threads wait for in common was not measured].
- Title textures in this run: 45 ms from the write to the screen on average, nine tenths under 66 ms.

What the two threads have in common, from counters both diagnostics logs already hold (no further run; means of each half, a frame):

| | Before, walk | Before, drive | Now, walk | Now, drive |
|---|---|---|---|---|
| Blocks of view memory made read-only (guards set) | 1.3 | 1.1 | 56.6 | 29.8 |
| Guard faults (a write to a guarded block) | 1.3 | 1.2 | 55.8 | 27.0 |
| Blocks opened by ourselves | 1.2 | 2.3 | 7.3 | 23.6 |
| View ranges answered block by block | 2.0 | 2.4 | 17.5 | 29.4 |
| Changing protections, all threads | 0.12 ms | 0.13 ms | 2.58 ms | 1.47 ms |
| Waiting for the guards, all threads | 0.12 ms | 1.32 ms | 0.65 ms | 4.53 ms |
| Waits for the guards' lock, all threads | 0.9 ms | 5.1 ms | 1.5 ms | 8.8 ms |
| Write-watch askings (`watches`) and their time | 4.5, 0.14 ms | 5.0, 0.21 ms | 20.0, 1.33 ms | 31.4, 1.30 ms |
| Refreshes, all threads (`refresh all_ms`) | 2.26 ms | 2.79 ms | 3.69 ms | 6.05 ms |
| of them moving bytes (`move_ms`), for the same bytes | 0.92 ms | 0.79 ms | 1.57 ms | 2.36 ms |
| Guards in the recording threads (`guards_ms`) | 0.09 ms | 0.16 ms | 1.28 ms | 1.24 ms |
| Texture uploads | 57 | 57 | 72 | 124 |

- It is the guards: the write protection of texture view memory. Twenty-five times as many blocks are made read-only a frame, and as many writes of the title fault on them and open them again.
- Why, read in source: every look takes the texture's fingerprint through `texture::fingerprint_blank`, which calls `inplace::follow_texture`, and that sets the guard again on a followed texture whose blocks are open (`watch::writes(start, end, true)`). A look used to come 14 to 95 times a frame; the thread makes 186 to 331. A texture the title writes all the time is guarded by each look and opened by the next write.
- A guard set or opened is a change of protection: it is taken under the guards' lock, which the submitting thread's refreshes and the recording threads wait for too (4.5 ms a frame of waiting on the drive, all threads), and the refreshes move the same bytes in three times the time.
- So the thread's looks are the cause, by way of the guards, and not by their reads. That the drive's 2.5 ms a frame go when the guards are set less often is [inference] until a run shows it.

### Built: a look leaves a broken guard open for a while

- What changed: `inplace::follow_texture`. A look (`found` false) that finds a followed texture's guard open sets it again only if no look set it before, or 8 frames have passed since one did; twice as many frames for each time in a row a write broke it, up to 256 (`GUARD_AGAIN`). A look that finds the guard whole starts the count again. A look that found the texture changed (`found` true, `draw.rs`) sets it at once, as before. A texture whose guard is open is still looked at by its fingerprint, as every texture is.
- Checked: `victory-gpu` 310 passed and the 11 known failed, `victory-hle` 156 passed and the 5 known failed, the card test passed.
- What the run should show, a normal run beside `play-20261202-191006` (the release build has no counters of the guards: they are the diagnostics build's):
  - The drive's frame at 9,000 draws back toward 34.2 ms from 36.7; the walk's stays at about 31.1.
  - Preparing a submission on the drive back toward 4.3 ms a frame from 7.2, `copy_ms` toward 1.5 from 2.5.
  - `written_to_shown` stays near 74 ms on average. Above it: textures the title writes without telling, which the guard told of at once, now wait for their next look.
  - Seen: as the last run, no texture later than there.

The run (`play-20261202-194149`, go at 18:44:56 UTC, the release binary of d5fcf1b; 118 s, 24 windows): 29.6 fps, 34.1 ms a frame at 9,742 draws, the card busy 98.0 %. Beside the run before it (`play-20261202-191006`, the thread without this change) and the run of `main` (`play-20261202-150300`):

| | `main` | The thread | With this change |
|---|---|---|---|
| Frame at 9,000 draws, the walk | 31.3 ms | 31.1 ms | 31.5 ms |
| Frame at 9,000 draws, the drive | 34.2 ms | 36.7 ms | 35.5 ms |
| Preparing submissions a frame, walk / drive | 4.2 / 4.3 ms | 5.1 / 7.2 ms | 5.8 / 7.1 ms |
| `copy_ms` a frame, walk / drive | 1.4 / 1.5 ms | 1.7 / 2.5 ms | 1.9 / 2.7 ms |
| The host's wait for the card a frame, walk / drive | 14.9 / 13.2 ms | 15.4 / 12.3 ms | 14.5 / 14.2 ms |
| Texture bytes brought up a frame, walk / drive | 4.4 / 5.7 MB | 5.1 / 14.0 MB | 7.6 / 14.6 MB |
| `written_to_shown`, the session's mean | 1,613 ms | 74 ms | 71 ms |
| Looks that found a change, a frame, on the drive | 0.2 | 1.9 | 4.1 |

- The expectation was wrong where it was exact: preparing a submission on the drive did not come back (7.1 ms against 7.2), nor did `copy_ms` (2.7 against 2.5).
- The drive's frame at 9,000 draws is 1.2 ms shorter than in the run before and 1.3 ms longer than on `main`; the windows of a drive lie 9 ms apart around their fit, so 1.2 ms from one run is not shown to be the change's.
- Textures are as on time as before (71 ms). More changes are found by looks (4.1 a frame against 1.9), as expected when fewer guards tell of them.
- Not known from this run: whether guards are set less often now. The release build does not count them. If they are and the preparing stayed, the guards are not what the preparing waits for, and the reading of the diagnostics run was wrong; if they are not, the change does not do what it says (a look that finds a change sets the guard at once, and so does the refresh of a texture read through a table). A diagnostics run of this build tells which.

The diagnostics run of the same build (`play-20261202-195019`, go at 18:52:17 UTC, the diagnostics binary of 4fde9af with `VICTORY_PAGE_AUDIT=1`; 121 s, 24 windows, 29.9 fps, 33.7 ms a frame at 9,653 draws), beside the diagnostics run of the thread without the change (`play-20261202-192011`), a frame:

| | Thread, walk | Thread, drive | With the change, walk | With the change, drive |
|---|---|---|---|---|
| Blocks of view memory made read-only | 56.6 | 29.8 | 2.1 | 8.9 |
| Guard faults | 55.8 | 27.0 | 1.8 | 6.1 |
| Changing protections, all threads | 2.58 ms | 1.47 ms | 0.13 ms | 0.56 ms |
| Blocks opened by ourselves | 7.3 | 23.6 | 4.8 | 25.9 |
| Waiting for the guards, all threads | 0.65 ms | 4.53 ms | 0.09 ms | 6.29 ms |
| Write-watch askings and their time | 20.0, 1.33 ms | 31.4, 1.30 ms | 7.2, 0.15 ms | 22.9, 1.10 ms |
| Preparing a submission | 5.87 ms | 7.08 ms | 4.68 ms | 7.21 ms |
| of it the lists' steps / their refreshes | 4.22 / 2.06 ms | 5.46 / 2.62 ms | 3.51 / 1.47 ms | 5.54 / 2.53 ms |
| Guards in the recording threads | 1.28 ms | 1.24 ms | 0.09 ms | 1.05 ms |
| Texture uploads | 72 | 124 | 71 | 138 |

- The change does what it says: guards are set 27 times less often on the walk and 3 times less on the drive, and the title's writes fault as much less.
- On the walk that is what the thread had cost: preparing is back from 5.9 to 4.7 ms a frame (4.5 before the thread), the refreshes from 2.1 to 1.5 ms.
- On the drive the preparing did not move, and neither did what goes with it: 26 blocks a frame opened by ourselves (2 before the thread), 6.3 ms a frame of all threads waiting for the guards. Those follow the uploads, which the drive has 2.4 times as many of as before the thread (138 a frame against 57), not the looks. So the reading of the first diagnostics run was half right: the looks' guards were the walk's cost and part of the drive's faults; the drive's preparing is the price of bringing up, when they are written, the textures that waited before [inference for the cause: the counters move with the uploads; which step of an upload opens the blocks and waits was not read].
- Kept. What is left of the drive's cost has its own figure now: blocks opened by ourselves and the wait for the guards at the uploads.

The audit, with every write through a window told (27a9c8f):

- From the go mark to the end: of 1,473 pages on the card the CPU reached, none was changed on the card. In the whole session: 1 of 2,799 (title address 0xfe6380000, no buffer the card uses in place there).
- 3,419 pages were left out as written by us through the window, all of pool 15 (DirectStorage).
- First touches of pages on the card, go to end: pool 7 2 reads and 802 writes, pool 15 1,651 reads and 612 writes: as in the first run.
- CPU reads of the card: 27 MB/s plain, 400 to 422 MB/s streamed.
- So the 8 changed pages of the first run were writes of ours it was not told of, and the card writes none of the pages that bounce, as far as one run shows. The condition for a copy in RAM and a copy on the card holds; the copy on the card has to be told of DirectStorage's writes.

### Built: a copy on the card beside a page's own memory (branch `um-replica`)

Design: `docs/DESIGN-UM-COPIES.md`. A page that goes to the card keeps its frame in RAM, where the CPU's views and the
pool window stay, and gets a second frame on the card that the GPU addresses show. Coming down points the GPU
addresses back and copies nothing. The copy is taken away before anyone writes the page: at the CPU's first touch, at
a write of ours through the pool window, and before a submission that may write the range on the card. Pages the card
wrote in the last 30 to 60 s, and pools that start on the card, move whole as before. `VICTORY_PAGE_COPIES=0` moves
all pages whole. Driver: `VK_MEMORY_ALIAS_REPLICA_BIT_RADV` in `patches/mesa.patch` (winsys only: the pipeline cache
key stayed `c2eb9287206050cc`, `warm` made nothing).

Checked offline: all builds; `victory-gpu` 310 passed, 11 failed, `victory-hle` 156 passed, 5 failed, the known sets;
both card tests pass. The new card test (`um::tests::pages_get_a_copy_on_the_card_and_lose_it`): 256 pages given a
copy in 3.1 ms, the pool window read during the copies at RAM speed (16 MiB in 6.0 ms), the card reads the copy and
not a write nobody declared, and the page's own frame once the copy is gone. The residency's part has no offline
test.

What the run should show, beside `play-20261202-194149` (`main`, 29.6 fps, 34.1 ms at 9,742 draws):

| Figure | `main` | Expected |
|---|---|---|
| `longest_touch_wait_ms`, mean of the 5 s windows | 27 to 35 | under 5 [inference]: only pages that move whole still wait |
| pages down at a CPU touch in two minutes | about 3,600, each copied down | about as many, none copied: most of the pages moved up are counted as given a copy |
| seconds moving in two minutes | 11 to 24 | about half [inference]: the copies up remain |
| frame time at 9,000 draws, walk / drive | 31.5 / 35.5 ms | not above |
| title textures late | 71 ms | the same |
| seen | | nothing stale: no wrong culling, no old geometry or buffers |

### The run of the copies, stage 1 (`play-20261202-203523`, go 19:38:38 UTC)

| Figure | `main` (`play-20261202-194149`) | This run | Expected |
|---|---|---|---|
| fps, frame time, draws | 29.6, 34.1 ms, 9,742 | 31.5, 32.2 ms, 8,733 | |
| frame time at 9,000 draws, walk / drive | 31.5 / 35.4 ms | 30.4 / 34.8 ms | not above: held |
| preparing a frame | 6.4 ms | 5.8 ms | |
| `longest_touch_wait_ms`, mean of the 5 s windows | 30.7 | 19.7 | under 5: wrong |
| windows of 5 s without a touch wait over 10 ms | 1 of 25 | 7 of 27 | |
| pages up in the two minutes; of them given a copy | about 5,500; none | 4,910; 4,357 | most: held |
| copies taken away at a CPU touch / at a write through the window / before a card write | | 1,619 / 3,693 / 0 | |
| seconds moving in the two minutes | 11 to 24 | 7.7 | about half: held |
| `written_to_shown` from the go mark | 32.5 ms | 41.0 ms | the same: 8.5 ms later, cause not known |

- The expectation for the touch waits was wrong. 553 pages still went up whole in the two minutes: pages the card
  writes. A touch of one of them on the move waits as long as before, and one such wait sets a window's longest. The
  count of waits is not logged; only the longest is.
- 3,693 of 4,357 copies were taken away by a write of ours through the pool window: DirectStorage fills pages that
  have a copy, and they get one again when the card reads them. It costs no wait, and the moving time fell all the
  same.
- No copy was taken away before a card write: no submission declared a write to a page that had a copy.
- Frame time at the same draws is 0.6 to 1.1 ms lower on both halves, which is within what the route moves
  [inference].

Next, stage 2 (built): a page the card writes that the CPU has come back to once stays in RAM
(`residency::tick`, with `STRIKES`). What its run should show: whole moves up fall toward none after the first
minute, `longest_touch_wait_ms` is 0 in most windows [inference], frame time at 9,000 draws not above 30.4 / 34.8 ms.
Not built: a CPU read that leaves the copy. With no wait at a touch it would only save copies up, and those cost
7.7 s of the residency thread in two minutes, not frame time.

### The run of the copies, stage 2 (`play-20261202-204700`, go 19:49:33 UTC)

| Figure | `main` (`play-20261202-194149`) | Stage 1 (`play-20261202-203523`) | This run | Expected |
|---|---|---|---|---|
| fps, frame time, draws | 29.6, 34.1 ms, 9,742 | 31.5, 32.2 ms, 8,733 | 30.1, 33.7 ms, 9,060 | |
| frame time at 9,000 draws, walk | 31.5 ms | 30.4 ms | 30.9 ms | not above 30.4: 0.5 above, within the route [inference] |
| frame time at 9,000 draws, drive | 35.4 ms | 34.8 ms | 36.8 ms | not above 34.8: wrong, 2.0 above |
| waiting for the card, a frame | | 13.2 ms | 14.6 ms | |
| preparing a frame | 6.4 ms | 5.8 ms | 5.9 ms | |
| `longest_touch_wait_ms`, mean of the 5 s windows | 30.7 | 19.7 | 3.4 | 0 in most windows: held |
| windows of 5 s without a touch wait over 10 ms | 1 of 25 | 7 of 27 | 22 of 25 | |
| pages up whole in the two minutes | about 5,500 | 553 | 64 | toward none: held |
| pages given a copy; copies taken away at a CPU touch / at a window write | | 4,357; 1,619 / 3,693 | 4,554; 1,073 / 3,509 | |
| seconds moving in the two minutes | 11 to 24 | 7.7 | 7.0 | |
| `written_to_shown` from the go mark | 32.5 ms | 41.0 ms | 44.8 ms | |

- The touch waits are gone from 22 of 25 windows; the three left (24, 25, 37 ms) are the 64 pages that still went up
  whole, first moves of pages the card writes.
- The drive's frame time is 2.0 ms above stage 1 and 1.4 ms above `main` at the same draws, outside what four runs
  before spread over (34.2 to 35.5 ms). The wait for the card rose with it (14.6 against 13.2 ms), preparing did not.
  What the rule changed in where memory is: pool 7 has 42 MB on the card at the end where it had 57. [inference] the
  card reads and writes those 15 MB in RAM now, over the bus, and the drive pays for it; one run does not tell that
  from the route.
- `written_to_shown` is 12 ms later than on `main` in both runs of the copies. Cause not known.

Kept, the user's decision: what the stage was built for improved (the longest touch wait, 19.7 to 3.4 ms; pages up
whole, 553 to 64). The drive's 36.8 ms is taken as the variance of one run and was not run again; it is the figure to
look at in the next run on this spot, whatever that run is for.

### Resolved records, sized on the floor before building (no game run)

`indirect::floor::floor_records` (new, with the chains a resolved record would leave). One list of 2,355 one-group
dispatches, a precise barrier after every one, best of 8 lists, two passes within 0.005 of each other, shader clock
2,804 to 2,835 MHz. Microseconds a dispatch, each chain four times in the shader:

| Chain | A dispatch | Above the barrier alone |
|---|---|---|
| The barrier alone | 0.425 | |
| Range, today: record, row of the records' table, data | 0.911 | +0.49 |
| Range, resolved: record, data | 0.717 | +0.29 |
| Range, the same loads independent | 0.443 | +0.02 |
| Slot, today: record, two probes of the places table, view, data | 0.897 | +0.47 |
| Slot, today, the probes at new lines of 256 MB every dispatch | 1.531 | +1.11 |
| Slot, resolved: record, view, data | 0.719 | +0.29 |
| Slot, the same loads independent | 0.581 | +0.16 |

- A resolved record saves a dispatch that waits 0.18 to 0.19 microseconds when the table lines it skips are in the
  card's cache, and 0.81 when the two probes miss. The four chains of a shader run beside each other: the saving is
  for a level of the chain, not for each chain.
- A frame has 560 to 830 dispatches behind a waiting barrier (sections 6 and 9): 0.1 to 0.15 ms a frame with the
  lines cached, 0.45 to 0.67 ms if every probe misses. A title dispatch behind a waiting barrier takes 11.5 to
  13 microseconds; the level a resolved record removes is 2 to 7 % of it.
- Draws are not sized by this: dispatches and draws that do not wait overlap, and the floor shows no cost of a chain
  for them (section 6).
- Against it: one to two weeks, every pipeline translated again, and a stale resolved record shows the wrong
  texture.

Not built. At most 0.67 ms of a 33 ms frame, for the dispatches, does not carry that work and risk [inference for the
judgment; the figures are measured]. The stand-ins read zeroed tables; the title's shaders were not timed.

### Mesh draws as state-template executions, tried on the floor (no game run)

`indirect::floor::floor_mesh`, new rows: a pipeline with five root constants, set by a call before every draw (as
`bind` does today) or carried in each record of an `ExecuteIndirect` whose signature has a constant argument (a state
template; vkd3d-proton sends it through device-generated commands). 2,355 draws of one group and one small triangle,
best of 8 lists, clocks held (2,805 to 2,832 MHz). Microseconds a draw:

| Row | A draw |
|---|---|
| Constants set, then a direct `DispatchMesh` | 0.016 |
| Constants set, then an indirect execution of one record (today) | 0.195 |
| State template, executions of 1 record | 0.597 |
| State template, executions of 4 records | 0.169 |
| State template, executions of 16 records | 0.069 |
| State template, executions of 64 records | 0.047 |

- An execution with a state template costs about 0.55 microseconds by itself and about 0.04 for each record. It
  beats today's execution from about 3.5 records on.
- The game's runs are shorter. Of 9,306 indirect executions a frame on the drive (`play-20261202-204700`), 5,175
  follow one of the same pipeline with only the binding or the constants changed, and 4,131 start a run for another
  reason (another pipeline 2,249, kept alone 1,401, after a title call that records 411, others 70): 2.25 executions
  a run on average. At that length a template costs 0.29 microseconds a draw against 0.195.
- How the lengths are spread is not logged. The most it could give, if all 5,175 sat in runs of 16 and more:
  0.62 ms a frame [inference from the two figures above]. The research's 1.5 ms left the execution's own cost out.

Not built: the research's rule was to stop if the template does not beat the indirect row, and at the game's run
length it does not. What would open it again: a count of runs by length that shows most joinable executions in runs
of 8 and more.

### Does a compute queue run beside the direct queue on this card (floor, no game run)

`indirect::floor::floor_queues`, new. The same 40 lists of 2,355 dispatches, a precise barrier after each, sent to the
direct queue, to a host queue of the compute kind, or one copy to each at once. Wall time of the CPU from the first
list sent to the last fence, best of 8, in ms:

| The chain | Direct queue alone | Compute queue alone | One on each at once | Both on the direct queue |
|---|---|---|---|---|
| A dispatch and a barrier | 39.3 | 50.3 | 47.4 | 78.5 |
| Four slot chains with probes at new lines, and a barrier | 144.7 | 156.0 | 144.8 | 289.3 |

- The two queues overlap in full: both chains at once take as long as the longer one alone, where one queue takes
  them in a row. A chain of small pieces that wait for each other leaves the card free for a second such chain.
- This is the premise of the plan's last item (the title's compute queues on a host compute queue, research 4.B),
  and it holds on the floor. What the floor does not show: how much of the 2.7 ms a frame of the title's compute
  queues the draws wait for anyway (the title's fences between the queues), and the cost of a hand-over.
- The compute queue alone is 7 to 28 % slower than the direct queue alone. Not looked into.

### The title's compute queues on a host compute queue: what is known before a design

Read in source (`queue/behind.rs`, `host.rs`), no run:

- Every part of the path to the card assumes one host queue: all host lists are of the direct kind, one fence and
  one lock order the submissions, landings come in that order, texture states are swapped at a submission's prelude,
  placed writes are taken in submission order, and the swap chain and the present use the same queue.
- The title's fences are values on the CPU. A wait of one title queue for another's signal is met when the card has
  finished the flights before the signal, not when they were sent.
- The title has four compute queues and a direct one. The compute queues take 2.7 ms of the card a frame in about
  1,140 dispatches and about 15 runs (run Q, section 9).
- Not counted until now: how often the title's direct queue waits for a compute queue's signal and the other way
  round. If the direct queue waits for every compute run before its next draws, a host compute queue overlaps
  nothing. The `sender` line now has `waits` (a frame: a direct queue for a compute queue's signal, a compute queue
  for a direct queue's, a queue for one of its own kind, for a fence no queue signalled) and `waits_unmet` (the first
  two, not met when asked). They cost nothing and are in every run from here on.

The design waits for those counts from the next run, whatever that run is for: with them the 2.7 ms either stands
as the bound or shrinks to the part the title lets run beside its draws.

### The run of `main` with the copies, a second time (`play-20261202-211919`, go 20:21:08 UTC)

The same build as stage 2 but for the `waits` counts. Run for those counts and for the drive's figure.

| Figure | `main` before (`-194149`) | Stage 1 (`-203523`) | Stage 2 (`-204700`) | This run |
|---|---|---|---|---|
| fps, frame time, draws | 29.6, 34.1 ms, 9,742 | 31.5, 32.2 ms, 8,733 | 30.1, 33.7 ms, 9,060 | 29.9, 33.6 ms, 9,638 |
| frame time at 9,000 draws, walk / drive | 31.5 / 35.4 ms | 30.4 / 34.8 ms | 30.9 / 36.8 ms | 31.4 / 34.8 ms |
| preparing a frame | 6.4 ms | 5.8 ms | 5.9 ms | 5.8 ms |
| `longest_touch_wait_ms`, mean of the 5 s windows | 30.7 | 19.7 | 3.4 | 14.0 |
| windows of 5 s without a touch wait over 10 ms | 1 of 25 | 7 of 27 | 22 of 25 | 10 of 24 |
| pages up whole in the two minutes | about 5,500 | 553 | 64 | 98 |
| seconds moving in the two minutes | 11 to 24 | 7.7 | 7.0 | 7.8 |
| `written_to_shown` from the go mark | 32.5 ms | 41.0 ms | 44.8 ms | 67.6 ms |

- The drive's 36.8 ms of stage 2 did not come back: 34.8 ms, as stage 1. It was the variance of one run.
- The touch waits vary as much between two runs of one build: 3.4 and 14.0 ms, no wait in 22 of 25 windows and in
  10 of 24, with 64 and 98 pages up whole. Both are below `main` before (30.7 ms, 1 of 25). What the copies give for
  the touch waits is between a half and nine tenths, not the nine tenths of the stage 2 run alone.
- `written_to_shown` rose over the three runs with copies: 41.0, 44.8, 67.6 ms against 32.5. Its half and nine
  tenths stayed in the same classes in the first run; the later ones were not looked at by class. Cause not known;
  it is the next thing to read.
- The title's queues never wait for a fence (`waits` 0 in all 122 lines of 5 s): the title does not use the queue's
  wait at all. What order it keeps between its queues it keeps on its own threads, with fence events. The count
  that bounds a host compute queue is therefore the events asked of fences that a compute queue signals, and how
  many are not met when asked: the `sender` line now has `events` (a frame: asked of a fence a compute queue
  signalled last, there already and not; of another fence, there already and not). Not measured yet.

### `written_to_shown` did not rise with the copies (read from the four logs, no run)

The `texture_late` lines count since the start. Taken per 5 s interval from the go mark, the mean of
`written_to_shown` is 4 to 20 ms in most intervals of every run, with a few intervals of 60 to 220 ms on the drive in
each. The rise reported above came from one line: the last of `play-20261202-203523` (2,228 slots at 1,276 ms) and of
`play-20261202-211919` (4,731 slots at 1,723 ms), both taken after the game went to its menu (the frame line there
reads 100 fps), where slots that had waited for seconds are shown at once.

| Run | From the go mark, all lines | The last line left out | Intervals over 50 ms |
|---|---|---|---|
| `main` before the copies (`-194149`) | 32.5 ms | 33.0 ms | 112, 146, 87, 60 |
| Stage 1 (`-203523`) | 41.0 ms | 26.4 ms | 83, 219 |
| Stage 2 (`-204700`) | 44.8 ms | 45.9 ms | 57, 174, 102, 107, 176 |
| The run after (`-211919`) | 67.6 ms | 23.5 ms | 88, 97 |

- With the menu's line left out the four runs read 33.0, 26.4, 45.9 and 23.5 ms: no rise, and a spread of a factor
  of two between runs of one build, set by how many of the drive's intervals have a burst.
- The pass itself is the same in all four: 8.3 to 9.4 ms of pass time a frame, 1.2 to 1.4 passes cut for time, none
  left out.
- Not read: what a burst is (which slots wait 100 ms and more on the drive, in every run).

The 71 ms given for `main` before was the session's mean with the loading in it; from the go mark it was 32.5 ms.

### How the title orders its queues (run `play-20261202-212949`, and read in source)

- `events` read 0 in all 217 lines of 5 s, as `waits` did the run before: the title asks neither a queue to wait
  nor a fence for an event. Two sessions went to counters of calls the title does not make.
- Read in source after that (`list.rs`, `wait_for` and `value_written`): the title orders its queues on the card.
  A list holds waits for a memory value, and lists write values at the bottom of the pipe; the source names one
  chain (the compute list that builds the depth pyramid waits for a value, and the meshlet culling of the same frame
  reads that pyramid). The log has the first 12 such waits of every run. The line cuts a list at a wait and sends
  the part behind it when the value is in memory or the flight that writes it is in the air (`behind.rs`
  `Job::Value`, `host::late_met`).
- So a value wait is met today as soon as the writing flight is sent, because one queue runs flights in the order
  sent. On two host queues it would have to become a wait of one queue for the other on the card.
- The `sender` line now has `values` (a frame): waits recorded in direct lists for a value a direct list wrote
  last, a compute list, no list known; the same three for waits in compute lists; values written by direct lists
  and by compute lists. A wait in a direct list for a compute list's value is work the draws stand behind. Not
  measured yet; it is in every run from here on.

### The title's queues take turns: the `values` count (run `play-20261202-213857`, no route)

263 lines of 5 s in play (37.8 submissions a frame). A frame:

| | A frame | Least and most of a line |
|---|---|---|
| Waits in compute lists for a value a direct list wrote last | 13.15 | 10.35 to 15.58 |
| Waits in compute lists for a value a compute list wrote last | 1.00 | 0.74 to 1.04 |
| Waits in direct lists for a value a compute list wrote last | 12.15 | 9.53 to 14.54 |
| Waits in direct lists for a value no list wrote | 1.00 | 0.96 to 1.06 |
| Waits in direct lists for a value a direct list wrote last | 0 | |
| Values written by compute lists | 13.15 | 10.35 to 15.58 |
| Values written by direct lists | 68.07 | 52.13 to 72.69 |

- The queues take turns about 13 times a frame. Compute lists write 13 values a frame and the direct queue stands
  at 12 waits for a value a compute list wrote; compute lists stand at 13 waits for a value of the direct queue.
  Nearly every compute run is started by the direct queue and waited for by it in the same frame.
- A host compute queue could then overlap only what the direct queue records between the write that starts a
  compute run and its own wait for that run. That stretch is not measured. The bound is no longer the compute
  queues' 2.7 ms a frame but the smaller of it and those stretches.
- Who wrote a value last is taken at recording, by address; lists are recorded on several threads, so a single
  pairing may be wrong. The counts by kind of list do not depend on it: 13 waits in compute lists, 13 in direct
  lists, 13 writes by compute lists.

Not built, and off the list of things to do: weeks of work on every part of the submit path, for a part of 2.7 ms
that the title's own order mostly rules out [inference for the judgment]. What would open it again: a count that
shows the direct queue recording a large share of its draws between starting a compute run and waiting for it.

### The drive's uploads: what was read, and a texture is no longer uploaded ahead of its stream (branch `stream-uploads`)

Read in source and in the logs already there, for the row "which step of an upload opens the blocks and waits":

- The blocks "opened by ourselves" are not a step of an upload. They are the end of a DirectStorage request
  (`watch::stream_completed` to `watch::writing`): the request's bytes land in memory whose blocks are guarded,
  that is, in a texture that was uploaded and followed before its bytes arrived.
- An upload by the pass is always of the whole texture: every level from the view's first is read, hashed,
  detiled and copied (`draw.rs` `heap_textures` lets the staging buffer go after each upload, `texture::unstage`,
  and with it what was known of each level).
- The pass comes within a frame of a slot's write since it has its own thread. On the drive 87 slots a frame have
  content written under them, as before the thread (82); but 77 of them had been uploaded before the write, where
  29 had (`written_uploaded_again`, `play-20261202-211919` and `play-20261202-150300`). On the walk 52 of 55, where
  42 of 54. So on the drive about 48 textures a frame are uploaded from what their memory held before the stream
  filled it, and again with their bytes [inference: the count is of slots, and the title's own rewrites are in it
  on both sides].
- That is the bytes too: 10.6 MB a frame brought up on the drive against 5.7 before the thread.
- The byte work on the submitting thread is small (`texture_ms` 0.23 ms a frame on the drive); what an upload
  costs there is its prelude (barriers, a copy for every level) and, at the stream's end, the guards.

What changed: the title's streaming tells of a request when the title asks for it (`dstorage.rs`
`enqueue_request` to `watch::stream_expected`, for the destination or the places its pages are shown at), and the
pass leaves a slot for later while a request is on its way to the texture's memory (`watch::streaming`,
`draw.rs`). The request's end makes the slot due at once, as before. A request that never ends (cancelled) stops
counting after 2 s. Until now such a slot showed, for a few frames, whatever its memory held before: zeros or
another texture's bytes.

Checked: all builds; `victory-gpu` 311 passed and the 11 known failed (one new test), `victory-hle` 156 passed
and the 5 known failed.

What the run should show, beside `play-20261202-211919` (walk / drive):

| Figure | That run | Expected |
|---|---|---|
| `left_for_stream`, slots a frame (new) | | tens on the drive; near 0 means the title writes the slot before it asks for the bytes, and the change is taken out |
| `written_uploaded_again`, slots a frame | 51.5 / 77.7 | the drive toward 30 to 40 |
| `texture_mb`, a frame | 3.9 / 10.6 | the drive toward 6 to 7 |
| preparing a frame | 5.0 / 6.2 ms | the drive toward 5 [inference] |
| frame time at 9,000 draws | 31.4 / 34.8 ms | not above |
| `written_to_shown` from the go mark, menu lines left out | 23.5 ms (23.5 to 45.9 over four runs) | in that range; a slot left for a stream counts with those that waited for their memory (`after_memory`) |
| seen | | no texture stays blurred or empty longer than before; fewer flashes of a wrong texture |

### The run of `stream-uploads` (`play-20261202-215841`, go 21:00:23 UTC): taken out

30.5 fps, 33.2 ms a frame at 9,592 draws. Beside `play-20261202-211919`, walk / drive:

| Figure | That run | This run | Expected |
|---|---|---|---|
| `left_for_stream`, slots a frame | | 7.6 / 13.0 | tens on the drive: at the low end |
| `written_uploaded_again`, slots a frame | 51.5 / 77.7 | 46.1 / 65.0 | the drive toward 30 to 40: wrong |
| slots with content written under them, a frame | 55.0 / 86.6 | 49.4 / 75.6 | |
| `texture_mb`, a frame | 4.1 / 10.7 | 4.0 / 9.5 | the drive toward 6 to 7: wrong |
| preparing a frame | 5.1 / 6.4 ms | 4.7 / 6.5 ms | the drive toward 5: wrong, it did not move |
| frame time at 9,000 draws | 31.4 / 34.8 ms | 30.2 / 34.9 ms | not above: held, and not below on the drive |
| `written_to_shown` from the go mark | 23.5 ms (intervals over 50 ms: 88, 97) | 37.5 ms (122, 66, 235) | in 23.5 to 45.9: held |

- The change did what it says for 13 slots a frame on the drive, and that is all there was for it: 12 fewer
  slots uploaded again and 1.2 MB a frame less, of 78 and 10.7. The preparing and the frame did not move.
- So the expectation was wrong in its size. Most slots uploaded before a write are not waiting for a request the
  title has asked for when the pass looks. What they are was not read: slots the title writes before it asks for
  the bytes, or textures it rewrites itself (the walk has 46 to 52 a frame without streaming) [inference].
- Taken out, as nothing of the frame got better; the diff is `docs/tried/stream-uploads.patch`. What it has for
  it apart from frame time: for those 13 slots a frame nothing is shown of what their memory held before. That was
  not looked at on the screen.
- The drive's preparing (6.4 ms a frame against 4.3 before the texture thread) is where it was. What is known of
  it now: it is not the bytes (`texture_ms` 0.2 ms), and not uploads ahead of a stream.

### The bursts of late textures on the drive: read from the logs, and a trial by a setting (branch `texture-bursts`)

Read in `play-20261202-215841` (the lines every 5 s) and in source, no run:

- A burst is a wave of host copies let go. The card's memory in use by us climbs through the run: 74.5 % of the
  budget at the go mark (13,145 of 17,640 MB), 81.6 % at the end of the walk, 86.3 to 86.7 % in the last 20 s of the
  drive (15,240 to 15,311 of 17,664 MB). From 80 % on, host copies of textures idle for 4 s are let go
  (`host::vram_keep_at`), from 86 % those idle for 2 s, and at 86 % no new texture is made (`resource::room`).
  The three intervals of 5 s with `written_to_shown` over 50 ms (122, 66, 235 ms) are the ones in which copies
  went: 1,344 MB (15,352 copies) in the 10 s around 21:01:24, 3,137 MB (33,861 copies) in the 10 s around 21:02:15.
  What is let go and comes into view again is made and uploaded again; what is new waits for the room.
- "A texture already on the card is brought up to date although the card has no room for new ones" is logged for
  every 500th such upload: 70 times in the minute of 21:01 and 118 in 21:02, in every run of the day about as often.
- The texture pool holds 7,808 MB at the end. The rest of the 15.2 GB: title memory on the card 3,301 MB, the
  render targets and other copies about 4 GB.
- Of the title memory on the card, 2,909 MB are the two write-combined pools (1 and 5), all of them on the card,
  of which the card read 492 MB lately (`page residency:` line, pools `1w:2199/243/0/2199 5w:710/250/0/710`). With
  pools 7 and 15 the card read about 1,150 MB of title memory lately and holds 3,137 MB of it.
- Nothing takes title memory off the card for the textures: `down cold` and `down for room` read 0 in every run.
  The residency moves pages down for room only when the title's share is over its room (8,176 MB here, never
  reached) or the card has under its low mark free; the textures stop at their line long before that.
- The pass's thread is not the limit: it empties its queue in about three passes a frame.

The trial, by a setting that exists (`VICTORY_TITLE_VRAM_MB=1536`, the card's room for title memory; no code
changed): the residency then moves the coldest 1.6 GB of title memory down, the textures get that much of the
card, and what the card reads of title memory still fits.

What the run should show, beside `play-20261202-215841` (walk / drive):

| Figure | That run | Expected |
|---|---|---|
| `page residency:` on the card, and `down for room` | 3,137 MB; 0 pages | about 1,536 MB; about 25,000 pages, most before the go mark |
| card memory in use by us at the end of the drive | 86.7 % of the budget | about 78 % [inference: 1.6 GB less at the same textures] |
| host copies let go for room or age, go mark to end | 6.9 GB, 76,780 copies | a small part of it |
| "although the card has no room" lines on the drive | 188 | none or few |
| `written_to_shown` from the go mark; intervals over 50 ms | 37.5 ms; 122, 66, 235 | under 20 ms; none over 100 [inference] |
| `texture_mb` a frame | 4.0 / 9.5 | the drive lower: fewer copies made again |
| frame time at 9,000 draws | 30.2 / 34.9 ms | not above by more than the 1 ms the route moves; the risk is the card reading title memory in RAM (0.7 to 2.6 ms for all of it, section 9) |
| `pages wait for room` | 0 | may be above 0: the warm 1,150 MB have to fit |
| `longest_touch_wait_ms` | 3.4 to 14.0 | higher before the go mark (pages of the two pools move down whole), not after |

### The trial with `VICTORY_TITLE_VRAM_MB=1536` (`play-20261202-221522`, go 21:20:39 UTC): failed, nothing kept

25.2 fps, 39.9 ms a frame at 10,021 draws. Beside `play-20261202-215841`, walk / drive:

| Figure | That run | This run | Expected |
|---|---|---|---|
| title memory on the card | 3,112 to 3,139 MB | 711 MB (pool 1, 2,199 MB, all in RAM from the start) | about 1,536: wrong |
| `down for room` | 0 | 0 | about 25,000 pages: wrong, the pool never went up |
| frame time at 9,000 draws | 30.2 / 34.9 ms | 37.2 / 40.9 ms | not above by more than 1 ms: wrong by 6 to 7 ms |
| the host's wait for the card a frame | 14.9 / 14.4 ms | 21.3 / 20.2 ms | |
| card memory in use by us: go mark / middle / end | 76.6 / 82.7 / 87.0 % | 69.5 / 84.5 / 88.3 % | about 78 % at the end: wrong |
| the texture pool at the end | 7,808 MB | 10,368 MB | |
| host copies let go, go mark to end | 8,644 MB, 95,076 copies | 7,360 MB, 77,757 copies | a small part: wrong |
| "although the card has no room" lines | 188 | 81 | none or few: wrong |
| `written_to_shown`; intervals over 50 ms | 37.5 ms; 122, 66, 235 | 42.0 ms; 162, 174, 94 | under 20 ms, none over 100: wrong |
| `texture_mb` a frame | 4.0 / 9.5 | 5.6 / 13.5 | the drive lower: wrong |
| `longest_touch_wait_ms`, mean | 11.5 / 13.3 | 0 / 0 | |

- The textures took the 2.5 GB and were at the line again before the drive's end: the pool grew to 10.4 GB where
  it had 7.8. The route asks for more texture copies than any room this card can give them; room moves the first
  wave by a minute and takes away none.
- Title memory in RAM is far dearer than the record had it (0.7 to 2.6 ms for all of it, section 9). With pool 1
  in RAM the card waits 6 ms a frame more, and of that pool the card reads about 230 MB. What the card reads of
  title memory wants to be on the card.
- With the smaller room pool 1 never went up: nothing moved in the run, and no touch waited.
- Nothing kept. No code was changed for the trial.

What this leaves for the bursts [inference, not built]: they are the price of the rule for letting copies go
(`host::vram_keep_at`), not of too little room. From 80 % of the budget on it lets go what was idle for 4 s, up to
192 MB a look, down to 76 %; from 86 % what was idle for 2 s, up to 384 MB, down to 78 %. A drive holds the card
between 80 and 87 % all the time, so copies go by the gigabyte while 1 GB of the room before the line is still
free, and what comes back into view is made again. How much of what goes is made again is not counted in a normal
run (`VICTORY_TEXTURE_LEDGER=1` classifies it).

## 11. Upstream, second round (branch `upstream-1202`)

Upstream `origin/main` went from d044248 to 32b136e: 30 commits besides merges. Each was tested alone against
`main` (`git merge-tree`); the user chose the groups.

- Taken, cherry-picked with `-x`:
  - 4c6afc9: copies inside texture blocks go for room by what the textures hold, so after 4 s idle up to 86 % of
    the budget and not after 2 s. Upstream counted 201,938 copies let go and 18.4 GB uploaded again in 500 s
    before it. It is the churn of issue 2 (the bursts of late textures on the drive).
  - 114a947: a texture without a write watch that a look found the same goes on to the later looks (12, 40, 120,
    400 frames) and is not looked at every frame.
  - cca86c9: phone-camera photos are copied back into title memory (they were saved black).
  - e5a0032: the light of particles and dust indoors is bounded (`VICTORY_AMBIENT_ALPHA`, on at 1; 0 for the
    title's own output).
  - Build and setup: 1d516e2, e22bc5c, 690bd64, 57cbfec.
  - Input: d17b044 (`VICTORY_ONE_PAD` on by default, as documented), c72bcdd (the mouse capture locks again on a
    click).
  - 25b1a09: `VICTORY_SKIP_INTRO=1` skips the intro movie only.
  - `run.conf.default` does not exist here (`run.conf.example` does); its hunks were left out.
- Chosen and not taken: 1ddfa86 (no `unshare -rnm` under Proton, for a pad's group access). This PC runs under
  Proton, so it would start the game outside its user, network and mount namespaces from now on; the pad works
  here as it is. Left for the user to decide with that said.
- Skipped: 9d72949 (`VICTORY_LATE_FENCE`: for queue waits on fences, of which this title makes none, section 10),
  89e407f (run.sh for 16 GiB hosts), 8e8d4b6 and ff57de2 (they tune `pull.rs`, upstream's copies for CPU reads of
  the card, which is not here: a page with a copy is read in RAM), the menu, the RAGE 9 switches and frame
  generation (857f21f, 95966c7, 2a63573, 5dbbc7d, 42e1946, d39f660, ed52726, 35573d7, 066b5e1: they build on what
  was skipped in the first round), README-only commits (dc9eca8, 281cc26, 4f1078e, 94c6f70, 32b136e).

Checked: all builds; `victory-gpu` 314 passed and the 11 known failed (three new tests), `victory-hle` 157 passed
and 5 failed (three in `gameinput`, `net`, `xgamesave`: the known count), the card test passed.

What the run should show, beside `play-20261202-215841` (which had the wait for a stream in it, since taken out)
and `play-20261202-211919`, walk / drive:

| Figure | Those runs | Expected |
|---|---|---|
| host copies let go for room or age, go mark to end | 8,644 MB, 95,076 copies (`-215841`) | clearly less [inference: by upstream's account most went at 2 s where 4 s was meant] |
| `written_to_shown` from the go mark; intervals over 50 ms | 37.5 ms; 122, 66, 235 | fewer and lower intervals |
| `texture_mb` a frame | 4.0 / 9.5 to 10.7 | the drive lower |
| `looks_same` a frame | 161 to 186 / 333 to 338 | lower if the looked-at textures have no watch; not known for memory with a page copy |
| pass time a frame | 4.7 to 5.5 / 11.1 to 11.6 ms | not above |
| frame time at 9,000 draws | 30.2 to 31.4 / 34.8 to 34.9 ms | not above |
| seen | | smoke and dust indoors no longer pale; nothing else changed |

### The run of `upstream-1202` (`play-20261202-223930`, go 21:42:24 UTC)

29.3 fps, 34.5 ms a frame at 9,840 draws. Beside `play-20261202-211919` (`main` before the picks) and
`play-20261202-215841`, walk / drive:

| Figure | `-211919` | `-215841` | This run | Expected |
|---|---|---|---|---|
| frame time at 9,000 draws | 31.4 / 34.8 ms | 30.2 / 34.9 ms | 31.6 / 34.7 ms | not above: held |
| host copies let go, go mark to end | 8,836 MB, 96,639 copies | 8,644 MB, 95,076 | 8,903 MB, 97,784 | clearly less: wrong |
| `written_to_shown`; intervals over 50 ms | 23.5 ms; 88, 97 | 37.5 ms; 122, 66, 235 | 35.3 ms; 179, 56, 295 | fewer and lower: wrong |
| `texture_mb` a frame | 4.1 / 10.7 | 4.0 / 9.5 | 4.4 / 11.6 | the drive lower: wrong |
| `looks_same` a frame | 186 / 333 | 161 / 338 | 176 / 310 | lower: within what runs differ by |
| pass time a frame | 5.5 / 11.1 ms | 4.7 / 11.6 ms | 5.2 / 11.6 ms | not above: held |
| preparing a frame | 5.1 / 6.4 ms | 4.7 / 6.5 ms | 5.2 / 7.2 ms | the drive has read 6.2 to 7.2 over the day's runs |
| card memory in use at the end | 88.7 % | 87.0 % | 85.1 % | |

- Nothing of the frame or of the textures moved. The two picks meant for it (4c6afc9, 114a947) do nothing that
  this route shows: as many copies go as before, in the same waves.
- Why 4c6afc9 does not bite here was not read. It changes only the copies that go for room inside blocks that
  stay, while more textures are admitted and the blocks have free space; the waves here may go the other ways
  (blocks emptied to give back to the card, or with admissions closed) [inference]. Issue 2 stays open, with this
  noted on it.
- Kept all the same, the user's to overrule: they are upstream's, they cost nothing here, upstream measured both
  in other scenes, and having them keeps later picks from conflicting. The fixes (photos, indoor light, build,
  input, intro) do not depend on the run.

## 12. Upstream's features for the player (branch `upstream-qol`)

Upstream `origin/main` stands at 842767a. Of what `main` does not have, everything that is for the player rather
than for the frame is taken: 65 commits cherry-picked with `-x`, one ported by hand. Nothing of it is a change
built for frame rate, and every feature but the menu is off until asked for.

- Taken, cherry-picked with `-x`:
  - Frame generation: b76f277 (`VICTORY_FIDELITYFX_FRAMEGEN=1`, on the frames FSR 4 upscales), ed52726 (with the
    interface plane and black bars), 35573d7, 3557506 (`VICTORY_FIDELITYFX_FRAMEGEN_DEBUG`), f35459c
    (`VICTORY_FIDELITYFX_FRAMEGEN_DIRECT=1`, without AMD's proxy swap chain), 6b61e3b (lsfg-vk on request).
    `./setup.sh fsr4` fetches `amd_fidelityfx_framegeneration_dx12.dll`; it is in `deps/fsr4` here.
  - Keyboard and mouse (PR 254): bfe9522, 688cd29, 143b6e5, 7475f04, d4b72f3, f4cb8d9, 597062e, 9ac7298.
  - Sony controllers: cdcad0a and dbf3acb (`VICTORY_DUALSENSE=1`: light bar, adaptive triggers, haptics), 0ca2252
    (`VICTORY_DUALSHOCK=1`), dfd0984, f9b5585, 81d593f (`VICTORY_RUMBLE_GAIN`, `VICTORY_DUALSENSE_RUMBLE=0`).
  - The menu on `F1`, on by default (`VICTORY_MENU=0`): 0887f3b, 1050cf7, c87bd8c, 5131cad, 3458ea8, b9e6e55,
    cf66189, 365975e, 3d7ab98, 42a9205, 857f21f, 5dbbc7d, 42e1946, d39f660, 6ea6c73, fd39122; the presets
    20da339, eb1a5da, 95a1dc1. Its rows come from `run.conf.default`, which is new here; it edits `run.conf`.
  - Picture: e949bdb and 3f7cddd (`VICTORY_UI_PLANE=3840x2160`), 953e0bb (a split interface plane at
    `VICTORY_OUTPUT=1920x1080` without FSR, on by default there), de3193a (`VICTORY_FSR_HOST=1`), 216406a and
    6d11ce7 (`VICTORY_PILLARBOX=1`), the glass switches 0cdc0d0, c8a311f, 3a05601.
  - Detail: df5e808 (`VICTORY_LOD_SCALE`, `VICTORY_SMALL_CULL`, `VICTORY_VEHICLE_LOD_BIAS`), 95966c7 and 2a63573
    (13 engine switches for shadows, volumetrics, foliage and world distance).
  - Starting and running: 95d5e24 (the game's own preparation on two thirds of the processors), 8bd1f02 (no sync
    for each prepared pipeline, `VICTORY_WARM_JOBS`), 72e5d49 (the frame clock follows the title's interval when
    `VICTORY_FRAME_INTERVAL_MS` is not set), 1a8a37a (Wine, vkd3d-proton and DXVK log lines off unless
    `VERBOSE=1`), 5cb6949 (a warning under 12 GiB of RAM cap), fd965bd (`MUTE=1` as an argument), 293c6cc
    (`VICTORY_BENCH`, and the PC does not sleep while the game runs), 00d9f53.
  - Tools and tests: e4174a2, d77e864, 066b5e1, 06589c5, 6a36feb, 6d3fee4, b4d9b0a.
- Ported by hand: the frame generation part of 2039e43 (6624763: `framegen.rs` whole and the presenter's hunks of
  `host.rs`; a failed generator stays off, a failed proxy is replaced, `VICTORY_PRESENT_TIMING=1`). The present
  interval it feeds to the old mover's budget is left out, here and in f35459c's `after_present`.
- Fitted to this fork:
  - FSR stays ours (`VICTORY_FSR`, `fsr.rs`, `resolution::apply_output`), which does what upstream's 06c5657
    does under `VICTORY_FSR_4K`. What came in names `VICTORY_FSR`: `run.rs`, the presets, the menu's row,
    `bench-results.sh`. `apply_output` takes the interface plane with it, as upstream's `apply_ui_plane` does.
  - `run.sh` keeps `unshare -rnm` under Proton (1ddfa86 still not taken), `NOSAM=1` as the switch for `nosam`,
    and `KEEP_FREE` at 8192.
  - `run.conf.default` has no rows for switches that are not in this tree (`VICTORY_PAGE_PASS_MS`,
    `VICTORY_PAGE_MOVE_MB`, `VICTORY_PAGE_ADAPTIVE`, `VICTORY_CARD_PULL`, `VICTORY_LATE_FENCE`).
  - The glass switches are named in the shader cache key only when set (`shader_cache.rs`): named always, as
    upstream has it, every translated shader gets a new key, 17 GB of `local/cache/shaders` here. Unset they
    change no translated code (read: `glass_dither::on`, `glass_dirt::value`, `kill_continue`).
  - Upstream's `docs/CONTROLS.md` is taken as it is; the README has a row for each new switch.
- Skipped, as before, being changes for frame rate or memory built for RDNA 4: the old mover and `pull.rs`
  (518bc1b, f68c5c9, 82d0777, e790442, 8e8d4b6, ff57de2, 7910104, d7e4231), 8aec563, the rest of 2039e43, 1704446,
  9d72949, 89e407f. Skipped as not for the player: eb51227 (the replay comparison), the frame diagnostics 086f903,
  2ae0e79 and 6ca8538, and the translator changes 47f5223, 36df108 and ca165e7 (the first two give every shader
  a new key; they are a round of their own with a `shaders` and `warm` pass). Skipped: 954ebf7 (`update.sh`
  merges upstream's `main`, which this fork does not do), README-only commits (446e7ab, a5db2bc, f78698f,
  07e9727, 6b2ab79 but for `docs/CONTROLS.md`).
- Left for the user as before: 1ddfa86. If a DualSense's light bar and triggers do nothing here, it is the first
  thing to look at [inference: upstream took it for a pad's group access; not tried here].

Checked: the game and all test binaries build. `victory-gpu` 334 passed, 6 failed (the two
`indirect::tests::host_list_*` and the four in `watch`: the five of `descriptor::host::tests` pass since 06589c5,
which corrects what they expect); `victory-hle` 159 passed, 5 failed (three in `gameinput::tests`,
`net::tests::only_loopback_is_reachable`, `xgamesave::tests::a_kept_blob_past_the_link_limit_is_copied`: the known
count; which three of `gameinput` failed before is not written down); `victory-loader` 75 and `victory-core` 31
passed; the card test passed. `victory-shader` (no known set written down, `main` not run for it): 397 passed, 1
failed, `emit::valu_tests::legacy_multiply_adds_fuse_their_product_and_flush_their_sources`; three more failed
until upstream's corrections of what they expect were picked (6a36feb, 6d3fee4, b4d9b0a). The one left is not
from this change [inference: it is the test ca165e7 is for, which is not taken; no pick touches the legacy
multiply].

What the run should show, with `run.conf` as it is (FSR quality, 2560x1440, no new switch set), beside
`play-20261202-223930`, walk / drive:

| Figure | `-223930` | Expected |
|---|---|---|
| frame time at 9,000 draws | 31.6 / 34.7 ms | the same: nothing a frame passes changed but the present's tail (`after_present`) and the panel's look for `F1` [inference] |
| preparing a frame | 5.2 / 7.2 ms | the same |
| `written_to_shown` from the go mark; intervals over 50 ms | 35.3 ms; 179, 56, 295 | in the range of the runs before (23.5 to 45.9 ms) |
| host copies let go, go mark to end | 8,903 MB, 97,784 copies | the same |
| seen | | the `F1` menu opens and the title gets no input while it is open; the panel's footer names it |
| the log | Wine and vkd3d-proton lines | none of them (`VERBOSE=1` brings them back); the driver's `unified memory` lines and ours stay [inference: they are not Wine's] |

Frame generation, the keyboard and mouse layout and the Sony controllers are the user's to try in sessions of
their own: they change fps or input by design and are not this comparison.

### The run of `upstream-qol` (`play-20261203-154135`, go 14:43:21 UTC)

29.1 fps, 34.6 ms a frame at 10,197 draws, `run.conf` as it is. Beside `play-20261202-223930`, walk / drive (the
first twelve 5 s windows taken as the walk, the last twelve as the drive [inference: no mark was given for where
the drive began]):

| Figure | `-223930` | This run | Expected |
|---|---|---|---|
| frame time at 9,000 draws | 31.6 / 34.7 ms | 31.3 / 35.1 ms | the same: held (the drive's 0.4 ms is within what its runs differ by, 34.7 to 36.8) |
| preparing a frame | 5.2 / 7.2 ms | 5.2 / 6.5 ms | the same: held |
| `written_to_shown` from the go mark; intervals over 50 ms | 35.3 ms; 179, 56, 295 | 28.9 ms; 169, 52, 231 | in the range of the runs before: held |
| host copies let go, go mark to end | 8,903 MB, 97,784 copies | 8,066 MB, 86,914 | the same: held |
| `texture_mb` a frame | 4.4 / 11.6 | 5.0 / 12.4 | |
| wait for the card a frame; card busy | | 14.7 ms; 98.3 % | |
| longest touch wait, mean of the windows | 3.4 to 14.0 ms over the runs of the day before | 15.2 ms (37.9 at the most) | |
| pages, go mark to end | | 4,834 up, 1,191 down at a CPU touch; 2.0 GB of the card free at the end | |
| the log | Wine and vkd3d-proton lines | none | none: held |

- Nothing of the frame moved, as expected: the picks cost nothing a frame with their switches unset.
- Four windows of the drive are far under the rest (23.6, 25.4, 25.8 and 22.8 fps), each with 16 MB and more of
  texture bytes a frame; the last also with 13.9 ms of preparing. They are the waves of issue 2, as in the runs
  before.
- No copy of a second and more, no gap over 1.4 s between `stats: clock` lines.
- The last `written_to_shown` line (231 ms) is at 30 fps and counted as play; whether the game was already
  closing is not known.
- Not tried in this run: frame generation, `VICTORY_KBM_PC`, the Sony controllers, the menu's rows.

### The run before it with a cap (`play-20261203-153456`, go 14:37:47 UTC)

Started with `VICTORY_FSR=performance VICTORY_FRAME_INTERVAL_MS=33` on the command line, so not a comparison for
frame time: 30.0 fps, 21 of 25 windows at the cap, the card 91 % busy. Four windows of the drive fell under it
(26.9 to 28.9 fps, 10 to 12 ms of waiting for the card each). `written_to_shown` from the go mark 19.5 ms
(intervals over 50 ms: 55, 57); no touch wait in any window; 4,581 pages up, 860 down at a CPU touch; no copy of
a second and more, no clock gap. A line taken in the menu cannot be told apart under the cap.

### Frame generation, the interface plane and the PC keyboard layout (`play-20261203-154918`, go 14:50:42 UTC)

Started with `VICTORY_FIDELITYFX_FRAMEGEN=1 VICTORY_KBM_PC=1 VICTORY_UI_PLANE=3840x2160`, otherwise `run.conf`
as it is. Three switches at once: what the frame lost cannot be split between frame generation and the plane.

- All of it started: the generation DLL loaded, AMD's proxy swap chain came up (provider 3.1.7), the plane's four
  sites were patched through `resolution::apply_output` (pool 112 MiB), and from frame 2655 frames were generated
  from the 1706x960 upscale with the 3840x2160 plane composed over every frame.
- The frames the game renders, beside `play-20261203-154135` (the last window, in the menu, left out):

| Figure | `-154135` | This run |
|---|---|---|
| rendered fps, frame time | 29.1 fps, 34.6 ms at 10,197 draws | 22.1 fps, 45.2 ms at 10,375 draws |
| the first half / the second half of the run | 32.8 / 36.5 ms | 41.2 / 48.9 ms |
| wait for the card a frame (`gpu_wait_ms`) | 14.7 ms | 0.4 ms |
| the title's present a frame (`title_present_ms`) | 0.4 ms | 8.5 ms |
| the sender busy a frame (`busy_ms`) | 24.7 ms | 43.2 ms |
| card busy (sysfs) | 95 % | 83 % |
| longest touch wait, mean of the windows | 15.2 ms | 0.1 ms |

- A rendered frame takes about 10 ms longer. The time is not in the wait for the card as it is counted, which is
  gone, but in the present and the sender [inference: the proxy paces presents against the display and the
  sender waits there; not read in source]. The card is less busy than without generation.
- What reached the screen is not in the log: the generated frames are counted once (3 of the first 4 presents)
  and `VICTORY_PRESENT_TIMING` was not set. If every rendered frame got one generated, that is about 44 shown a
  second where 29 were rendered without it [inference].
- Two presents before the go mark found no upscale's inputs (frames 2850, 3250); none after it.
- No copy of a second and more; 2.3 GB of the card free at the end.
- `VICTORY_KBM_PC`: nothing in the log speaks of it beyond the input context changes. How it played is the
  user's to say.

### Frame generation without the proxy swap chain (`play-20261203-155525`, go 14:57:26 UTC)

Started with `VICTORY_FIDELITYFX_FRAMEGEN=1 VICTORY_FIDELITYFX_FRAMEGEN_DIRECT=1 VICTORY_PRESENT_TIMING=1`,
otherwise `run.conf` as it is: no interface plane, no PC keyboard layout. Beside the run with the proxy
(`-154918`) and the run without generation (`-154135`):

| Figure | No generation | Proxy | Direct |
|---|---|---|---|
| rendered fps, frame time | 29.1 fps, 34.6 ms at 10,197 draws | 22.1 fps, 45.2 ms at 10,375 | 28.6 fps, 35.3 ms at 9,810 |
| frame time brought to 9,000 draws | 33.2 ms | 43.5 ms | 34.3 ms |
| wait for the card a frame | 14.7 ms | 0.4 ms | 14.6 ms |
| the title's present a frame | 0.4 ms | 8.5 ms | 0.4 ms |
| the sender busy a frame | 24.7 ms | 43.2 ms | 29.5 ms |
| card busy (sysfs) | 95 % | 83 % | 95 % |
| presents from the go mark | | not counted | 7,765 in 134 s (58 a second): 4,013 real, 3,752 generated |
| time between presents | | | median 16.5 ms, mean 17.4, 99 in 100 under 54.8; 112 over 50 ms, 1 over 100 |

- The proxy was what cost the 10 ms: without it a rendered frame takes about 1 ms more than without generation,
  and 93 % of the rendered frames have a generated one beside them.
- The time between presents is not even: after a generated frame the real one comes at 19.6 ms on average, after
  a real one the generated at 15.0. 112 gaps over 50 ms in 134 s are the rendered frames that took long; a
  generated frame does not cover them.
- 260 presents were made with generation not armed, and one present after the go mark found no upscale's inputs
  (two in the session).
- The longest touch wait was 7.3 ms on average (26.7 at the most); no copy of a second and more; 1.7 GB of the
  card free at the end.
- Seen by the user: the interface glitches severely and fast moving objects ghost severely. The figures above
  say nothing of that; direct generation is not usable here as run. This run had no interface plane, so the
  interface was interpolated with the scene [inference: that is the glitching; the run with the proxy had the
  plane and was not reported so]. Direct generation with `VICTORY_UI_PLANE=3840x2160` is not tried.

### For someone on `main` who pulls this

Read on the branch against `main`: no switch is removed or renamed (52 are new), `patches/`, the Mesa version and
`RADV_BUILD_ID` are as they were, the shader key and the pipelines hold (above), `run.conf` and `local/` are not
in git. What a pull does not do is build, and `run.sh` started the binary there was without a word.

- `build.sh` writes `victory.source` beside the game's binary: one word for the trees of `crates`, `apps`,
  `Cargo.toml`, `Cargo.lock` and `rust-toolchain.toml` at `HEAD`. `run.sh` stops when it is not the checkout's,
  or not there (every binary built before this), and says to run `./setup.sh victory`. A commit of documents or
  scripts changes nothing; `EXE=` is not checked; `RUN_STALE=1` starts the binary there is; outside a git
  checkout there is no check.
- `run.sh` stops as well when `VICTORY_FIDELITYFX_FRAMEGEN=1` is set and the generation DLL is not in
  `deps/fsr4` (the default `./setup.sh` does not fetch it).
- Every stop of `run.sh` before the game (these two, no game, not built) is also a desktop notification, for a
  start from Steam or a launcher: `notify-send`, else the notification service by `gdbus`, else `hyprctl notify`
  (`tools/built.sh`). Tried on GNOME: `notify-send` and the `gdbus` call both return success. KDE and Hyprland
  are not tried [inference: both serve `org.freedesktop.Notifications`, Hyprland through a daemon such as mako
  or dunst; `hyprctl notify` is for one without].
- Tried: no `victory.source`, a wrong one, the right one, a folder that is no checkout, frame generation asked
  for with its DLL moved away. The game started in none of the stops.
- The README has "Updating" with the defaults that change by themselves (the `F1` menu, the frame clock at the
  title's pace without `VICTORY_FRAME_INTERVAL_MS`, arrow keys as the d-pad, the split plane at 1920x1080
  without FSR, no Wine lines in the log), and a warning that frame generation wants
  `VICTORY_FIDELITYFX_FRAMEGEN_DIRECT=1` and `VICTORY_UI_PLANE=3840x2160` with it. The user tried the three
  together: the interface is whole again, fast moving objects still ghost (no sampler was armed for that
  session).

## 13. Title memory the card reads from RAM: pools 7 and 15 (issue 3 of the fork, branch `ram-pools-card-reads`)

The question: the card read 550 MB of pool 15 and 121 MB of pool 7 lately at the end of the last run, and 176 and
43 MB of them are on the card. Does the card pay for the rest a frame, as it did for pool 1 in RAM (6 to 7 ms,
`play-20261202-221522`), or is "read lately" a figure that overstates?

### Read in source, no run

- Who marks a page as read by the card (`residency::heat`): a vertex or index buffer bound where it lies
  (`um::gpu_at` from `draw.rs`), a descriptor table the card reads where it lies, a buffer such a table's
  descriptor names (sampled: every second tick, once a view), the ray-tracing structures (`memory.rs`), a title
  buffer a list uses in place (`Host::defer_refresh`), and the card's own writes (culling's page writes, placed
  writes). All are the card reading or writing by address in a list. The passes over textures read their source
  with the CPU and mark nothing: the issue's guess that pool 15's figure is our own passes is wrong.
- "Read by the card lately" in the `page residency:` line is every page marked once in the last 150 busy ticks
  (30 s). A page is a candidate to go up only if it was marked in one of the last two ticks (0.4 s) and twice or
  more lately (`age <= 1`, `hits >= WARM`). So the 550 MB are not 550 MB read every frame; how much of it is, no
  line says.
- A hot page of pools 7 and 15 that the CPU has mapped is first taken from the CPU and watched (48 a tick at
  most), stands 2 s of ticks in which it is hot, and goes up if the CPU did not touch it. A touch of a watched
  page, or of a page with a copy, sends it back for 4 s, 8 s and so on up to 51 s of hot ticks (`strike`).

### Read from the last run's log (`play-20261203-154135`, 14:43:28 to 14:45:20 UTC, 112 s)

| | Pool 7 | Pool 15 |
|---|---|---|
| MB on the card / read lately / with a strike / all, at the end | 43 / 121 / 78 / 185 | 176 / 550 / 227 / 6,236 |
| First touches by the CPU of watched pages: reads / writes | 957 / 2,872 | 3,941 / 179 |
| First touches by the CPU of pages on the card: reads / writes | 1 / 219 | 999 / 16 |

- All pools: 4,834 pages went up (4,781 with a copy), 1,191 came down at a CPU touch, 3,631 copies were taken
  away by a write of ours through the pool window, 6,834 pages were taken from the CPU to watch and 7,478 struck.
- Pool 15 holds 163 to 176 MB on the card through the whole 112 s while about 300 MB go up: what goes up is
  lost again at the same rate. Its pages are lost to CPU reads (4,940 first touches, 96 % of them reads) and to
  DirectStorage writes into pages that have a copy (most of the 3,631 [inference: pool 15 is where
  DirectStorage streams to; the count is not by pool]).
- Pool 7's pages are written by the CPU (3,091 of 4,049 first touches): data the CPU makes and the card reads.
  Such a page cannot stay on the card under any rule that takes the copy away at a write.
- The wave's limit of 128 pages (`MOST`) is not what holds pages down: 43 pages a wave went up on average, 77
  in the last 51 s. `pages wait for room` is 0.
- So the two changes designed and not built (`docs/DESIGN-UM-COPIES.md`, the last section: a CPU read leaves
  the copy, a write through the window is copied to the card) fit pool 15's losses, and nothing fits pool 7.
  Whether pool 15's pages in RAM cost frame time is not in any log: that needs how often the card is sent to
  them a frame.

### Built: the `page reads:` line (`VICTORY_PAGE_READS=1`, off by default)

- `residency::heat` takes who asks (`um::Reader`). With the switch on, each ask is counted by reader and pool:
  asks whose first page is on the card and in RAM, and pages asked for on the card and in RAM. An ask is a
  bind or a use in a list, not a draw: a vertex buffer bound once and drawn from 50 times is one ask, so the
  figures are a floor for the draws. The "views" reader is sampled as its marks are.
- The residency's tick sums each pool's pages by state: read in the last two ticks and on the card, about to
  go up, mapped by the CPU, watched, standing back after a touch, written by the card, not to be kept off the
  CPU; and read lately but not in the last two ticks, on the card and in RAM. The line gives the sums and the
  ticks, and the two counts the residency kept and never printed (pages wanted up at the waves, pages read a
  tick).
- With the switch off nothing is looked up or summed but a few local counts in the tick.

What the run should show (one normal run with `VICTORY_PAGE_READS=1`, the route as ever; not a frame-time
comparison, every ask looks its pages up). Beside it nothing: these figures were never taken.

| Figure | Expected | What it decides |
|---|---|---|
| Share of asks whose pages are in RAM, by reader, all pools | not known. An ask stands for one draw or many, so the share is applied to the frame's draws and dispatches: at about 0.6 microseconds each [inference: the floor's first read from RAM against the card behind a wait, +0.5; pool 1's 6 to 7 ms over about 10,000 draws], 1 ms a frame is about 1,700 of them, one in seven | a share under 3 % for every reader: closed, under 0.2 ms a frame. 15 % and more for geometry, tables or buffers: build for pool 15 |
| Geometry asks by pool | nine tenths and more in pools 1 and 5, on the card [inference: pool 1 in RAM cost what a read by every draw would] | which reader a change must serve |
| Pool 15's asks in RAM by reader | tables and views first, geometry little [inference] | the same |
| Pool 15's pages read in the last two ticks, by state | on the card under a third; of those in RAM most watched or standing back after a touch, few about to go up [inference from 3,941 watched pages touched in 112 s] | a CPU read that leaves the copy would move the watched and standing ones |
| Pool 15's pages read lately but not in the last two ticks | most of the 550 MB [inference] | how far "read lately" overstates |
| Pool 7's pages read in the last two ticks, by state | mapped by the CPU or standing back | nothing to build for pool 7 |

### The run with the `page reads:` line (`play-20261203-164235`, go 15:44:49 UTC)

29.9 fps, 33.8 ms a frame at 9,187 draws, 23 windows, with the counting on; not compared. Figures are the
difference of the lines at 15:44:46 and 15:46:38 (112 s, about 3,350 frames, 519 ticks); the walk and the drive
differ little and are not given apart.

Asks a frame, by reader and pool, first page on the card / in RAM:

| Reader | Pool 1 | Pool 5 | Pool 7 | Pool 15 | In RAM |
|---|---|---|---|---|---|
| Title buffers a list uses in place | 4,990 / 0 | 178 / 0 | 15 / 4,103 | 1 / 1 | 44 % |
| Buffers named by descriptors (sampled: once a view in 0.4 s) | 74 / 0 | 16 / 0 | 1,282 / 5,313 | 131 / 322 | 79 % |
| Descriptor tables | | | 0 / 42,296 | | 100 % |
| Vertex and index buffers | 100 / 0 | | 0 / 17 | | 14 % |
| Placed writes of the card | 435 / 0 | 129 / 0 | 14 / 11 | 1 / 1 | 2 % |
| Culling's page writes | | | 0 / 13 (409 pages) | | 100 % |
| Ray-tracing structures | 4 / 0 | | | | 0 % |

Pages by state, MB on average at a tick:

| | Pool 7 | Pool 15 |
|---|---|---|
| Read in the last two ticks: on the card | 41 | 54 |
| about to go up | 0 | 2 |
| mapped by the CPU, not yet watched | 0.3 | 14 |
| watched | 0.6 | 2 |
| standing back after a touch | 54 | 61 |
| written by the card, the CPU came back | 5 | 0 |
| Read lately, not in the last two ticks: on the card / in RAM | 3 / 10 | 106 / 158 |

In the 112 s: 4,379 pages up (4,292 with a copy), 1,340 down at a CPU touch, 3,411 copies taken away at a
window write, 9,285 pages taken to watch, 9,681 struck, 6.7 s moving; 44 pages wanted up a wave (13 on the walk,
84 on the drive). First touches of watched pages: pool 15 6,320 reads and 284 writes, pool 7 997 and 2,383.

Against what was expected:

| Figure | Expected | The run |
|---|---|---|
| Share of asks in RAM, by reader | not known | buffers 44 %, views 79 %, tables 100 %, geometry 14 %: over the 15 % of the rule, and all of it pool 7, not pool 15 |
| Geometry asks by pool | nine tenths in pools 1 and 5 | 86 % in pool 1, and geometry is 117 asks a frame in all: held, and it matters little |
| Pool 15's asks in RAM by reader | tables and views first | wrong: views only, 322 a frame, 6 % of all views; one buffer use a frame; no table, no geometry |
| Pool 15's pages read in the last two ticks | on the card under a third, the rest watched or standing back | 54 of 133 MB on the card, 61 standing back, 14 mapped by the CPU: held |
| Pool 15's pages read lately only | most of the 550 MB | 264 MB on average (338 on the drive) against 133 read in the last two ticks: held |
| Pool 7 by state | mapped by the CPU or standing back | 54 of 101 MB standing back, 41 on the card: held |

Reading:

- Pool 15 is not where the card is sent. Of what lists use in place it is one use in 9,000, and 6 % of the
  views. Its 550 MB "read lately" are about 133 MB read in the last two ticks, and those by few asks. The two
  changes of `docs/DESIGN-UM-COPIES.md`'s last section would keep such pages on the card, and by this run the
  card is rarely sent to them: not worth building for frame time [inference: the views are sampled, so their
  count a frame is a floor; their share between pools is not].
- Pool 7 is. 4,103 of the 9,288 uses a frame of a title buffer in place, and three quarters of the distinct
  buffers that descriptors name, lie in pages of pool 7 that are in RAM; so do the 409 pages a frame that
  culling writes. 54 MB of the pool are read by the card at every tick and stand back after a CPU touch, and
  the CPU's touches there are writes. This is what the CPU makes each frame and the card reads each frame.
  Nothing built or designed keeps such a page on the card: a copy is taken away at a write.
- The tables' 42,296 asks a frame mark pages of pool 7 as read by the card while the card reads the view
  heap's records in a copy of ours on the card (`records::copy_wanted`, on in this run by its log line).
  [inference: for the slots the copy holds, these marks are false; they make the residency watch and strike
  pages of the title's view heap that the card does not read. How many of the 9,285 pages taken to watch are
  such was not counted, and whether every table read goes to the copy was not read through the shaders.]
- What a use of a buffer in RAM costs is still not measured. The floor's figures: a dispatch that reads 16 to
  64 words from shared memory costs the same as from the card when nothing waits (0.041 both), and 0.5
  microseconds more behind a barrier (section 6). [inference: if that carries over, 4,103 uses a frame cost
  between nothing and 2 ms, by how many stand behind a wait; with about 830 waits a frame, about 0.4 ms. Pool
  1's 6 to 7 ms were geometry, megabytes a frame, and do not size constants.]
- So the issue as it stood (pools 7 and 15 may cost milliseconds; get pool 15's pages up) is answered for pool
  15: no. For pool 7 the question is narrower now and open: what a frame pays for the buffers the CPU writes
  and the card reads from RAM, and that can be sized on the floor before anything is built (a draw and a
  dispatch that read a buffer written before each list, from shared memory and from the card, with and without
  a wait).

### What a read from RAM costs a draw and a dispatch, sized on the floor (no game run)

New rows: `indirect::floor::floor_buffer_reads` (a dispatch that loads 256 dwords, a kilobyte) and the `L` rows of
`floor_mesh` (a direct mesh draw of one small triangle, a root constant set before it, whose mesh shader loads
16 or 256 dwords at the line the constant names). Each from card memory and from the write-back heap the CPU
shares, the same line every time and a line not loaded before, back to back and with a precise barrier after
every one. One pass at 15:53:36 UTC, `RADV_PERFTEST` empty, keep-awake part, best of 8 lists, shader clock at a
median of 2,809 to 2,822 MHz; output in `local/perf/floor-buffers-20261203-155336/`. Expected, thought before
the pass and not written down: no difference back to back, about 0.5 microseconds more from shared memory
behind a barrier.

Microseconds each; behind a barrier as what the load adds to the barrier alone (0.416 a dispatch, 0.772 a draw):

| | Back to back, card | Back to back, shared | Behind a barrier, card | Behind a barrier, shared |
|---|---|---|---|---|
| Draw, loading nothing | 0.016 | | 0.772 whole | |
| Draw, 16 dwords, the same line | 0.024 | 0.024 | +0.10 | +0.70 |
| Draw, 16 dwords, a new line each | 0.024 | 0.025 | +0.19 | +0.70 |
| Draw, 256 dwords, the same lines | 0.025 | 0.025 | +2.92 | +6.05 |
| Draw, 256 dwords, new lines each | 0.026 | 0.053 | +3.38 | +7.11 |
| Dispatch, loading nothing | 0.040 | | 0.416 whole | |
| Dispatch, 256 dwords, the same lines | 0.041 | 0.041 | +2.50 | +6.13 |
| Dispatch, 256 dwords, new lines each | 0.041 | 0.041 | +0.52 | +1.02 |

- Back to back, where the memory lies costs nothing: a draw or dispatch reads 64 bytes or a kilobyte from
  shared memory at the price of card memory. The one row that differs is a draw reading a new kilobyte, 0.027
  microseconds more.
- Behind a barrier it costs: 0.5 to 0.6 microseconds more for 64 bytes, 3.1 to 3.7 for a kilobyte (0.5 for the
  dispatch that reads new lines). The expectation held for 64 bytes and was too low for a kilobyte.
- A kilobyte behind a barrier is dear from the card too: 2.5 to 3.4 microseconds. Not looked into: why the
  dispatch that loads the same kilobyte every time costs more than the one that loads a new one (2.50 against
  0.52 from the card); the two shaders differ in how the address is made.
- For pool 7 [inference]: a frame has about 830 waits (step 13: 660 behind compute, 169 behind draws). If the
  piece behind each reads pool 7 at the share the run found in RAM (44 %), the frame pays 0.2 ms for reads of
  64 bytes and 1.3 ms for reads of a kilobyte; the 4,103 uses that wait for nothing add at most 0.1 ms. So
  between 0.3 and 1.4 ms a frame, by sizes and by which pieces wait, neither of which is counted.
- What would take it away is the buffers the CPU writes each frame brought to the card before the lists that
  read them: copies again where title memory is used in place now, paid for on the submitting thread. Not
  designed, and not proposed on these figures: the gain is at most what a run can tell from the route.

### Built: a descriptor table read in the card's copy of the view heap does not heat title memory

Read in source: a translated shader reads a record in the copy on the card when its locator lies in the one
heap the copy holds, and in title memory otherwise (`records_copied` in `victory-shader`'s `emit/lower.rs`;
the row is written in `records::heap_copy`). `draw.rs` marked every table's pages as read by the card all the
same: 42,296 marks a frame, all in pool 7, all in RAM (the run above).

What changed: `records::in_copy` tells whether a table lies in the heap the copy holds, and `draw.rs` leaves
the mark out then. The pages are still shown to the card (`lazy::want`), as the copy can go.

Checked offline: builds; `victory-gpu` 334 passed and the 6 known failures; the card test passes.

What the run should show, with `VICTORY_PAGE_READS=1` as in the run before (`play-20261203-164235`):

| Figure, go mark to end | The run before | Expected |
|---|---|---|
| Table asks a frame | 42,296, all pool 7 in RAM | near none [inference: the tables looked at lie in the one view heap] |
| Pages taken from the CPU to watch / struck | 9,285 / 9,681 | fewer, by the heap's pages; how many is not known |
| Pool 7, read in the last two ticks: on the card / standing back after a touch, MB | 41 / 54 | both lower by the heap's hot pages [inference] |
| First touches of watched pages, pool 7: reads / writes | 997 / 2,383 | fewer |
| Preparing a frame | 5.75 ms | not above; lower if the title's faults on watched heap pages cost it [inference] |
| Frame time, draws | 33.8 ms at 9,187 | the same at the same draws: the card is the limit |
| Seen | | nothing new: no missing or wrong textures or geometry |

### The run without the tables' marks (`play-20261203-170336`, go 16:05:29 UTC)

25 windows of play (the last line of the log is the menu and is left out): 30.2 fps, 33.3 ms a frame at 9,014
draws. Counts are the difference of the lines at 16:05:27 and 16:07:29 (122 s, 566 ticks) against 112 s and 519
ticks of the run before, so they are given a second. No copy waited a second.

| Figure | The run before (`play-20261203-164235`) | This run | Expected |
|---|---|---|---|
| Table asks a frame | 42,296 | 0 | near none: held |
| Pages taken from the CPU to watch, a second | 83 | 66 | fewer: 20 % fewer |
| Pages struck, a second | 86 | 71 | fewer: 18 % fewer |
| Pool 7, read in the last two ticks: on the card / standing back, MB | 41 / 54 | 41 / 54 | both lower: wrong, neither moved |
| First touches of watched pages, pool 7, a second: reads / writes | 8.9 / 21.3 | 9.1 / 24.7 | fewer: wrong |
| Buffer uses a frame in pool 7 in RAM; share of all in RAM | 4,103; 44 % | 3,866; 44 % | |
| Pages up / copies taken away at a window write, a second | 39 / 30 | 43 / 35 | |
| Preparing a frame; waiting for the card (means with the menu's line in) | 5.75; 14.15 ms | 5.71; 13.57 ms | not above: held |
| Frame time, walk | 31.5 ms at 9,386 draws | 30.8 ms at 8,672 | the same: 0.2 above at the same draws |
| Frame time, drive | 36.3 ms at 8,970 draws | 35.7 ms at 9,330 | the same: 1.1 below at the same draws, within what the route moves [inference] |

- The marks are gone and nothing in pool 7 moved with them: the pages of the view heap that the tables marked
  are marked by the other readers too, or are few [inference: the buffers and views of pool 7 lie in the same
  pages; not counted by page]. The expectation that pool 7's hot pages would fall was wrong.
- A fifth fewer pages are taken to watch and struck a second. One run; the route's share in that is not known.
- Frame time did not move, as expected.
- Whether anything looked stale or wrong is the user's to say. The log's warnings, whole session, against the
  run before: "a buffer view read by number could not be made yet" 8 (2), "is made on a copy apart from title
  memory" 6 (2), "the card is shown zeros there" 5 (3), and one each of two kinds the run before did not have
  ("a placed texture lies where a texture the host writes does", "a queue still stood at a wait at a present").
  Whether the change has a part in them was not looked into; none names the tables.
- Kept for now, the user's decision: nothing new was seen in the session, the mark was false by source, and a
  slower CPU may gain from fewer pages taken to watch [inference: not measured on one]. The work it saves here
  is small: the check costs the recording threads about what the mark did, and what is saved is the 17 pages a
  second less that are taken from the CPU and faulted back.
- Not settled, for whoever meets a regression later: whether the change has any bad effect. One run of two
  minutes on one route; the warnings above were not looked into; nothing was compared on screen but by eye.
  Pages of the view heap that only the tables marked are no longer candidates to go to the card: should the
  copy of the heap go (`records::heap_gone`) or not be made ("no room on the card for a copy of the view
  heap"), the marks come back by themselves, as `in_copy` then says no. To take the change out for a control:
  revert 9561dae (`records::in_copy` and its use in `draw.rs`).

Where issue 3 stands: pool 15 is not where the card is sent; pool 7 is, for data the CPU writes each frame, at
0.3 to 1.4 ms a frame by the floor [inference], with no change designed that the figures would carry. Nothing
more is proposed for it.

## 14. Who holds the guards' lock on the drive (issue 6 of the fork, branch `guards-lock`)

The question: all threads together waited 6.3 ms a frame for the lock on the write guards (`watch.rs`, `GUARDS`)
on the drive of a diagnostics run, where changing protections took 0.6 ms. Something holds it far longer than
its work. The dips of the drive (windows of 23 to 27 fps with preparing at 7 to 13 ms a frame where 5 is usual)
are what it is looked at for.

### Read in source and in the last two logs, no run

- The lock is a reader-writer lock. Shared takers: a title thread's fault on guarded or lazy memory
  (`open_touched`), a refresh's guards (`guard_shared`, the submitting thread and the texture pass thread), a
  view retired by the residency, the publishing of clean blocks. Takers alone: our writes and the kernel's
  (`writing`, `reading`, `kernel_writing`), the card's writes, views mapped, and every unmapping, remapping,
  freeing and allocation of title memory the runtime tells of.
- A fault on a lazy page holds the lock shared, and its blocks' claims, while it makes the page
  (`lazy::materialize`): that takes the lock of the memory's state (`Um::state`, which the residency holds
  across a batch's call of the driver), asks the driver for the mapping, and, for a page with a copy on the
  card, has the driver take the copy away. While it is held shared no one takes the lock alone, and behind a
  thread that waits to take it alone the next shared takers wait too [inference: the lock's queue; not read in
  the standard library's source].
- The issue's suspect is not it: `kernel_writing` and `reading` make pages with the lock held alone, and the
  `lazy pages:` line counts those pages: 29 in the 132 s of `play-20261203-170336` (5,986 to 6,015).
- What the drive does have, from the same lines of that run: 39,436 pages first touched by the title (9,000
  in the first minute, 30,500 in the second), 454,000 mappings and 455,000 unmappings of lazy views.
- From the frame lines of the two last runs (`play-20261203-164235`, `play-20261203-170336`), walk against
  drive: faults opened under the shared lock 1.3 to 1.9 a frame against 4.5 to 8; their wait for the lock under
  0.2 ms a frame against 0.5 to 3 in most seconds and 10 in the worst; the longest first touch of lazy memory
  3 to 7 ms against 18 to 43 ms in every line of the drive, with no touch waiting for a page on the move in
  those lines; the longest single slot of the texture pass 3 to 13 ms against 25 to 55; preparing 4.6 to 5.4 ms
  a frame against 6.2 to 12.9.
- So a first touch takes 18 to 43 ms on the drive, several times in every 5 s, and it holds the lock shared
  while it does. Whether it is the holder (the page's making is slow) or itself waits behind another holder is
  not in any line: the wait is counted, the hold is not.

### Built: the guards' lock by who takes it (every build)

- Every taking of the lock names its place (`watch::Site`, 17 of them), and a line of the frame lines gives for
  each, a frame: takings, ms waited, ms held, and the longest wait and hold since the last line.
- Of the faults' holds: the wait for the blocks' claims and the making of the page, total and longest. Of every
  page made (`lazy::make`): the wait for the memory's lock and the driver's mapping call, total and longest.
- Cost: two readings of the clock and five atomic adds a taking.

Checked offline: builds; `victory-gpu` 334 passed and the 6 known failures; the card test passes.

What the run should show (one normal run; the figures were never taken, so none stand beside them):

| Figure, on the drive | Expected | What it decides |
|---|---|---|
| The longest hold by place | a fault's, shared, at 15 ms and more in most lines [inference]; the takers alone under 2 ms | the place with the long holds is the holder |
| Of a fault's hold | the making of the page nearly all of it; the claims little [inference] | whether the page can be made before the lock is taken |
| Of a page's making | the wait for the memory's lock the larger part, as long as the residency's longest call of the driver (4 to 30 ms) [inference]; or the driver's mapping call | which of the two to take out of the fault's path |
| The kernel's read and write | near none a frame | the issue's suspect, by its own count |
| Unmappings and remappings | tens a frame, each held under 0.1 ms, their longest wait as long as a fault's hold [inference] | who the faults' holds make wait, and through them the refreshes |
| The longest wait of a refresh's guards | as long as the longest hold above | that the dips are these waits |

### The run with the lock's line (`play-20261203-172854`, go 16:31:07 UTC)

25 windows, 30.9 fps, 32.9 ms a frame at 9,061 draws; preparing 4.5 ms a frame on the walk and 5.9 on the drive
(7.9 in its worst window). The lock's line comes once a second: 60 lines of the walk (to 16:32:07), 63 of the
drive. A frame: takings, ms waited, ms held; then the longest wait and the longest hold of any second, in ms.

| Who takes the lock | Walk | Drive |
|---|---|---|
| A fault (shared) | 7.1, 0.05, 0.66; 16.5, 33.3 | 23.7, 0.45, 3.44; 28.5, 39.1 |
| A refresh's guards (shared) | 5.2, 0.00, 0.12; 0.0, 6.5 | 19.1, 0.00, 0.30; 0.7, 8.7 |
| A refresh's look (shared) | 9.3, 0.02, 0.00; 24.3, 0.0 | 31.7, 0.17, 0.00; 29.5, 0.1 |
| Memory unmapped or mapped again (alone) | 44.2, 0.07, 0.01; 24.6, 1.5 | 139.4, 0.49, 0.02; 31.5, 0.9 |
| Our write through the kernel (alone) | 6.3, 0.11, 0.02; 9.9, 5.5 | 24.2, 2.21, 0.08; 30.8, 4.7 |
| A remapping done (alone) | 3.8, 0.00, 0.00; 3.0, 0.0 | 13.6, 0.08, 0.00; 8.2, 0.0 |
| The kernel's write (alone) | 0.0 | 0.2, 0.00, 0.00; 3.2, 0.0 |

Of the faults, a frame and the longest: their blocks' claims 0.06 ms (5.7) on the walk and 0.21 ms (11.8) on the
drive; making the page 0.55 ms (33.3) and 3.06 ms (39.1). Of pages made, 3.3 a frame on the walk and 14.3 on the
drive: the wait for the memory's lock 0.02 ms (3.0) and 0.43 ms (11.4), the driver's mapping call 0.08 ms (9.5)
and 1.26 ms (39.1).

Against what was expected:

| Figure, on the drive | Expected | The run |
|---|---|---|
| The longest hold by place | a fault's at 15 ms and more in most lines; the takers alone under 2 ms | a fault's: 39.1 ms at the longest, over 10 ms in 17 of 63 seconds (12 of 60 on the walk), 5.7 at the median. No other place holds it 9 ms; the takers alone 5.5 at the most. Held in the main, "most lines" too strong |
| Of a fault's hold | the making of the page nearly all | 3.06 of 3.44 ms a frame: held |
| Of a page's making | the wait for the memory's lock the larger part | wrong: the driver's mapping call is the larger (1.26 ms a frame against 0.43) and all of the longest (39.1 ms against 11.4). 1.4 ms a frame of the making is in neither |
| The kernel's read and write | near none | 0.2 takings a frame, nothing held: held |
| Unmappings and remappings | tens a frame, held under 0.1 ms, waiting as long as a fault's hold | 139 a frame, 0.02 ms held, 31.5 ms at the longest wait: held |
| The longest wait of a refresh's guards | as long as the longest hold | the guards themselves 0.7 ms; the look before them 29.5 ms: held for the look |

- The holder is the fault on lazy title memory: it makes the page under the lock, and making a page is the
  driver's mapping call, up to 39 ms.
- Who waits for it, a frame on the drive: our writes through the kernel 2.2 ms (the end of every DirectStorage
  request), unmappings and remappings 0.5 ms, other faults 0.45 ms, the refreshes' looks 0.17 ms; 3.3 ms in
  all, and each of them 28 to 31 ms at the longest.
- The submitting thread's share is small on average (the looks, 0.17 ms a frame): the lock does not explain the
  drive's higher preparing by its mean. A wait of 30 ms now and then is one long frame.
- Not in this: why the driver's mapping call takes up to 39 ms. The title thread that makes the page waits that
  long whatever lock is held (`longest_first_touch_ms` 24 to 39 in 6 of 11 lines of the drive) [inference: the
  wait for the reservation that all unified memory shares, 121 waits in two minutes at the last trace, section
  9].

### Built: a fault makes its page before it takes the lock

- `watch::open_touched`: `lazy::materialize` runs first, with neither the lock nor a claim; then the lock is
  taken shared, the block's claim, and the look at the block's guard and its opening as before.
- Why that holds, read in source: who guards a page still to be made notes it guarded without changing its
  protection, and does so under the block's claim (`protect_claimed`) or with the lock alone. The fault's look
  at the note comes after its making and under the claim, so either the page was made before the other's look
  at "still to be made", and is protected properly, or the note is there for the fault's look, which opens it.
  Between the making and the look the page can be written while it is noted guarded and clean, as it could
  before for a few instructions; the opening then counts the block written, and the next asking reads it.
- Not changed: the kernel's read and write still make their pages with the lock held alone (0.2 a frame).

Checked offline: builds; `victory-gpu` 334 passed and the 6 known failures, twice; the card test passes. No
test drives a fault beside a refresh on a lazy page; the tests of writes lost between askers pass as before.

What the run should show, beside `play-20261203-172854`, on the drive:

| Figure | That run | Expected |
|---|---|---|
| A fault's hold of the lock, a frame; the longest | 3.44 ms; 39.1 ms | under 0.5 ms; under 12 ms (what its claims and the opening take) |
| Waits for the lock, all places, a frame | 3.3 ms | under 0.5 ms |
| The longest wait: our writes / unmappings / a refresh's look | 30.8 / 31.5 / 29.5 ms | each under 12 ms |
| Making the page, a frame; the driver's mapping call at the longest | 3.06 ms; 39.1 ms | the same: nothing of it is changed |
| The longest slot of the texture pass, lines of the drive | 27 to 47 ms in 11 of 13 | lower if the slots waited for this lock [inference]; not known |
| Preparing, walk / drive | 4.5 / 5.9 ms | the walk the same, the drive a little lower at most |
| Frame time | 32.9 ms at 9,061 draws | the same at the same draws |
| Seen | | nothing stale: no texture or buffer left a frame behind |

### The run with the page made before the lock (`play-20261203-173829`, go 16:40:41 UTC)

24 windows, 30.0 fps, 33.9 ms a frame at 9,307 draws; walk to 16:41:41 (59 lines of the lock), drive after (58).
No copy waited a second. The warnings of the log are those of the run before, in kind and number.

| Figure, on the drive | The run before (`play-20261203-172854`) | This run | Expected |
|---|---|---|---|
| A fault's hold of the lock, a frame; the longest | 3.44 ms; 39.1 ms | 0.18 ms; 6.3 ms | under 0.5; under 12: held |
| Seconds with a hold of a fault over 10 ms | 17 of 63 | 0 of 58 | |
| Waits for the lock, all places, a frame | 3.3 ms | 0.21 ms | under 0.5: held |
| The longest wait: our writes / unmappings / a refresh's look | 30.8 / 31.5 / 29.5 ms | 6.1 / 5.4 / 2.4 ms | each under 12: held |
| Making the page, a frame; the longest | 3.06 ms; 39.1 ms | 3.66 ms; 46.2 ms | the same: held |
| Of it the driver's mapping call / the wait for the memory's lock, the longest | 39.1 / 11.4 ms | 34.9 / 46.1 ms | |
| The longest slot of the texture pass, lines of the drive | 27 to 47 ms in 11 of 13 | 26 to 39 ms in every line read | lower if the slots waited for this lock: they did not |
| Preparing, walk / drive | 4.5 / 5.9 ms | 5.0 / 6.9 ms | the walk the same, the drive a little lower: wrong, both higher |
| Frame time, walk | 30.5 ms at 8,838 draws | 30.8 ms at 8,705 | the same: held |
| Frame time, drive | 36.1 ms at 9,617 draws | 37.0 ms at 9,910 | the same: 0.5 above at the same draws, within the route [inference] |
| The slowest windows | 24.8, 25.6, 25.6 fps | 21.7, 22.6, 22.9 fps (16:42:23 to 16:42:34) | |

- The lock is settled: nobody holds it over 9 ms any more and nobody waits for it over 6 ms; 3.1 ms a frame of
  waiting, all threads together, is gone on the drive.
- The dips are not the lock. This run's three slowest windows have no wait for it in any second (5.8 ms at the
  longest), and preparing is at 7.0 to 9.6 ms a frame in them. What those seconds do have is the making of
  pages: 4 to 20 ms a frame of it against 3.7 on average, single makings of 24 to 46 ms, the driver's mapping
  call at 27 to 35 ms in four of them and the wait for the memory's lock (`Um::state`) at 12 to 46 ms in three.
  [inference: the title's threads that touch new memory stand in those calls, and what waits for the memory's
  lock beside them; who does was not counted.] The pick of issue 6 for the dips was wrong in this: the lock's
  waits were real, and were not what makes the slow windows.
- Preparing is higher in both halves than in the run before, and the three slow windows are slower than that
  run's. One run on a route; no way was read by which the change would cause either, and the walk's 0.5 ms is
  not explained.
- Seen on screen: nothing wrong (the user).
- Kept, the user's decision, on the condition that the frame's figures did not get worse. Against the run
  before alone they are a little worse; against the day's four runs on this route they lie inside the spread:
  the drive's frame time brought to 9,500 draws is 36.9, 35.9, 36.0 ms in the three runs before
  (`play-20261203-164235`, `-170336`, `-172854`) and 36.5 here; preparing on the drive 6.8, 6.9, 5.9 and 6.9
  ms, on the walk 4.8, 4.8, 4.5 and 5.0; the slowest window 23.5, 26.0, 24.8 and 21.7 fps, and 22.8 in
  `play-20261203-154135`. So no figure says it got worse, and none says the slowest window did not: it is the
  lowest of the five by 1.1 fps. A control is the revert of 70575d5.
- What it leaves: the driver's mapping call for a page (up to 35 to 39 ms in both runs) and the lock of the
  memory's state, which the residency holds across its calls of the driver and which every mapping, unmapping
  and placing takes. Both are counted now, a second, in the line this issue added.

## 15. A first touch of title memory takes up to a frame (issue 18 of the fork, branch `first-touch-mapping`)

The question: on the drive 15 pages of lazy title memory are made a frame, and single makings take 24 to 46 ms:
the driver's mapping call up to 39 ms, the wait for the lock of the memory's state (`Um::state`) up to 46 ms. The
drive's slowest windows are the seconds in which this is worst (section 14). What do the two wait for?

### Read in source, and in a trace already there (no run)

- `Um::state` is held across calls of the driver by `um::map` (the mapping call, `Um::show_as`), by the
  unmapping (`Um::hide`) and by the residency's batches. `lazy::make` takes it only to read the pool's entry. So
  a wait for it is a wait behind a call of the driver that someone else is in: the second suspect follows from
  the first.
- The driver's mapping call for a page of a paged pool with CPU access (`radv_amdgpu_winsys_bo_alias_map`)
  takes the driver's lock (`um->lock`), waits for the page's copy only if the page moved whole (a page that has
  a copy on the card beside its own frame sets no such wait), takes the copy on the card away if there is one
  (GPU addresses pointed back, `GEM_VA` calls), and maps the frame (`mmap`).
- `um->lock` is held across `GEM_VA` calls by: a move's swap (the pointing of GPU addresses, 3 to 4 ms a copy
  on the drive by the driver's own line, 4 to 9 ms at the longest call, 63 once), every unmapping of title
  memory (`radv_amdgpu_winsys_bo_alias_unmap`, about 150 a frame on the drive), the flush of pending ranges, and
  the taking away of copies.
- The trace of 2026-12-02 (`local/perf/wine-trace-20261202-011018.log`, before the copies; events of 5 ms and
  more): 128 mapping calls with an address took 5 ms and more, 19 ms at the median, 95 of them on the title's
  main thread. In 126 of the 128 the calling thread made no slow system call of its own meanwhile, neither
  `mmap` nor an `ioctl` of the driver: it waited in user space, which here is a lock. What other threads did
  for most of such a call's time: a recording thread in `amdgpu_gem_create_ioctl` (60 of 122), the swap chain's
  and the fence thread's waits (59, 42), a DirectStorage thread in a fault on a driver page waiting for the
  shared reservation (30), the submitting thread in `amdgpu_gem_va_ioctl` (17), others in it (27). [inference:
  the mapping call waits for `um->lock` while its holder stands in a `GEM_VA` call, which waits for the
  reservation all unified memory shares while a buffer is created or a submit runs. The trace has no holder of
  a user lock, and it is of the build before the copies.]

### Built: the driver's lock by who takes it (`patches/mesa.patch`, winsys only)

- Every taking of `um->lock` names its place (a map, an unmap, a flush, copies taken away, a move's frames, a
  move's swap, a settle, a mirror, others), and the driver's line of every 10 s is followed by one that gives
  for each: takings, ms waited, ms held, the longest wait and hold. Of the maps' holds: the taking away of
  copies and `mmap`, total and longest.
- The pipeline cache key is as it was (`./setup.sh mesa` built without a word; no shaders or pipelines are made
  again).

Checked offline: Mesa builds; both card tests pass on the new driver and the line prints.

What the run should show (one normal run; the figures were never taken), in the lines of the drive:

| Figure | Expected | What it decides |
|---|---|---|
| A map's longest wait for the lock | 20 ms and more in the 10 s lines of the drive [inference from the trace] | that the mapping call's time is this lock |
| A map's own hold; `mmap` and the copies taken away at the longest | a few ms at most | if these are long instead, the call's time is its own work (the kernel's `mmap`, or `GEM_VA`) and the trace is next |
| The place with the longest hold | an unmap or a flush at 20 ms and more [inference]; a move's swap 4 to 9 ms | which holder to take the `GEM_VA` calls out from under the lock of, or to make rarer |
| Unmaps a frame and their hold | about 150 a frame, well under 0.1 ms each on average | whether the long hold is one call in thousands |

### The run with the driver's lock line (`play-20261203-175403`, go 16:56:18 UTC)

26 windows, 30.1 fps, 33.6 ms a frame; the slowest windows 24.6 to 25.5 fps, on the drive. The lock's line comes
every 10 s: eight of the walk (to 16:57:34), five of the drive. In 10 s: takings, ms waited, ms held; then the
longest wait and the longest hold in ms. Ranges over the lines of each half.

| Who takes the driver's lock | Walk | Drive |
|---|---|---|
| A map | 12,300 to 16,100; 8 to 93; 14 to 24; 2 to 24, under 1 | 36,000 to 48,600; 412 to 776; 62 to 79; 19 to 41, 0.7 to 2.8 |
| An unmap | 2,100 to 2,700; 3 to 114; 12 to 17; 3 to 21, under 2 | 8,500 to 12,000; 216 to 579; 47 to 66; 14 to 42, under 2 |
| A flush (at a submit) | 310 to 511; 16 to 137; 136 to 267; 3 to 36, 3 to 38 | 646 to 698; 105 to 320; 433 to 637; 11 to 36, 36 to 54 |
| Copies taken away | 29 to 288; 2 to 375; 71 to 376; 2 to 27, 3 to 8 | 308 to 968; 298 to 1,880; 641 to 1,504; 36 to 44, 7 to 26 |
| A move's swap | 10 to 25; 0; 33 to 67; 0, 3 to 10 | 21 to 33; 0; 73 to 178; 0, 7 to 21 |

Of the maps' holds, in 10 s: `mmap` 6 to 49 ms, 2.8 ms at the longest; taking copies away under 1 ms.

Against what was expected:

| Figure, on the drive | Expected | The run |
|---|---|---|
| A map's longest wait for the lock | 20 ms and more | 19 to 41 ms in every line: held |
| A map's own hold; `mmap` at the longest | a few ms at most | 2.8 ms: held. The mapping call's time is the wait for this lock |
| The place with the longest hold | an unmap or a flush at 20 ms and more | a flush, 36 to 54 ms in every line of the drive and 31 to 42 in four of eight of the walk: held for the flush; an unmap holds under 2 ms |
| Unmaps and their hold | about 150 a frame, short | about 30 to 40 a frame, 6 microseconds each; they wait, 14 to 42 ms at the longest |

- Not expected: the taking away of copies holds the lock longest in sum, 1.4 to 1.5 s of every 10 s on the
  drive, 1.5 ms a call at 77 to 97 calls a second. Read in source: a copy taken away points the page's GPU
  addresses back (`radv_amdgpu_um_reshow_pool`), and that walks every range shown to the card, of every pool,
  to find those of the one page. The calls come one page at a time (`residency::collapse`), most of them for a
  write of ours through the pool window (65 to 100 a second on the drive by the residency's line).
- Not expected either: how many maps there are, 3,600 to 4,900 a second on the drive (120 to 160 a frame). Most
  are the title's views mapped lazily (`um::map`), which only note the view; each takes the lock all the same
  and holds `Um::state` while it waits for it.
- The lock is held 2.2 to 2.4 s of every 10 s on the drive, and the threads that want it wait 2.3 to 3.4 s of
  every 10 s together.
- So a first touch that takes a frame is a mapping call that waits behind a flush of 36 to 54 ms; and the
  waiting in sum is behind the copies taken away.
- What makes a flush that long is not in this run. A flush writes the ranges mapped since the last submit into
  the card's page tables, a `GEM_VA` call each, 0.6 to 0.9 ms a flush on average. [inference from the trace of
  2026-12-02: single `GEM_VA` calls of the submitting thread took up to 30 ms there (217 over 1 ms), and three
  quarters of the slow ones ran while a recording thread stood in `amdgpu_gem_create_ioctl` (302 creates over
  1 ms, 8.7 ms at the median). RADV makes every buffer that is not shared between processes "always valid"
  (`RADEON_FLAG_PREFER_LOCAL_BO`), which is created under the reservation that the unified memory pages and
  every `GEM_VA` call share. So a buffer created in play, a texture block for one, would hold up the flush, the
  mapping calls behind it, and CPU faults on driver pages. Not measured on this build.]
- A flush runs on the thread that submits: 36 to 54 ms of it is a submission that late.

### The traced run: what a long flush is (`play-20261203-180645`, go 17:08:49 UTC)

`local/perf/wine-trace-20261203-170648.log`, 124 s from the go mark, the walk its first 60 s. The trace script
(under `local/`, not in git) names the driver's functions as they are now and prints a flush of 5 ms and more
with its `GEM_VA` calls, a buffer made in 1 ms and more with its size, domains and flags, and a fence wait of
1 ms and more inside a GEM call. Frame figures of a traced run do not compare with the others.

- Flushes of 5 ms and more: 14 on the walk (29.7 ms at the median, 41.2 at the longest), 86 on the drive (9.0,
  53.1); 36 of 20 ms and more. They run on vkd3d's queue thread, `victory-submit` and the uploads thread.
- 27 of the 100 made no `GEM_VA` call: they waited for `um->lock` behind another thread's flush.
- The others made 115 `GEM_VA` calls at the median on the drive, 917 at the most. One call took up to 25.5 ms; in
  11 of the drive's 86 one call is half the flush or more.
- No fence wait inside any GEM call: the calls wait for a lock of the kernel, not for the card.
- Buffers made in 1 ms and more: 150. Of the texture thread, 53 of 64 MB (GTT, CPU access, always valid:
  `pool::staging`), 0.7 a second on the drive, 2.8 ms at the median, 10 of 20 to 31 ms. Of the recording threads,
  97 of 16 to 640 KB (VRAM or GTT, write combined, not always valid; command memory that grows [inference]),
  8.3 ms at the median on the drive.
- A 64 MB buffer holds the others up, by the times: at +109.145 s one took 26.6 ms, and three `GEM_VA` calls on
  three threads took 23.2 ms each and returned with it. 13 of the 54 `GEM_VA` calls of 10 ms and more end with
  such a making, and 4 of the 36 long flushes hold one.
- Why they are made in play, from the game's log: the staging pool's blocks go from 704 to 1,920 MB and back
  within the drive with 53 to 81 MB held. A piece rests 5 s before it is used again, so the blocks in use follow
  what was uploaded in the last 5 s, and the pool kept two empty ones (issue 9 of the fork is the same blocks).
- Most long waits have no 64 MB buffer in them: several small makings, `GEM_VA` calls and a CPU fault's wait for
  the reservation end together. Who holds the lock there is not in this trace.

### Built: an emptied block of staging buffers stays for a while (`pool.rs`)

`Pool::lingering`: empty blocks past those kept stay until they have been empty for `STAGING_LINGER`, at most
`STAGING_LINGERING` of them. The texture pool is as it was. Checked by `pool::tests::
an_emptied_block_lingers_before_it_goes`; `victory-gpu` fails its known 6; the card test passes. First with 20 s
and 30 blocks, then with 120 s and 40 (2.6 GB at the most).

Expected of the traced run with 20 s: 64 MB makings near none after the drive's start, the blocks steady, near
no `GEM_VA` call of 10 ms and more that ends with one; long flushes fewer by a few.

### The second traced run: who the threads wait for (`play-20261203-181929`, go 17:21:27 UTC)

`local/perf/wine-trace-20261203-171930.log`, 128 s from the go mark. New in the script: the kernel stack of a
thread of the game that goes off the processor inside a GEM call and comes back 3 ms and more later.

| Figure, go to end | The trace before | This trace | Expected |
|---|---|---|---|
| 64 MB buffers made in 1 ms and more | 53 | 28 | near none after the drive's start |
| Of those, 20 ms and more | 10 | 3 | near none |
| On the walk | 9 | 2 | near none |
| Staging blocks, walk | 704 to 960 MB | 832 to 960 MB | steady |
| Staging blocks, drive | 768 to 1,920 MB, back and forth | 1,600, 2,112, 2,368 MB | up once, then steady |

- Wrong for the drive: 20 of the 28 came in 9 s at its start and 7 near its end. The pool held 2,496 MB at the
  go mark, from loading, gave 1.5 GB back on the walk after the 20 s and made them again.
- The lock the threads wait for is the reservation of the title's address space on the card (`__ww_mutex_lock`
  under `drm_exec_lock_obj`). Every `GEM_VA` call takes it, and so does every buffer made
  (`amdgpu_gem_object_open`) and closed (`amdgpu_gem_object_close`), always valid or not: 87 sleeps in `GEM_VA`
  (26 ms at the median), 68 in a making (21 ms), 31 in a close (22 ms).
- Threads of a frame (recording, `victory-submit`, vkd3d's queue, the title's main thread, late work) waited
  15 ms and more for it 119 times, 4.1 s in sum. Matched against who was off the processor inside a GEM call for
  more than half of the wait:

| The holder | Waits |
|---|---|
| Nobody asleep: the holder ran, or is not a thread this trace shows | 78 |
| A thread taken off the processor inside a `GEM_VA` call (the residency's thread 8, late work 7, the queue 4) | 24 |
| A `GEM_VA` call that waits for room in the kernel's pool of command memory for page table updates (`drm_suballoc_insert` under `amdgpu_vm_sdma_prepare`) | 13 |
| A making that waits for the device file's mapping lock (`unmap_mapping_pages`) | 3 |
| A 64 MB staging block | 1 |

- The residency's thread, below normal priority, was off the processor inside a `GEM_VA` call 17 times for 200
  to 640 ms; what ran in its place is not in the trace. [inference: its priority; the trace's own load may have
  a part.]
- The kernel's pool was full 43 times (10 ms at the median, 80 at the longest), 41 of them on the drive.

### Built and run: 120 s for the staging blocks, the residency's thread at normal priority (`play-20261203-191915`, go 18:21:10 UTC)

One run without the trace for both. Expected: the drive's frame time the same or a little lower; the slowest
window at the upper end of the day's 22 to 26 fps; the blocks steady near 2.5 GB; a map's longest wait on the
drive lower in most lines; fewer lines with a flush over 30 ms; preparing not higher.

| Figure | `play-20261203-175403` | This run | Expected |
|---|---|---|---|
| Fps; the slowest window | 30.1; 24.6 | 29.5; 21.9 (at 11,200 draws) | the upper end of 22 to 26 |
| Draws a frame | 9,481 | 9,920 | the route |
| Walk, ms a frame at 9,500 draws | 31.8 | 31.7 | the same |
| Drive, ms a frame at 9,500 draws | 35.0 | 36.1 | the same or lower |
| Preparing, ms a frame | 5.73 | 5.93 | not higher |
| Staging blocks | 768 to 2,112 MB | 2,432 MB; 2,304 to 2,368 in the last 20 s | steady near 2.5 GB: held |
| A map's longest wait, the drive's lines | 19 to 41 ms | 11 to 40 ms | lower: not so |
| A flush's longest hold, the drive's lines | 36 to 54 ms | 31 to 55 ms | fewer over 30: not so |
| Waited behind copies taken away, the drive, in 10 s | 298 to 1,880 ms | 322 to 2,204 ms | not said |

(Frame time at 9,500 draws: the 5 s windows, each moved by 1.2 ms for 1,000 draws; windows 1 to 12 the walk,
13 to 25 the drive. The `texture_late` and page move lines of this run were not read.)

- The frame and the driver's lock did not move with either change. The blocks are steady, at about 1.5 GB more
  RAM held than the pool had at its low points.
- The staging change stays (the user's word): it does what the trace asked of it, and nothing wrong was seen;
  the slowest window is 0.1 fps under the day's range, at the most draws of the run.
- The priority change is out: `docs/tried/residency-normal-priority.patch`. No figure of this run speaks for it.
- What is left is the largest in sum of the lock's line: the copies taken away, 1.1 to 2.2 s waited in every
  10 s of the drive, each a walk over every range shown to the card.

### Built: a copy is taken away without the walk over every shown range (`patches/mesa.patch`, winsys only)

From the driver's lines of `play-20261203-191915`, in 10 s of the drive: 683 to 994 copies taken away under
1.2 to 1.7 s of the lock held, and 745 to 924 pages moved in 32 to 36 batches with 125 to 144 ms "pointing GPU
addresses at the new frames"; 4,400 to 5,300 `GEM_VA` calls for both, 2.7 a page. A batch walks the shown
ranges once, a copy taken away once for each page. [inference from those figures: a walk is about 1.4 ms and a
`GEM_VA` call about 0.05 ms; the walk was not timed by itself.]

- Each buffer keeps the ranges that show it, by where in it they begin (`um_shown_by_offset`, a second tree
  node in each range), and the longest such range ever put in (`um_shown_longest`).
- `radv_amdgpu_um_reshow_pool` reads the pool's ranges from `low - um_shown_longest` to `high` and no others.
  The same `GEM_VA` calls are made, in the order of the pool's offsets.
- Every put and take of a shown range goes through `radv_amdgpu_um_shown_link` and `_unlink`. A buffer that
  goes drops its ranges from its own tree, not by a walk over all.
- Without `keep` (ranges not kept, the title's aliases walked) nothing changes.
- Checked: the two card tests pass (`pages_move_between_ram_and_card_with_their_bytes`,
  `pages_get_a_copy_on_the_card_and_lose_it`: the card reads what the CPU wrote after a copy went);
  `victory-gpu` fails its known 6. The pipeline key is unchanged.

Expected of the run, beside `play-20261203-191915`, on the drive in 10 s:

| Figure | The run before | Expected |
|---|---|---|
| Copies taken away: ms the lock is held | 677 to 1,689 | under 200 |
| Copies taken away: ms waited behind others | 322 to 2,204 | under 500 |
| A map: ms waited | 275 to 760 | less than half |
| A move's swap: ms held | 117 to 151 | lower |
| A flush's longest hold | 31 to 55 ms | the same: not this change |
| Frame time at 9,500 draws, drive | 36.1 ms | the same or a little lower |
| The slowest window | 21.9 fps | not lower |

### The run with the index (`play-20261203-193128`, go 18:33:29 UTC)

23 windows (the drive ended 10 s early), 29.3 fps, 34.6 ms a frame at 10,003 draws. Seven lines of the driver's
lock on the walk, four on the drive; the figures of the drive's lines, in 10 s:

| Figure | `play-20261203-191915` | This run | Expected |
|---|---|---|---|
| Copies taken away: takings; ms the lock is held | 394 to 1,445; 677 to 1,689 | 393 to 1,244; 482 to 1,072 | under 200: not so |
| The same for one taking | 1.2 to 1.8 ms | 0.9 to 1.2 ms | |
| Copies taken away: ms waited | 322 to 2,204 | 308 to 1,956 | under 500: in one line of four |
| A map: ms waited | 275 to 760 | 288 to 1,125 | less than half: not so |
| A move's swap: ms held | 116 to 151 | 103 to 139 | lower: a little |
| A flush's longest hold | 31 to 55 ms | 28 to 71 ms | the same |
| Walk, ms a frame at 9,500 draws | 31.7 | 31.9 | |
| Drive, ms a frame at 9,500 draws | 36.1 | 36.4 | the same or lower: the same |
| The slowest window | 21.9 fps | 20.6 fps (at 11,700 draws) | not lower: lower |
| Preparing, ms a frame, mean and median | 5.93, 5.52 | 6.55, 5.70 | |
| Staging blocks | 2,304 to 2,432 MB | 2,368 to 2,496 MB | |

- The expectation was wrong, and the inference it stood on: the walk was about 0.4 ms of a copy taken away, not
  1.4. About 1 ms is left for one, with the same `GEM_VA` calls as before (4,000 to 5,600 in 10 s, for these and
  the moves). A page pointed at its frame in a batch of moves costs 0.13 ms ("pointing GPU addresses", 98 to
  131 ms for 630 to 1,024 pages), so the calls of a copy taken away take about eight times as long as the same
  calls in a batch. [inference: a batch runs with the title's submits held off, a copy is taken away beside
  them, and its calls wait for the reservation as every other `GEM_VA` call of the traces does. Not measured.]
- No figure of the frame got better. The slowest window is the lowest of the day; its 10 s line of the lock
  has the most maps of any line (53,700, 1,125 ms waited) and a flush that held the lock 71 ms.
- The user saw more flicker and more texture faults in this run than before.

### The index is out (`docs/tried/radv-shown-index.patch`)

Looked into after the user's report, no run:

- The index finds the ranges the walk finds. The driver's own functions (`shown_link`, `shown_unlink`,
  `shown_from`, `shown_drop`, copied as they are into a program of their own with `util/rb_tree.c`) were put
  through 3,000,000 random steps over three buffers: ranges shown, dropped and split, several beginning at one
  offset, long ones, a buffer that goes; after each step the ranges of a random stretch by the index and by the
  walk were the same (6.5 million ranges in all), and each buffer's count held.
- The `GEM_VA` calls for one page pointed at a frame are as many as before: 2.7 to 3.2 in the lines of this run,
  2.8 to 3.0 in the run before.
- The game's log has no warning or error that the two runs before do not have.
- Textures shown late, from the go mark to the end (`written_to_shown`, without the menu's line): 17.2 ms in
  `play-20261203-175403`, 23.9 in `play-20261203-191915`, 28.2 here, with one, one and three 5 s intervals over
  50 ms. Inside what earlier days showed (23.5 to 45.9 ms). The other kinds did not move.
- So nothing read or counted ties the faults to the index. What it changes beside the search is when the calls
  are made: a copy is taken away a third sooner. [inference: no cause found; the faults may be the late
  textures of a drive with more draws (10,400 a frame where 9,700 were), or of the staging blocks that stay,
  which the run before had too and for which the user was not asked what he saw.]
- It is out all the same: no figure of the frame got better, the 1 ms left of a copy taken away is the kernel's
  calls, which an index cannot shorten, and the user saw faults. `patches/mesa.patch` is as it was at 84c27eb;
  Mesa is rebuilt, the two card tests pass.
- Settled by the user's eyes, two starts of the game without a measured run: with the index out and the
  staging blocks that stay, still much flicker ("hesitantly less"); with the staging change out too (the code
  of `play-20261203-175403`), the same flicker. So neither change of this section makes it. Where it comes
  from is open: it may have been there before today, or come with something merged earlier (the page made
  before the guards' lock, 70575d5; the tables' marks, 9561dae; upstream's picks) [inference: not looked into].
  The staging change is back in.
- The index is back in (the user's word, after those two starts): the reason of the faults is gone, and what
  the run measured for it stands, 0.9 to 1.2 ms of the lock for a copy taken away where 1.2 to 1.8 were, 482 to
  1,072 ms in 10 s where 677 to 1,689. The waits and the frame did not move with it. `patches/mesa.patch` is as
  at 3f59695; Mesa rebuilt, the two card tests pass.

### The kernel's calls: where they come from, and what the second trace can no longer be used for (no run)

A correction first. The second trace's sleep times are not to be trusted, and what was built on them is
withdrawn: the table of who holds the reservation while a thread of a frame waits, and the residency's thread
"off the processor for 200 to 640 ms inside a `GEM_VA` call". The same trace times every GEM call from entry to
return, and none took more than 29.7 ms (270 of 1 ms and more, none over 100); 157 of the 714 sleeps are longer
than any call they could lie in. [inference: the probe on the scheduler missed wakings, so a sleep ran on to a
later one.] What stands of that trace: the kinds of stack a thread sleeps at (a wait for a reservation in
`GEM_VA`, in a making's `amdgpu_gem_object_open`, in a close; a wait for room in the kernel's pool of command
memory under `amdgpu_vm_sdma_prepare`; a making at `unmap_mapping_pages`), and every figure taken from entry
and return. The priority change was taken out on its run, not on this, and stays out.

From the trace's sums (entry to return, all threads of the game), in 5 s:

| | Walk | Drive |
|---|---|---|
| In `GEM_VA` | 66 to 151 ms | 94 to 307 ms (638 in one) |
| In buffer makings | 16 to 83 ms | 20 to 200 ms |
| In closes | 6 to 27 ms | 6 to 48 ms |
| In submits | 300 to 340 ms | 263 to 312 ms |
| The longest `GEM_VA` of a line | under 5 ms in 9 of 12 lines | 8 to 30 ms in 11 of 13 lines |

So the calls are cheap in sum, about 1.5 ms of a frame on the drive over all threads. What they cost is their
tail: on the drive 37 times in a minute two or more calls of 5 ms and more ended together, or one took 10 ms
and more, the longest of each 10 to 30 ms (2 on the walk). Six of those hold a 64 MB staging block (at 20 s of
staying). For the others the trace shows waiters and no holder.

Where the `GEM_VA` calls come from, from the game's `lazy pages:` line and the driver's lines of
`play-20261203-193128`:

| A second | Walk (61 s) | Drive (51 s) |
|---|---|---|
| Mappings of the title's (a 64 KB page each, a line in the table) | 2,260 | 4,970 |
| Of them shown to the card at once | 1,410 | 3,320 |
| Of them not shown (and shown when first read: 29 in the whole drive) | 850 | 1,650 |
| Pages the title touched (mapped for the CPU) | 157 | 407 |
| Ranges the driver wrote into the card's page tables at a flush | about 720 | 1,500 to 3,100 |
| Pages pointed at another frame (moves, copies taken away) | 20 to 60 | 190 to 200 |

- The title maps and unmaps its own pages 2,300 to 5,000 times a second, and two thirds of those are pages the
  card is to see at once. Each is written into the card's page tables at the next flush.
- Read in source: a paged pool's page is a buffer of its own, so a range is one `GEM_VA` call for each 64 KB
  page and each view of the card (`radv_amdgpu_um_bo_va`), and none is delayed: each call updates the page
  tables itself, a job on the card with command memory from the kernel's pool
  (`amdgpu_vm_sdma_prepare`). How many calls a range takes was not counted.
- Maps wait little on average for the driver's lock (9 to 20 microseconds); what hurts is the longest wait of a
  line, 28 to 70 ms, behind a flush that holds the lock that long. A flush holds it 0.6 to 1.5 ms on average.
  So a flush is long when one of its kernel calls is, and the question is who holds the reservation then.
- [inference, not measured: page table updates that take a mapping away wait for the card's work that still
  uses the address space, so their jobs pile up for a frame; the kernel's pool for their command memory (1 MB)
  fills, and the next `GEM_VA` sleeps in it with the reservation held, for up to a frame. The stack is in the
  trace 43 times, 41 on the drive; its times are not usable. The first trace's "no fence wait inside a GEM
  call" does not speak against it: the pool waits by `dma_fence_wait_any_timeout`, which that probe does not
  see.]

The trace script is changed for this (under `local/`, not in git): the scheduler probes are out; a GEM call and
a submit print how long they waited for a reservation (`drm_exec_lock_obj`) and for the pool
(`amdgpu_sa_bo_new`), both from entry and return, and the calls are counted. A call with a short wait and a
long rest is the holder. One traced run answers who holds; nothing is proposed to build before it.

What could be built, by what the run shows:

| The run shows | Then |
|---|---|
| Holders wait for the pool | the flush's calls delayed (`AMDGPU_VM_DELAY_UPDATE`): the page tables are written in the submit that follows, in one pass; an earlier session found that this made the submit of a batch of moves hold the reservation 5 to 23 ms, so it is a trade to measure, not a sure gain |
| Holders are makings or closes | fewer of them in play: the recording threads' command memory, frames of moves |
| No call of ours holds | the holder is outside the game's calls (an eviction, a worker of the kernel); the script counts buffers moved for other processes |
| Whatever it shows | a map need not wait for a flush: the flush could make its kernel calls outside `um->lock`. It frees the title's threads, not the submit, and every place that points addresses (moves, copies taken away, a buffer that goes) must then be ordered against it: a risk of the card reading a stale frame |

### The third traced run: the holder is a `GEM_VA` call that waits for the kernel's pool (`play-20261203-201026`, go 19:11:55 UTC)

`local/perf/wine-trace-20261203-191028.log`, 125 s from the go mark, with the index and the staging blocks that
stay. (A first start of the script with `kprobe` for the two waits recorded none; with `fentry` they are
there: 290,000 to 330,000 takings of a reservation and 10,000 to 55,000 askings of the pool in 5 s.)

| In 5 s | Walk | Drive |
|---|---|---|
| `GEM_VA` calls | 5,200 to 13,400 | 8,800 to 27,900 (1,800 to 5,600 a second) |
| Askings of the pool for one call | 1.97 | 1.97 |
| Buffers made; closed | 300 to 3,000; 280 to 2,940 | 350 to 2,700; 210 to 2,600 |
| The longest `GEM_VA`; the longest wait for the pool | 0.5 to 15.2 ms; 0.5 to 15.2 ms | 4.7 to 32.1 ms; 4.7 to 29.4 ms |

In 8 of the drive's 12 lines the longest `GEM_VA` call is the longest wait for the pool to the tenth of a
millisecond; in the other 4 it is 1 to 8.5 ms longer.

Calls of 5 ms and more, by what they did most of their time (170 from the go mark):

| | Walk | Drive |
|---|---|---|
| A `GEM_VA` waits for the pool, the reservation held | 7, 66 ms | 45, 543 ms, 29.4 at the longest |
| A `GEM_VA` waits for the reservation | 8, 58 ms | 40, 561 ms |
| A making waits for the reservation | 7, 75 ms | 40, 539 ms |
| A making's own work (a 64 MB staging block in 13 of 15) | 0 | 15, 341 ms, 32.6 at the longest |
| A close, a submit wait for the reservation | 0 | 5 and 2, 105 ms |

Stalls (two or more such calls that end within 3 ms, or one of 10 ms and more): 6 on the walk, 50 on the drive.
In 41 of the 56 a `GEM_VA` call waits for the pool; in 13 a staging block is made; 2 show waiters only.

- The inference of the section before holds: the holder is a `GEM_VA` call that sleeps in `amdgpu_sa_bo_new`
  with the reservation of the title's address space held, and every other `GEM_VA`, making, close, submit and
  CPU fault on a driver page waits behind it. 104 calls waited 1 ms and more for the pool (5.3 ms at the
  median, 701 ms in sum), 94 of them on the drive: 62 on `victory-submit`, 23 on vkd3d's queue thread.
- 84 of the 104 lie in a flush of 5 ms and more, and it goes with how many calls the flush makes:

| `GEM_VA` calls of a flush (of the 133 of 5 ms and more) | Flushes | With a wait for the pool | The flush, median and longest |
|---|---|---|---|
| None (it waited for `um->lock`) | 33 | 0 | 9.9, 36.0 ms |
| 1 to 149 | 12 | 3 | 6 to 7, 31.8 ms |
| 150 to 299 | 40 | 7 | 5.7, 26.9 ms |
| 300 to 599 | 39 | 23 | 19.4, 37.0 ms |
| 600 and more | 9 | 8 | 30.0, 54.6 ms |

- A call asks the pool twice (the old mapping cleared, the new one written, a job each). [inference, the
  kernel's source not read here: the pool is 1 MB and a job's command memory 1 KB and more, given back when the
  job has run, which waits for the card's work in flight; so some 300 calls at once fill it, and the caller
  waits for the card, a frame at most.]
- The staging blocks: 1,920 MB from the go mark to +70 s, then 2,816 MB: 13 blocks made in 2.4 s as the drive
  passed the peak of loading, 20 to 33 ms each with the reservation held. The 120 s keep the blocks; they do
  not help the first time more are needed than ever before.
- No buffer was moved for another process.

What follows for building (nothing built yet):

- Delaying the flush's calls into the submit does not help: the kernel makes the same jobs there, from the
  same pool. [inference from the kernel's source as remembered.]
- The flush's calls spread over the frame: a thread of the driver writes the ranges as they are noted, some
  tens at a time, and the flush at a submit writes what is left. No flush then makes 300 calls at once. Whether
  the pool then stays below full is not known before a run: the same calls are made in a second.
- Fewer calls: each 64 KB page is a buffer of its own and a call of its own; fewer pages shown at once would
  need to know which the card reads.
- The kernel's pool made larger is one line of the kernel (`AMDGPU_IB_POOL_SIZE`), for someone who builds
  theirs.
- The staging blocks made in smaller pieces, or not under the shared reservation, for the burst at a new peak.

### Built: the ranges of a flush are written ahead by a thread of the driver (`patches/mesa.patch`, winsys only)

- `radv_amdgpu_um_ahead_thread`: when 32 ranges are noted for the card's page tables (`RADV_AMDGPU_UM_AHEAD`),
  the thread is woken and writes what is noted, as a flush would, under `um->lock`. The flush at a submit
  writes what is left. The same `GEM_VA` calls in a second, some tens at a time, not 300 to 900 at a submit.
- It is started by the first winsys that flushes and ends with it (`radv_amdgpu_um_release`).
- The driver's lock line has its takings: "ranges written ahead".
- Checked: the two card tests pass, `victory-gpu` fails its known 6. The pipeline key is unchanged.

Expected of the run (no trace), beside `play-20261203-193128`, in the drive's 10 s lines:

| Figure | The run before | Expected |
|---|---|---|
| A flush: the longest hold of the lock | 28 to 71 ms | under 15 ms in most lines |
| A flush: ms held | 419 to 1,064 | a third or less; the rest under "ranges written ahead" |
| A map: the longest wait | 28 to 70 ms | lower in most lines |
| Ranges written ahead: the longest hold | none | a few ms; a line with 20 ms and more says the pool still fills |
| Drive, ms a frame at 9,500 draws | 36.4 | the same |
| The slowest window | 20.6 fps | above 22 |

Not known before the run: whether the kernel's pool stays below full when the calls are spread. If it does
not, the wait moves from the submit's thread to this one, which still holds the reservation while it sleeps.

### The run with the thread that writes ahead (`play-20261203-202114`, go 19:23:20 UTC)

25 windows, 31.0 fps, 32.6 ms a frame at 8,728 draws: a lighter route than the run before (8,950 draws a frame
on the drive where 10,400 were). Eight lines of the driver's lock on the walk, four on the drive; the drive's:

| Figure, in 10 s | `play-20261203-193128` | This run | Expected |
|---|---|---|---|
| Ranges written ahead: takings; ms held; the longest hold | none | 16 to 71; 59 to 210; 29 to 39 ms | most of the ranges; a few ms |
| A flush: takings; ms held | 681 to 719; 419 to 1,064 | 649 to 761; 346 to 546 | a third or less: not so |
| A flush: the longest hold | 28 to 71 ms | 4 to 38 ms | under 15 in most lines: in one of four |
| A map: the longest wait | 28 to 70 ms | 29 to 39 ms | lower in most lines: not so |
| Copies taken away: ms held | 482 to 1,072 | 439 to 1,044 | |
| Walk, ms a frame at 9,500 draws | 31.9 | 31.6 | |
| Drive, ms a frame at 9,500 draws | 36.4 | 35.3 | the same |
| The slowest window | 20.6 fps | 25.2 fps | above 22: held, on a lighter route |
| Staging blocks | 2,368 to 2,496 MB | 2,304 to 2,496 MB | |

- The thread took over little: it was woken 16 to 71 times in 10 s of the drive, where 650 to 760 flushes ran.
  It is woken when 32 entries are noted, and an entry is a range of any length: the flushes at a submit, 70 a
  second, mostly come first, and a burst of some hundred pages is one entry.
- When it ran it met the same wait: its longest hold is 29 to 39 ms in each line of the drive.
- So the expectation was wrong in its premise. Woken by pages and not by entries the thread would run for the
  bursts, and they would fill the pool on it: a burst of 600 pages asks 1.2 MB of a pool of 1 MB [inference
  for the sizes] and must be written before the next submit. Spreading helps only what is not a burst.
- The frame's figures are the best of the day at the same draws, by 0.6 ms on the drive, on a route with a
  seventh fewer draws; they are not laid to this change.
- What is left to try for the bursts is their source: fewer pages shown to the card. Of the pages not shown at
  once (1,650 a second on the drive) the card read 29 in the whole drive of the run before; whether those shown
  at once because the card once read their address are read again before the title unmaps them is not counted.
- The user saw less flicker in this run than in those before; nothing measured says why, and the route was
  lighter.
- The thread is out (`docs/tried/radv-write-ahead-thread.patch`): it wrote a small part of the ranges and met
  the wait it was to avoid. `patches/mesa.patch` is as at 3750023; Mesa rebuilt, the two card tests pass.

### Built: staging blocks of 16 MB (`pool.rs`)

A pool has its own block size now (`Pool::block`); the texture pool keeps 64 MB, the staging pool takes
`STAGING_BLOCK`, 16 MB, and cuts pieces up to a whole block (a piece over 16 MB gets a buffer of its own, as
one over 32 MB did). Up to 160 emptied blocks stay for the 120 s, the 2.6 GB of before.

- Why: a block is made with the reservation of the title's address space held for as long as its bytes take.
  13 blocks of 64 MB in 2.4 s took 20 to 33 ms each in the third trace. The bytes are the same; a making is a
  quarter as long, four times as often.
- Checked: `pool::tests::a_pool_of_smaller_blocks_holds_a_piece_of_a_whole_one`; `victory-gpu` fails its known
  6 (336 pass); the two card tests pass.
- Expected of a run without the trace: no figure of the frame or of the driver's lock line moves by this; the
  staging line steps by 16 MB and holds its level. Only a trace shows a making: under 10 ms each where 20 to 33
  were, as many MB in sum. Not known: how many pieces lie between 16 and 32 MB and now get a buffer of their
  own.

### The run with staging blocks of 16 MB (`play-20261203-203925`, go 19:41:26 UTC)

24 windows, 29.9 fps, 33.8 ms a frame at 9,327 draws. Without the thread that wrote ahead.

| Figure | `play-20261203-193128` | `play-20261203-202114` (with the thread) | This run | Expected |
|---|---|---|---|---|
| Walk, ms a frame at 9,500 draws | 31.9 | 31.6 | 31.5 | the same |
| Drive, ms a frame at 9,500 draws | 36.4 | 35.3 | 36.5 | the same |
| The slowest window | 20.6 fps | 25.2 fps | 24.9 fps | |
| Draws a frame on the drive | 10,400 | 8,950 | 9,570 | the route |
| Staging blocks | 2,368 to 2,496 MB | 2,304 to 2,496 MB | 2,176 MB, 2,240 from 19:42:44 | holds its level: held |
| A flush: the longest hold, the drive's lines | 28 to 71 ms | 4 to 38 ms | 30 to 44 ms | the same |
| A map: the longest wait, the drive's lines | 28 to 70 ms | 29 to 39 ms | 29 to 43 ms | the same |

As expected nothing of an untraced run moved; four blocks (64 MB) were made in play. No warning the runs before
do not have. A making's length was not measured (no trace).

### Read: why two thirds of the title's mappings are shown to the card at once (`docs/RESEARCH-SHOWN-AT-ONCE.md`)

Read by a subagent in source and in the last two logs, its citations not checked line by line. In short:

- A mapping is shown at once when its title address has its bit in `WANT` (`lazy.rs`). The bit is set by
  anything of ours that says the card reads there by address, is not cleared by an unmap, and goes only with
  the reservation. In play the set is full: 0 and 29 pages were revealed in the last two runs while 3,000 a
  second were shown at once.
- The set is wider than what the card reads: a root view wants up to 1 GiB onward, a lookup of one byte of an
  in-place buffer wants to the buffer's end, a descriptor wants its range once and for good.
- No counter says how many shown pages the card reads before the title unmaps them. Bounds: the title's CPU
  touches at most 12 % of them; the card was asked to read at most 13 to 19 % lately [inference from the
  residency's line, which counts too few readers].
- Clearing the bit at an unmap is not safe: bindless view records, typed host views and the directory say it
  once and read on, and the card's own ray-tracing node test says nothing.
- Its order: counters for one session (shown pages by who wanted them, and by whether they were asked for or
  touched before their unmap); then a page at a wanted address shown when it first gets content, not when it
  is mapped (1,000 to 2,500 pages a second fewer [inference]); then the widest sources of `WANT` narrowed.

### Built: counts of the pages shown to the card, on the `lazy pages:` line (measuring only)

- `want` and `want_onward` take who asks (`lazy::Who`: a root buffer onward, a descriptor table, an in-place
  buffer refreshed, a write of the card, the directory, a view record, a lookup onward, a lookup, geometry, a
  mirror asked for). The first to want an address is kept for its page.
- A page shown at once is counted by who first wanted its address.
- A shown page is counted at its unmap: asked for while it was mapped (any `want` that named it since its
  bind; of `want_onward` the first 4 MB cell only, so a root buffer read further on counts as not asked),
  only touched by the processor, or neither; and by how long it was mapped: under 15 ms, under a second,
  longer.
- Checked: `victory-gpu` fails its known 6, `victory-hle` its known 5, the two card tests pass.

What the run should say, no figure of the frame expected to move: of the 3,000 to 3,300 pages a second shown at
once on the drive, which askers hold most of them, and how many are unmapped again without the card having
been told to read them. Many of "neither" under one source says that source is too wide; "neither" all over
says that showing at first content is worth building. A share of "asked for" near all says there is nothing to
take here.

### The run with the counts (`play-20261203-205207`, go 19:54:13 UTC)

24 windows, 30.4 fps; 31.3 ms a frame on the walk and 35.6 on the drive at 9,500 draws, the slowest window
23.2 fps: as the runs before. From the `lazy pages:` lines at 19:54:09, 19:55:09 and 19:56:11, a second:

| | Walk (60 s) | Drive (62 s) |
|---|---|---|
| Mappings | 2,239 | 4,725 |
| Shown at once; not shown; shown when first read | 1,380; 860; 1 | 3,084; 1,641; 2 |
| Pages touched by the title | 141 | 425 |
| Shown at once, first wanted by a root buffer onward | 94 % | 91 % |
| Shown at once, first wanted by a view record | 6 % | 9 % |
| Shown pages unmapped: asked for while mapped | 879 (63 %) | 1,502 (49 %) |
| Shown pages unmapped: only touched by the processor | 0 | 0 |
| Shown pages unmapped: neither | 508 (37 %) | 1,578 (51 %) |
| Shown pages unmapped after under 15 ms; under a second; longer | 0; 784; 604 | 0; 1,000; 2,080 |

- Nine in ten pages shown at once lie at an address that a root buffer's stretch onward wanted first
  (`want_onward`, up to 1 GiB from a root view's address). No other asker but the view records comes first for
  any page.
- Half of the shown pages on the drive are unmapped again without any reader having named them while they
  were mapped: 1,578 a second. That is an upper bound of what need not be shown: a root buffer read past its
  first 4 MB counts as not asked, and the card's node test asks for nothing.
- No shown page is one the processor touched and nothing asked for; none is unmapped within a flush's time.
  So the shown pages are not the title's own writes. [inference: they are streamed data, written through the
  pool windows and then mapped where the card reads it.]
- What this allows: the stretch onward is the one source worth narrowing. How far past a root view's address
  the card reads is not known from this; a narrower stretch that is wrong shows as zeros or stale bytes on
  screen, not as an error.

### Built: the stretch onward of a root view's address is 64 MB (`VICTORY_ONWARD_MB`)

`lazy::want_onward` wants 64 MB from a root view's address where it wanted up to 1 GiB; `VICTORY_ONWARD_MB=1024`
in `run.conf` is as it was (4 to 1024). A trial for the user's eyes: nothing read says how far the card reads
past such an address.

- Checked: `victory-gpu` fails its known 6, the two card tests pass. Nothing checks what the card reads.
- Expected of the run, beside `play-20261203-205207`, on the drive: fewer pages shown at once than 3,084 a
  second, by up to the 1,578 that nothing asked for; more shown when first read than 2 a second (addresses
  that others ask for and the stretch no longer covers); the frame's figures the same. A page past the
  stretch that the card reads and no one names shows as geometry or a texture that is missing or wrong:
  the user's eyes are the check.
- If it looks right: narrower still, then a traced run for the stalls.

### The run with the 64 MB stretch (`play-20261203-210227`, go 20:04:20 UTC)

26 windows, 30.3 fps, 33.2 ms a frame. Beside the two runs before it, which had the same driver and the same
staging blocks; the drive, lock figures in the 10 s lines:

| Figure, drive | `play-20261203-203925` | `play-20261203-205207` | This run | Expected |
|---|---|---|---|---|
| Mappings; shown at once, a second | | 4,725; 3,084 | 4,201; 2,570 | fewer by up to 1,578: fewer by 514 |
| Shown at once, first wanted by a root buffer onward | | 91 % | 83 % | |
| Shown when first read, a second | | 2 | 35 | more: held |
| Shown pages unmapped that nothing asked for, a second | | 1,578 (51 %) | 1,280 (48 %) | |
| Copies taken away: ms the lock is held; for one | 501 to 1,107; 0.8 to 1.4 ms | 366 to 1,069; 0.8 to 1.1 ms | 16 to 66; 0.04 to 0.06 ms | not said |
| Copies taken away: ms waited | 714 to 2,142 | | 44 to 642 | not said |
| A move's swap: ms held | 106 to 157 | 83 to 127 | 54 to 81 | not said |
| `GEM_VA` calls for a page moved or a copy taken away | 2.7 to 3.2 | 2.7 to 3.2 | 1.6 to 2.1 | not said |
| A map: ms waited | 332 to 547 | | 66 to 288 | not said |
| A flush: ms held; the longest hold | 508 to 779; 30 to 44 ms | 454 to 692; 36 to 44 ms | 344 to 630; 32 to 48 ms | |
| Drive, ms a frame at 9,500 draws | 36.5 | 35.6 | 34.9 | the same |
| The slowest window | 24.9 fps | 23.2 fps | 25.6 fps | the same |

- Pages shown at once fell by a sixth, not by a half: with 64 MB the root buffers' stretches still come first
  for 83 % of them. There are many root views, and their stretches lie one on another.
- Not expected: a copy taken away holds the driver's lock a twentieth as long, 16 to 66 ms in 10 s where 366
  to 1,107 were, and the threads behind it wait a third as long. The pages that lose a copy are ones we write
  through a pool window; fewer of them are shown at a title address now, so taking the copy away has no page
  table to point back [inference from the `GEM_VA` calls a page, 1.6 to 2.1 where 2.7 to 3.2 were].
- A flush's longest hold did not move: the bursts are still there.
- The frame on the drive is the lowest of the day at the same draws (34.9 ms; 35.0 to 36.5 before) and the
  slowest window the highest (25.6 fps); one run.
- What the card read past 64 MB and no one named is not in any figure: the user's eyes.
- The user: barely any flicker, and all of the walk and the drive was there but the text on some signs, not on
  all; it may have been missing in earlier runs too. Noted, not looked into; if it is this change,
  `VICTORY_ONWARD_MB=1024` brings it back.

### Built: the stretch is 16 MB

The default of `VICTORY_ONWARD_MB` is 16; 64 is the setting known to look right. Checked as before (the known 6,
the two card tests). Its run is traced, so its frame figures do not compare. Expected, on the drive:

| Figure | The 64 MB run, the third trace | Expected |
|---|---|---|
| Pages shown at once, a second | 2,570 | lower again |
| `GEM_VA` calls, a second (trace) | 1,800 to 5,600 with 1 GiB | lower by a third and more |
| Stalls where a `GEM_VA` waits for the kernel's pool (trace) | 35 on the drive with 1 GiB | fewer; how many is what the run is for |
| Flushes of 300 `GEM_VA` calls and more (trace) | 48 of the 133 of 5 ms and more | fewer |
| Copies taken away: ms the lock is held in 10 s | 16 to 66 | the same or lower |

The user's eyes again for what is missing.

### The traced run with the 16 MB stretch (`play-20261203-211406`, go 20:15:58 UTC)

`local/perf/wine-trace-20261203-201408.log`, 130 s from the go mark, beside the third trace
(`play-20261203-201026`: the stretch at 1 GiB, staging blocks of 64 MB). The drive:

| Figure, drive | The third trace | This trace | Expected |
|---|---|---|---|
| `GEM_VA` calls a second: least, most, mean | 1,761; 5,580; 4,015 | 2,377; 5,831; 3,649 | lower by a third and more: by a tenth |
| Stalls, and of them a `GEM_VA` that waits for the pool | 50; 35 | 49; 45 | fewer: not so |
| Stalls where a making does its own work | 13 (staging blocks of 64 MB) | 3 | |
| The longest call of each stall, in sum | 854 ms | 577 ms | |
| Calls that waited 1 ms and more for the pool; ms | 94; 631 | 96; 654 | fewer: not so |
| Flushes of 5 ms and more; of 20 ms and more; of 300 `GEM_VA` calls and more | 113; 40; 40 | 96; 35; 46 | fewer: not so |
| Makings of 1 ms and more; the longest | 92; 32.6 ms | 110; 20.1 ms | |

From the game's log, a second on the drive, beside the runs with 1 GiB and 64 MB:

| | 1 GiB (`205207`) | 64 MB (`210227`) | 16 MB (this run) |
|---|---|---|---|
| Mappings | 4,725 | 4,201 | 4,955 |
| Shown at once; share of the mappings | 3,084; 65 % | 2,570; 61 % | 2,781; 56 % |
| First wanted by a root buffer onward; by a view record | 91 %; 9 % | 83 %; 17 % | 66 %; 34 % |
| Shown when first read | 2 | 35 | 113 |
| Shown pages unmapped that nothing asked for | 1,578 (51 %) | 1,280 (48 %) | 1,370 (46 %) |
| Copies taken away: ms the lock is held in 10 s | 366 to 1,069 | 16 to 66 | 19 to 58 |

- The expectation was wrong: with 16 MB the pages shown at once are a tenth fewer of the mappings than with
  1 GiB, and the `GEM_VA` calls a tenth fewer. As the stretch shrinks the view records come first for the
  pages it leaves, and more are shown when first read: the addresses are wanted by more than the stretch.
- The stalls at the kernel's pool are as many as with 1 GiB (45 and 35 on the drive, 96 and 94 calls that
  waited), and as many flushes make 300 calls and more.
- 16 MB brings nothing over 64 MB that a figure shows: the copies taken away were cheap with 64 already.
- The staging blocks of 16 MB do what they were built for: no making of a staging block took 1 ms and more
  on the drive where 15 of 64 MB did, and 3 stalls are a making's own work where 13 were.
- Nearly half of the shown pages are still unmapped without a reader having named them (1,370 a second).
  The stretch is not the way to them: they are at addresses that stay wanted. What is left for them is the
  research's second step, a page shown when it is asked for or first gets content and not when it is mapped.
- The user, of this run: sound cut out a few times, and more flicker and texture faults than with 64 MB. So
  the card reads between 16 and 64 MB past a root view's address what no one else names [inference from what
  the user saw]. The default is 64 MB again.

### Built: a page is shown at its mapping only where the card reads for good or was asked lately (`VICTORY_SHOW_ASKED`)

Until now a page was shown to the card at once wherever anything had ever wanted the address. Now
(`lazy.rs`, `shown_at_bind`):

- At once where one who says it once and reads on wants the address (`STICKY`: a view record, the directory,
  a typed view), as before.
- At once where anything asked in this second or the one before (`RECENT`, two bitmaps taken in turns).
- Elsewhere the page is mapped hidden and shown when something next asks for it (`ask`, `show_run`: the pages
  of a run in one call of the driver; before, a page was shown by a call of its own, and only when its address
  was wanted for the first time). A root view asks for its 64 MB each time it is set, not only the first.
- `VICTORY_SHOW_ASKED=0` in `run.conf` is as it was.
- What it rests on: every reader but those three says so at each use (the research, section 2), and the
  card's node test, which says nothing, reads where the directory or a root view of its dispatch points
  [inference]. A list recorded before the title maps a new page at an address it names, and sent after,
  reads the page that was there before, where it read the new one.
- Checked: `victory-gpu` fails its known 6, the two card tests pass. No test shows a hidden page to the card
  by an ask: the run is the first time that path is taken in play at this rate.

Expected of the run (no trace), beside `play-20261203-210227` (64 MB), on the drive:

| Figure | The run before | Expected |
|---|---|---|
| Shown at once, a second | 2,570 | lower, by up to the 1,280 that nothing asked for |
| Shown when asked for, a second | 35 | some hundreds |
| Shown pages unmapped that nothing asked for | 1,280 (48 %) | near none |
| Ranges the driver writes at a flush, in 10 s | 14,700 to 28,100 | lower by a third |
| A flush: the longest hold | 32 to 48 ms | lower in some lines |
| Preparing, ms a frame | 5.5 to 6.5 | not higher by more than 0.3 (the asks look at more) |
| Frame at 9,500 draws, drive | 34.9 ms | the same |

The user's eyes for geometry, textures and ray-traced shadows that are wrong.

### The run with pages shown when asked for (`play-20261203-212938`, go 20:31:21 UTC)

24 windows, 30.2 fps, 33.5 ms a frame; preparing 6.08 ms a frame (5.90 at the median). Beside the 64 MB run
(`play-20261203-210227`), a second unless said:

| Figure | Walk before | Walk | Drive before | Drive | Expected (drive) |
|---|---|---|---|---|---|
| Mappings | 2,390 | 2,234 | 4,201 | 4,845 | |
| Shown at once; share of the mappings | 1,526; 64 % | 1,238; 55 % | 2,570; 61 % | 2,679; 55 % | lower by up to 1,280: not so |
| Shown when asked for | 9 | 65 | 35 | 144 | some hundreds |
| Shown pages unmapped that nothing asked for | 624 | 468 | 1,280 | 1,377 | near none: not so |
| Ranges the driver writes, in 10 s | 5,000 to 8,700 | 2,900 to 5,600 | 14,700 to 28,100 | 12,200 to 24,700 | lower by a third: on the walk |
| A flush: the longest hold | 3 to 37 ms | 3 to 39 ms | 32 to 48 ms | 4 to 48 ms | lower in some lines: in one |
| A map: ms waited in 10 s | 4 to 57 | 1 to 30 | 66 to 288 | 22 to 263 | |
| Ms a frame at 9,500 draws | 31.7 | 30.7 | 34.9 | 35.7 | the same |

- On the walk a third fewer ranges are written; on the drive a tenth, with a seventh more mappings.
- The expectation was wrong where it mattered: the pages "nothing asked for" are as many. That count takes a
  root view's ask for its first 4 MB only; the rule built here takes it for the whole 64 MB, each time the
  view is set. So those pages lie within 64 MB of a root view in use, and they are shown as before. They
  cannot be told from pages the card reads through that view, and at 16 MB the user saw faults.
- So what is still shown is, as far as this code can know, what the card may read. The count of pages shown
  cannot be cut further from here without knowing how far a shader reads past a root view's address.
- The slowest window 24.8 fps; no new warning in the log.
- The user: more flicker than with the 64 MB run. It is out (`docs/tried/show-when-asked.patch`); `lazy.rs` is as
  at 5ca839f. Checked: the known 6, the two card tests.

### Where issue 18 ends

On `main` from this section: the driver's lock line (c1f60c8), staging blocks that stay 120 s and are 16 MB
(84c27eb, 0b3ecee), the driver's index of shown ranges (3750023), the counts on the `lazy pages:` line
(95953f2), the stretch onward of a root view at 64 MB (116c143, 5ca839f). Under `docs/tried/`: the
residency's thread at normal priority, the thread that wrote ranges ahead, pages shown when asked for.

Solved: stalls by staging blocks made in play (13 to 3 on a drive); the lock held for copies taken away (366 to
1,107 ms in 10 s to 16 to 66). Not solved: the stalls where a `GEM_VA` call waits for the kernel's pool of
command memory, 45 on a drive. What is left for them is issue 20 of the fork (how far a shader reads past a
root view's address) or the kernel's pool made larger.

## 16. Taken from others: the audio DSP's convolutions and libdeflate for DirectStorage (branch `take-dsp-libdeflate`)

No measured run: the user verifies both in play.

### Taken

- Pull request 19 of the fork (JoshuuDev, 337661e and e942fb1), merged as it is (cd2d23c; its base 8e89b9e is
  in `main`, no conflict). `VICTORY_DSP_DUMP=1` saves the impulse responses the title hands the audio DSP to
  `local/dsp/`; mono convolutions are computed from them (`crates/victory-hle/src/modules/dsp/convolve.rs`),
  where short ones passed the input through five times louder and the rest gave silence. On by default. Its
  account is in `docs/CHANGES-FROM-UPSTREAM.md` ("Audio").
- kroeeee-eeee/RDNA-proton-line 560437d, picked with `-x` (f3acf7a): `VICTORY_DSTORAGE_LIBDEFLATE=1` inflates
  DirectStorage's zlib streams with libdeflate in one call. Off by default: nothing changes until the switch
  is set. A new C dependency (`libdeflater` and `libdeflate-sys`, pinned to 1.26.1 in `Cargo.lock`). Ported
  by hand: the README, which differs there (the row is beside `VICTORY_DSTORAGE_ORDER`, and says whose the
  figures are).

### Checked

- Read: both diffs whole. A stream's block length reaches the FFT only as 0x200 or 0x400 (`dsp::valid`), so
  its power-of-two assertion cannot fail. `libdeflate-sys`'s `build.rs` compiles libdeflate's eleven C files
  with `cc` and copies a header: no network, no process.
- `PKG=victory-hle ./build.sh test --lib --no-run` and `PKG=victory ./build.sh build` pass with `--locked`
  (clang-cl compiles libdeflate against the SDK there is).
- `victory-hle` under Wine: 166 pass, the 5 known fail, no other. The new tests pass (four of `dsp`, two of
  `dstorage`). `a_block_of_a_long_reverb_costs`: 0.058 ms a block of 21.3 ms here (0.051 in the pull request).
- `victory-gpu` was not run: neither change touches it.

### Not measured here

- The libdeflate figures are its author's, on another machine and route (a 30 s flight: frame 24.8 ms where
  28.1 to 28.3 were, 1 % low 11.1 to 11.4 fps where 9.9 to 10.1). What it does on this machine's walk and
  drive is not known; a flight streams more than they do [inference].
- The convolutions run on the title's audio thread: about 1.3 ms of every 21.3 ms with 25 streams open
  [inference: the pull request's estimate from the time per stream]. Whether the frame moves is not measured.
- Open in the pull request: the output level (the radio's band comes out near +15 dB and is no longer clamped
  to 1; not compared with a console), and the header words after `0xfffface1`.

## 17. How far a program reads past a root view's address (issue 20 of the fork, branch `root-view-extent`)

### Read: what a program does with a root view's address

- Every root view of every program goes the same way (records mode, set when the host's view heap is
  sized, before the first shader: `descriptor/host.rs`, `set_records`). The translator hands the program the title address as two
  host words (`USER_ROOT_ADDRESS`; `lower.rs`, `root_view`), and the program reads the 2 GiB window of the
  mirror the address lies in, at the address plus an offset (`address_view`). No end is emitted: the view's
  length is `None` there, so `Lower::at` adds no check. `draw.rs`, `root_word`, fills the words for every
  draw and is the one place that asked for the stretch onward (`want_onward`).
- The translator knows no extent. The console's container gives a root parameter its kind (constant
  buffer, read, written), slot and stride (`native.rs`, `UsedResource`), no size and no count; `shader.rs`
  says it: "a root view has no size". So no bound is known at translation, for a program or for a view.
- What is known for a draw: the kind, and the title buffer the address lies in (`shadow.rs`, the table
  `register` fills). Where the address is not handed on, the host's own view of a root view ends with that
  buffer (`root_srv_table`, `root_uav`: `Shadow::reach`), and a constant buffer is taken as 64 KiB
  (`root_view`).
- Programs that follow addresses they load do so through the directory (`Lower::memory`: a page without
  an entry is noted and read as zeros, and `memory.rs` wants the 4 MiB cell when it fills the entry) or by
  the card's own node test, which says nothing. The structure builder's reads through its root views are
  held to 16 MiB below and 64 MiB above the address (`builder_bounds`), through the directory.
- Which caller the stretches come from was open in the issue. The log of `play-20261203-210227` has it:
  of 395,573 pages shown at once, 292,027 lay where "a root buffer onward" wanted first and 103,546 where a
  view record did; "a lookup onward" (`shadow::card_reads`) is not on the line, so it came first for none.

### Built: a root view wants what its kind and its buffer allow (`lazy::want_root`)

`root_word` says what the program reads from the address, and `lazy::want_root` wants that much:

| The program and the view | Wanted from the address | On the `lazy pages:` line |
|---|---|---|
| The stage follows addresses (the directory or the card's node test) | the stretch onward, as before | a root buffer onward |
| Every use of the slot is a constant buffer | 64 KiB | a root constant buffer |
| Any other view, inside a title buffer | to the buffer's end, the stretch at most | a root buffer to its end |
| Any other view, in no title buffer | the stretch onward, as before | a root buffer onward |

- The buffer is looked up once for an address: a table of 16,384 addresses, all of it out of date whenever
  the table of title buffers is taken to be changed (a buffer comes, goes, gets its copy or is let go in
  place) or a reservation is freed. How often that is in play is not known: the `lazy pages:` line counts
  the lookups and the changes, and a lookup is a shared lock and a walk of the table on a recording thread.
  A constant buffer needs no lookup.
- Neither end is enforced in the program. 64 KiB is the most a program can declare as a constant buffer
  [inference: no program was seen to index past it]; the buffer's end is where the host's own view ended
  before the address was handed on. What the card reads past them, and no one else wants, is zeros or
  what was there before.
- `VICTORY_ONWARD_MB` still sets the stretch and the most a buffer view wants. No new switch: the control
  is the revert of this commit.
- Checked: six new tests of `lazy::want_root` (failing three of six against the stretch, passing with the
  change); `victory-gpu` fails its known 6; the two card tests pass. Nothing offline checks what the card
  reads.
- Reviewed (two readers, standards and the issue). Taken: the pages marked as asked for are those wanted,
  not the 4 MiB cell; one lookup shared with the diagnostics' `extent`. Left as it is: no check is emitted
  in the program for a constant buffer's 64 KiB (it would change every shader's key).

Expected of the run, beside `play-20261203-210227` (64 MB) and the 16 MB run (`play-20261203-211406`), the
drive. The first expectation written here ("fewer by up to 1,280", "far less") was written before the
16 MB run of section 15 was read again, and is withdrawn: from 1 GiB to 16 MB the pages shown at once fell
by a tenth of the mappings, the view records came first for what the stretch left (9 % to 34 %), and the
stalls at the kernel's pool stayed. A narrower root view meets the same wall: the addresses stay wanted by
others, and `WANT` is never taken back.

| Figure, drive | 64 MB | 16 MB | Expected |
|---|---|---|---|
| Shown at once; share of the mappings | 2,570; 61 % | 2,781; 56 % | near the 16 MB run's share, 50 to 56 % [inference] |
| First wanted by a root buffer onward; by a view record | 83 %; 17 % | 66 %; 34 % | the root kinds together under 66 %, a view record over 34 % |
| Shown when first read, a second | 35 | 113 | 100 and more |
| Shown pages unmapped that nothing asked for, a second | 1,280 (48 %) | 1,370 (46 %) | not comparable: a root view's ask was its first 4 MiB, now what it wants |
| A flush: the longest hold | 32 to 48 ms | | the same |
| Root views looked up, a frame | | | unknown; over a few hundred it costs frame time |
| Drive, ms a frame at 9,500 draws | 34.9 | traced | the same, unless the lookups are many |

- The 64 MB run is older than section 16's picks: the audio DSP's convolutions run on the title's audio
  thread since, and were not measured. A frame figure that moved is theirs too; the counts of lookups and
  changes on the line are the evidence for the lookups.

- What the run is for, then: not the stalls. It says where root views lie (the three root names on the
  line), and whether a root view held to its buffer looks right where 16 MB for all did not (the user's
  eyes; one run with `RADV_VUM_AUDIT=1`, where a page not shown reads as cleared). If it does, root views
  no longer hide what the view records keep wanted, and those are the next source: a record wants its
  buffer once, when it is written, for good (`records.rs`, `describe`).
- If "a root buffer onward" still comes first for most pages, the root views lie in no title buffer, or in
  buffers of 64 MB and more: then the bound is in the data only, and the count of the issue's step 3 is next.
- Not checked on this machine's settings: ray tracing (`VICTORY_BVH_BUILDER=0` here). A stage with the node
  test keeps the stretch for its own root views; what it read under another draw's stretch it no longer
  finds shown [inference].

### The run with root views held to their kind and buffer (`play-20261203-231102`, go 22:12:35 UTC)

24 windows, 30.3 fps, 33.4 ms a frame at 9,337 draws; preparing 6.22 ms a frame (5.54 at the median). A
second unless said, beside the 64 MB run (`play-20261203-210227`):

| Figure | Walk before | Walk | Drive before | Drive | Expected (drive) |
|---|---|---|---|---|---|
| Mappings | 2,390 | 2,223 | 4,201 | 4,545 | |
| Shown at once; share of the mappings | 1,526; 64 % | 1,330; 60 % | 2,570; 61 % | 2,830; 62 % | 50 to 56 %: not so |
| First wanted by a root buffer onward; by a view record | | 42 %; 58 % | 83 %; 17 % | 73 %; 27 % | the root kinds under 66 %: not so |
| First wanted by a root constant buffer, or a root buffer to its end | | 0 | | 0 | some |
| Shown when first read | 9 | 10 | 35 | 37 | 100 and more: not so |
| Shown pages unmapped that nothing asked for | 624 | 490 | 1,280 | 1,370 | not comparable |
| A flush: the longest hold in a 10 s line | 3 to 37 ms | | 32 to 48 ms | 34 to 44 ms | the same: held |
| Root views looked up | | 170,100 | | 159,100 | unknown |
| The title's buffers taken to be changed | | 1,358 | | 3,875 | unknown |
| Ms a frame; draws | 31.7; 9,500 | | 34.9; 9,500 | 35.7; 9,145 | the same: about 1 ms more |
| The slowest window | | | 25.6 fps | 23.9 fps | |

- Nothing got better. The stretch onward comes first as before on the drive (2,055 pages a second where
  about 2,130 were), and the pages shown at once are as many.
- What that says: the pages the title maps anew still lie under a stretch that some `root_word` call asked
  for in full, so under a root view in no title buffer, or of a stage that follows addresses (all root
  views of such a stage keep the stretch, its constant buffers too). How many views those are the run does
  not say; one view covers 64 MB.
- What it does not say: how root views split by kind. The 0 under the two new names is no count of them.
  The line names who wanted an address first, and an address stays wanted: a stretch that reached it
  first hides every bounded view after it. A constant buffer the processor reads goes to a copy aside
  (`root_word`, `copy_aside`) and asks for nothing. Only calls counted by kind would split them, and they
  were not counted, as the review of the change had asked.
- The expectation was wrong twice over. The pages shown did not fall as with 16 MB: enough views kept the
  full stretch to cover the same pages. And the memo did not hold: the table of title buffers is taken to
  be changed 1,400 to 3,900 times a second (every taking of its lock for writing counts, also for a copy
  made), so each of 5,400 root views a frame was looked up again.
- The drive's frame is 35.7 ms at 9,145 draws where 34.9 at 9,500 were, the slowest window 23.9 fps where
  25.6. One run, and the run before is older than the audio DSP's convolutions; the lookups are the likely
  part of it [inference].
- The user: it stuttered more than before. Closed as a change that did nothing.
- It is out: `docs/tried/root-view-extent.patch` (the three files of `crates/victory-gpu`, with the tests
  and the two counts). `crates` is as on `main`; the game is built from it again.

### Where this leaves issue 20

- Settled by reading: no bound per program at translation; the stretches come from `root_word`; a root
  view's kind and title buffer are all a draw knows.
- Settled by the run: holding root views to kind and buffer shows the card as many pages as before. Views
  that keep the full stretch cover them; for those the bound is in the data only. Not settled: how many
  root views lie in a title buffer at all.
- Next, in order, each the user's to choose:
  1. Which root views they are, from a log and not a session if one can say: the diagnostics build names a
     draw's root views with their buffers (`draw.rs`, `op_text`: `root<slot>=<address> host <copy, left>`)
     in a frame listing. If no listing of a drive is there, one diagnostics session with a count for each
     `root_word` call by kind, by "in a title buffer" and by the pool its address lies in.
  2. The issue's step 3 for those views: how far past the address the furthest page lies that another
     reader names in the same frame.
  3. The view records: they come first for 27 to 58 % of the pages shown at once and want their buffer
     once, for good.
  4. The kernel's pool, as the issue says.

## 18. Upstream, fourth round (branch `upstream-1204`)

Upstream `origin/main` went from 842767a to 1152b9c: 73 commits besides merges. Each was tested alone against
`main` (`git merge-tree`: 14 clean, 59 with conflicts, most of them the README, `docs/SETTINGS.md` which is
not here, or the translator's version line). What is for the player was taken; the rest was read against
this fork's source, commit by commit, and is listed with what it would take.

### Taken, cherry-picked with `-x` (26)

- Input (PR 280): 17484c0, 13d661b, 8dfd924 (a plane's controls on A/D/I/J/K/L, only where a plane is
  flown), 50861c5 (yes and no in the footer's dialogs on Space, Enter, Backspace, Esc).
- DualSense: e0a1809 (the PS5 build's notch on R2 in vehicles, its split of rumble between the motors,
  vibration per zone; `VICTORY_PAD_EFFECTS_LOG`). Installs only with `VICTORY_DUALSENSE=1`.
- The menu: 9eab099 (Left, Right or Del on an action row crashed), cebdfc9 (`F10` saves and restarts),
  917e2d9, 4893319 (a row for `VICTORY_QUAD_GUARD`), 063178e (benchmark rows), e59b686 (sections, names for
  the rows, three lines of description).
- Picture: f3520eb (`VICTORY_HDR=1`, HDR10; off by default).
- Starting: 62b6424 (a second `run.sh` while one runs says so and exits), decc172 (under 20,000 known
  pipelines the game opens once to learn them, restarts and prepares), bf82ac5 (a preparing worker has
  300 s to start: ten started at once took 55 s each upstream and each one's first pipeline was written
  off as bad for good), cbeb035 (preparing takes half the processors where two thirds: 8 where 10 on this
  PC's 16 threads; upstream's issue 325 has 12 processes stalling and 8 not on an RX 7900 XT), 1d234cc
  (pipeline loads of different names no longer wait for each other on one of 64 locks).
- Series S and small machines: 3748508 (the title's own upscaler there), 5aa9942 (its output is 1920x1080
  unless set: at 2560x1440 the title stopped while starting), 48c465c (`VICTORY_TILE_HEAP_MB`, off by
  default: Series X with a smaller streaming heap, for 16 GB of RAM).
- Other devices: b9fcd5c (an integrated Radeon where there is no other card; this PC's card is still taken
  first), eefbc45 (`VICTORY_LSFG_V1_BRIDGE`, set by `run.sh` with `LSFG_PROCESS`: lsfg-vk 1.0).
- `tools/backup-saves.sh` of 45591b0 (its `update.sh` part is left out: `update.sh` is not here).
- For the frame, each read against this fork's source first:
  - ba02ef7: `watch::guard_shared` takes the guards' lock for 256 of a remap's blocks at a time where it
    held it for all of them. Upstream measured one hold of 167.5 ms and the lock's time a minute at 907 ms
    where 3,027 were (RX 7800 XT). The one hold was still here (section 14 changed the fault's side); its
    run found no hold of this kind over 5.5 ms on the drive, so this bounds a worst case that the route
    did not show. Ported: the fork's `guards_timed(Site::Came)` kept.
  - 0e8e798: `VICTORY_KEEP_HOST_BUFFERS=1`, off by default: host lists' command memory is not made again
    after 60 s while the card's memory is within its budget. It is what section 15 names as the remedy for
    makings and closes of buffers in play (350 to 2,700 made and 210 to 2,600 closed in 5 s on the drive,
    45 sleeps in the kernel's pool); upstream counted 50 to 90 allocators made again a second. Not run
    here: the next measured item, one run with the switch beside one without.
  - cd62376: the histogram of indirect ranges is not kept when its report is off. Nothing at
    `VICTORY_LOG=info`, which is this PC's.

### Fitted to this fork

- The README is ours: the rows of its table and its paragraphs on a first start and on saves were written
  by hand in each pick. `docs/SETTINGS.md` is not here and its hunks were left out.
- `run.conf.default` is upstream's with its sections and names, without the rows of switches that are not
  in this tree (`VICTORY_PAGE_PASS_MS`, `VICTORY_PAGE_MOVE_MB`, `VICTORY_PAGE_ADAPTIVE`, `VICTORY_CARD_PULL`,
  `VICTORY_CARD_PULL_BATCH`, `VICTORY_LATE_FENCE`, `VICTORY_GPU_GUARD`, `VICTORY_GPU_GUARD_PERCENT`,
  `VICTORY_RAM_GUARD_STALL`, `VICTORY_STEAMDECK`, `VICTORY_PARTS_ONE_CALL`, `VICTORY_RECORD_PLACES`,
  `VICTORY_RECORD_RANGES`, `VICTORY_UNIFORM_GUEST_LOADS`, `VICTORY_CLUSTER_GUEST_LOADS`,
  `VICTORY_HEAP_SPAN_INDEX`, `VICTORY_BAKE_SOURCES_ONLY`, `VICTORY_BVH_LOOKAHEAD`), with `VICTORY_FSR` where
  upstream has `VICTORY_FSR_4K` and this fork's words on the three settings of frame generation. It gains
  rows that were missing here: `VICTORY_AMBIENT_ALPHA`, `VICTORY_SKIP_INTRO`, `VICTORY_KEEP_HOST_BUFFERS`.
- The panel keeps naming FSR by `VICTORY_FSR` (cacaae1 is not taken).
- `run.sh`: the guard against a second run sits after this fork's `stop` line for a missing game.

### Not taken, with what each would take

What could still be taken is kept as issue 21 of the fork, in the order it looks worth it.

- A round of its own, the user's to decide: e5243e4 with f0fc990. A wave32 pixel or vertex program's lane
  numbers and masks are the console's in the host's waves of 64. RADV gives pixel programs waves of 64 on
  this card (`radv_physical_device.c`, `ps_wave_size`; the log's `host wave lanes min=32 max=64`), so it
  applies here. Upstream names the dark bands on window glass that blink every other frame as what it
  mends: what `VICTORY_GLASS_DITHER_OFF=1` hides. It merges but for the version line, and gives every
  shader a new key: `./run.sh shaders` and `warm` for everyone who updates. In the same round, free then:
  da45c04, 8b4ec00, and the three left out before (47f5223, 36df108, ca165e7).
- Worth a port and one run, off by default: 34b9685 and e09d42e (`VICTORY_RECORD_PLACES`,
  `VICTORY_RECORD_RANGES`): a view's record carries its table places and a buffer's range, so a program
  reads them where it hashed the key and read the table's row. It is the resolved-record chain section 10
  sized on the floor and dropped for its cost to build (0.1 to 0.67 ms a frame). Upstream's figures are
  instruction counts on RADV (scalar ALU 631 to 487 in a pixel program), no frame time. The port: both read
  the record's words 4 to 7 at the title's address past this fork's copy of the records
  (`records_copied`), so the read must follow the copy; 18eab93 needs 36df108. A new key only when set.
  It gives no bound for a root view (issue 20): a root view passes no record.
- Worth a look, off by default: a2c8b12 with 83cfa8a (`VICTORY_BAKE_SOURCES_ONLY`: before a bake only the
  bake's own sources are prepared). They merge as a pair; with the switch off the pass before a bake is
  still split in two calls, so it is not free of risk. Upstream has no figure.
- A port of 15 lines, low: 0b3d415. `residency::tick` here fills its candidate lists on every 200 ms tick
  and uses them on one tick in five. The residency's cost in the record is moving, not planning.
- Here already, done another way: 294219a (`VICTORY_PARTS_ONE_CALL`; this fork's `VICTORY_ONE_EXECUTE`, on
  by default since 552c9f0), 00e353f (the texture queue's index by due frame; here nearly all slots are
  due and the handed order of 31b4d15 took the walk off the frame, section 10), 3c3c20e (the view heap's
  spans; here the packed index of 91ad4ca), d094c72 and dfb517c (as many streaming workers as processors:
  `VICTORY_DSTORAGE_WORKERS=16` does it here without code; 8 by default).
- Ray tracing only, which is off on this PC (`VICTORY_BVH_BUILDER=0`): c7b4e1e, e7e7bb4, a5afe77 (they
  patch 2039e43 and 8aec563, which are not here), 2533c7c, 085634f, 8e77827, 28c280c, 076a19b, 1fc6138,
  9a4c8c6, d14c4c3, 44f5b82, 70caaf5, 6218c91 and fda8fa0 (the benchmark of memory paths). 2533c7c, 8e77827
  and 076a19b merge clean, should the ray tracing files be kept near upstream.
- Not for this fork: `pull.rs` (f6ca8d3, 9b660b7, 6064c04), the memory guard for 16 GiB hosts (5ea8221,
  128cb86, 1cc1cd7; 89e407f was left out before), `update.sh` (383b18c, ecc2ec1), 7b38ade (the `deps` and
  `local` links were never tracked here), 3b73abe (RADV: an alias made twice is kept; here an alias is
  made once at its bind [inference], and the function it patches is rewritten), 2951045, d192205, the
  three repairs of a doubled version line (fdfc125, 966784d, 766997b).
- Left for the user: cacaae1 (FSR 3.1 where the card has no FSR 4.1). It also hands the upscaler no
  allocator of the title's any more, on the FSR 4 path that works here, and its panel hunk is against
  upstream's `VICTORY_FSR_4K`. 7156c9e (the display pool sized once for a set interface plane): no account
  of what it mends, and it rewrites `resolution.rs` around upstream's FSR, which is not this fork's.

### Checked

- The game and the test binaries of `victory-gpu`, `victory-hle`, `victory-core` and `victory-loader`
  build.
- `victory-gpu`: 350 passed, 6 failed, the known six. `victory-hle`: 166 passed, 5 failed, the known five.
  `victory-core`: 35 passed (the menu's, with `every_real_setting_has_a_name_and_a_section` on this
  fork's `run.conf.default`). `victory-loader`: 83 passed. The card test passed.
- Not tried: the menu's new look and `F10` in the game, the first-run flow (99,323 pipelines are known
  here, so it does not start), HDR, the DualSense additions, the plane's keys, Series S.

### What the run should show

With `run.conf` as it is, beside `play-20261203-210227` (`main`, the stretch at 64 MB), walk / drive:

| Figure | `-210227` | Expected |
|---|---|---|
| frame time at 9,500 draws | 31.7 / 34.9 ms | the same: no pick changes what a frame does but ba02ef7, and the menu's draw when it is open |
| the slowest window of the drive | 25.6 fps | the same |
| the guards' lock, waits a frame; the longest | 0.21 ms; none over 6 ms (`play-20261203-173829`) | not above; the `Came` site's longest hold not above its own before [inference: the route showed no long hold there] |
| a flush: the longest hold in a 10 s line | 32 to 48 ms on the drive | the same: `VICTORY_KEEP_HOST_BUFFERS` is not set |
| seen | | the `F1` menu in sections with names; nothing else |

### The run of `upstream-1204` (`play-20261204-002052`, go 23:22:26 UTC)

30.4 fps, 33.1 ms a frame at 9,345 draws, the card 98.6 % busy, `run.conf` as it is. Beside
`play-20261203-210227`, walk / drive (the first twelve 5 s windows taken as the walk, the last twelve as
the drive [inference: no mark was given for where the drive began]; frame time brought to 9,500 draws at
1.2 ms for 1,000):

| Figure | `-210227` | This run | Expected |
|---|---|---|---|
| frame time at 9,500 draws | 31.7 / 34.9 ms | 31.2 / 35.2 ms | the same: held |
| the slowest window of the drive | 25.6 fps | 24.9 fps | the same: held, within what the drive's runs differ by |
| the guards' lock, waits a frame; the longest wait | 0.21 ms; none over 6 ms (`-173829`) | 0.11 ms; 7.5 ms (memory unmapped or mapped again) | not above: the mean held, the longest is 1.5 ms over |
| a remapping done: the longest hold | | 0.0 ms at 9 takings a frame | not above: held; no long remap came on this route, so the parts were not put to the test |
| a flush: the longest hold in a 10 s line, drive | 32 to 48 ms | 22 to 51 ms, and one of 153 ms (the line of 23:23:53; a map waited 143.9 ms in it) | the same: not so for the one line |
| preparing a frame | | 5.7 ms (4.9 at the median) | |
| `written_to_shown` from the go mark; intervals over 50 ms | | 49.9 ms; 161, 152, 428 | |
| longest touch wait, mean of the frame lines | | 13.2 ms (31.8 at the most) | |
| pages, go mark to end | | 5,590 up, 1,487 down at a CPU touch; 1.8 GB of the card free at the end | |

- Nothing of the frame moved, as expected.
- The flush of 153 ms is the longest in the record (54 ms was). No pick touches the driver or what a flush
  writes, so it is not from this change [inference]; it is one line of twelve, and the window it lies in
  (27.8 fps) is not the run's slowest. Not looked into further.
- New from 0e8e798's line, with the switch off: host command allocators are made again for age 42 times a
  second on average over the run and up to 884 in one second; all but 2 a second of the allocators made
  are these. That is the making and closing of buffers that section 15 found under the reservation, and
  what `VICTORY_KEEP_HOST_BUFFERS=1` leaves out: its run is worth having.
- The last `written_to_shown` interval (428 ms) is at 30.9 fps and counted as play; whether the game was
  already closing is not known.
- No copy of a second and more, no gap over 1.4 s between `stats: clock` lines (1.08 s at the most).
- Seen by the user: not reported yet.

### The run with `VICTORY_KEEP_HOST_BUFFERS=1` (`play-20261204-002810`, go 23:29:56 UTC)

The same binary, the switch on the command line, nothing else changed. 30.3 fps, 33.3 ms a frame at 9,360
draws, the card 98.6 % busy. A flush's longest hold was looked up in the 13 runs before that have the
driver's lock line: 38 to 69 ms in play in ten of them, 84 and 97 in two, 153 in the run before this one.
Beside that run (`play-20261204-002052`), walk / drive (the 10 s lines of the driver halved the same way):

| Figure | `-002052`, off | This run, on | Expected |
|---|---|---|---|
| allocators made again for age, a second | 42.8 (883.9 at the most) | 0; 46.7 left out (710.4 at the most) | 0: held |
| allocators made, a second | 45.0 | 4.3 (304.0 at the most: new host lists) | |
| frame time at 9,500 draws | 31.2 / 35.2 ms | 31.4 / 35.3 ms | the same: held |
| the slowest window of the drive | 24.9 fps | 24.3 fps | |
| a flush: the longest hold in a 10 s line, drive | 22 to 51 ms, one of 153 | 29 to 56 ms | not above; whether the usual 40 to 55 ms falls: it did not |
| a flush: ms held in 10 s | 160 / 522 | 161 / 469 | |
| the driver's lock: ms held in 10 s, all takers | 215 / 721 | 232 / 685 | |
| a map's longest wait for the driver's lock | 15 / 51 ms, one of 144 | 4 / 35 ms | lower: so on this run |
| maps in 10 s; unmaps | 8,900 / 30,100; 2,300 / 9,200 | 11,900 / 35,200; 2,400 / 8,700 | |
| `GEM_VA` calls in a line of page moves | 1,604 (3,223 at the most) | 1,479 (3,856 at the most) | |
| longest first touch, mean of the frame lines | 24.8 ms (144.2 at the most) | 16.7 ms (35.5 at the most) | |
| longest touch wait, mean of the frame lines | 13.2 ms (31.8 at the most) | 10.5 ms (35.1 at the most) | |
| `written_to_shown` from the go mark; intervals over 50 ms | 49.9 ms; 161, 152, 428 | 43.5 ms; 177, 78, 269, 64 | |
| card memory free at the end | 1,816 MB | 1,736 MB | somewhat less: 80 MB less |

- The switch does what it says: no allocator is made again for age, and nine in ten of the allocators
  made before are not made.
- Nothing else moved by more than two runs of the drive differ by. The frame is the same. A flush holds
  the driver's lock as long as before in its usual lines and for as much of the time; the maps and unmaps
  the driver counts did not fall, so the allocators' buffers are a small part of them.
- The hold of 153 ms did not come again, and with it went the map that waited 144 ms and the first touch of
  144 ms. That is not shown to be the switch: 12 of the 13 runs before had no such hold without it.
- No copy of a second and more, no gap over 1.4 s between `stats: clock` lines (1.10 s at the most).
- Stays as upstream has it: in the tree, off by default. Not shown to gain here in one run; what would
  show it is the count of holds over 60 ms across several sessions, which is not worth sessions of its own.

## 19. Filling the card: the small work of the host's own (branch `gpu-fill`)

The plan: "VIctory: small GPU work and how to fill the card" (claude.ai doc of 2026-12-04, read against
`research-weak-points` and this record). Its point: the frame is about 12,000 small pieces on one direct
queue, and around the title's 830 waits a frame the host adds waits and calls of its own: 169 clamp passes,
93 to 115 full waits of placed copies and joints, 80 alias copies, about 40 preludes, 18 to 20 calls. Each
of those drains a card that the title keeps busy with heavy shaders; the title's async compute, which the
console overlaps with drawing, waits behind the draws. Built here, all of it on by default, each with a
switch that puts back what was (README, "All settings"). Nothing of it was built for Windows, run or
measured: what it should do is written down as the run's expectations.

### Built, stage 0: what the run will need to say (commit 8daf015 and the lines in the others)

- The floor test's `D` rows (`indirect/floor.rs`, `drain_rows`): a mesh draw, a dispatch of one group and
  one wait of each kind of ours, so each kind's cost with draws in flight is a figure.
- `tools/shader-census.py`: registers, spills and waves per SIMD of every translated pipeline as RADV
  compiled it (`RADV_DEBUG=shaders,shaderstats` over `victory translate --pipelines`), worst first, beside
  the console program's register count. The heavy-shader side of the plan (E) starts from it.
- Frame lines: "waits of ours per frame" (narrow placed-copy waits by what they named, joints by kind,
  renewals in a pass and by a dispatch, constants left out, scatter dispatches, arena jobs and barriers,
  records clamped on the CPU and turned down), "host compute queue per frame", and in the records line the
  slot hints written.

### Built, stage 1: the host's own waits narrowed to what ran (commits 6c33d38, 3bddc97)

- A host list keeps what ran since its last wait (`HostList::ran`, `since_wait`: compute, draws, copies,
  clears); a title barrier group or a wait of ours clears what it waited for.
- Placed copies: before, a precise barrier for what ran and copies; after, copy to every later step. They
  were two to four full waits each (`host/place.rs`, `VICTORY_PRECISE_COPIES`).
- A joint after a part of title compute lists waits for compute, copies and clears only: draws sent
  before it go on (`joint`, `VICTORY_JOINTS_BY_KIND`).
- Title barrier groups naming copies, resolves, clears or "all" are one precise barrier naming them, not
  a legacy UAV barrier (`waits.rs`, `VICTORY_NAMED_BARRIERS`).
- Clamps: a list's first scan pass renews the budget itself, so no renewal dispatch and wait
  (`VICTORY_RENEW_IN_PASS`); a batch ends only where the title names arguments final, now on by default
  (`VICTORY_BATCH_FINAL=0` puts back the end at every storing group); a single record without a count that
  the processor wrote is clamped on the processor at submission, no pass at all (`draw.rs`,
  `cpu_clamped`, `VICTORY_CPU_CLAMP`).
- Alias copies: two copy-only buffer barriers in place of three transitions (`VICTORY_ALIAS_BARRIERS`).
  The ambient stand-in's mean: one group of 256 with a reduction, precise barriers
  (`VICTORY_AMBIENT_PRECISE`). The arena pass: a barrier before and after its jobs, and between two only on
  the same page (`VICTORY_ARENA_BARRIERS`). Root constants equal to those set are not set again
  (`VICTORY_SKIP_SAME_CONSTANTS`).

### Built, stage 2: the title's compute lists on a compute queue of the host (commit d32a433)

- A title compute list is recorded into a host list made for the compute queue (`host::made_for`), with
  barriers and states that queue has (`waits::after_on`, `host::COMPUTE_STATES`). What only a direct list
  does (a depth texture's colour twin, a plane pass, a state outside the compute set) sends the title's
  compute lists back to direct lists for the rest of the run, and the log says what asked
  (`compute_fallback`).
- Flights keep one numbering. The direct queue signals the host's fence, the compute queue its own;
  `Host::completed_through` and `wait_through` say which flights are done across both, and preludes,
  retired objects and image fences use them. The relay lands flights in order, each on its queue's fence
  (`landable_by`).
- A compute flight's preludes go to the direct queue, which then signals a fence the compute queue waits
  for: the flight runs behind everything sent to the direct queue before it (the host copies brought up to
  date for it among that) and beside what is sent after. A later part's preludes wait for the parts before.
- The direct queue waits for the compute queue on the card only where the title asked, at a wait for a
  memory value (`HostList::after_value`, marked in `queue::behind::jobs_of`). A submission with lists of
  both kinds goes run by run, each waiting for the one before (`send_switching`).
- `VICTORY_COMPUTE_QUEUE=0`: as before; `verify`: the compute queue, but the direct queue waits for each
  compute flight (the order of one queue, with the lists of two): a picture that is wrong with the default
  and right with `verify` is an order the title did not ask for and the host was giving it.
- [inference] The card clock of the frame line (`card_sent`) signals on the direct queue only: its idle
  figure is the direct queue's.
- What bounds it, read before it was built: section 10 ("The title's queues take turns") took this off the
  list. The queues take turns about 13 times a frame through value waits in the title's lists, so the
  compute queue overlaps only what the direct queue does between the write that starts a compute run and
  its own wait for it: at most the compute queues' 2.7 ms a frame, and that stretch was never measured.
  Built anyway at the user's word (implement the whole plan). The frame line's last figure, direct flights
  sent while a compute flight was in the air, is the count section 10 asked for to open it again.

### Built, stage 3: a shorter chain in every translated shader (commit 393723b)

- C1, the slot hint. The host writes, in its copy of the title's view heap on the card and in the round
  that copies the record, the record's slot and key words into the record's second half (bytes 16 to 31;
  read: nothing read or wrote them; the title's own memory never gets them). The slot is held by the
  record's cell, and a slot let go goes to another key only after `REST` rounds unnamed. A shader loads
  both halves of the line at once, takes the slot when the key words match, and runs the two probes of the
  table of slots only where they do not (`record_slot`; the branch is the bitcode writer's `shortcut`,
  which had no user). One dependent load less for every view picked from the heap whose record is in the
  copy; records read in title memory take the probes as before. `VICTORY_SLOT_HINT`.
- C3: the view of a chunk of title memory is worked out once per block for one address
  (`address_handle`, `VICTORY_BLOCK_HANDLES`).
- `RECORDS_REVISION` 9 to 10: every shader translated with records is translated again, and every
  pipeline made again (`./run.sh shaders`, then `warm`).

### Built, B10: the card-copy list in the flight's call (commit 9769862)

A flight that changed a host copy in the card's memory went out in two calls, and every call drains the
card on this stack. The list that brings the copies up to date now ends in a barrier of its own and goes
ahead of the flight's lists in their call (`card_before`, `VICTORY_CARD_COPIES_JOINED`). The rest of
"one call per flight" was already there (`VICTORY_ONE_EXECUTE`, joints).

### Not built, and why

- B9, re-uploads on the copy queue. Read: a texture is read through the view heap by any shader, and no
  list records that it reads it, so the host does not know when the card is done with a texture's old
  contents. A re-upload on another queue then either races the frames in the air that still read them, or
  waits for every flight before it while the next waits for it: the direct queue stands for the copy as it
  does now, plus the queues' hand-over [inference]. It needs a texture's last reading flight or a second
  host copy to fill while the first is read; neither is here.
- C2, resolved records for bound tables. With C1 a view picked from the heap is one load (both halves of
  the record, side by side) before its descriptor, which is what C2 was for. C2 adds a root view to every
  root signature that reads a table and a ring written at every bind; left out until a run shows the probes
  still cost (the slot hints line against the records told).
- D's second step, records the CPU wrote run as direct `Dispatch`: they are clamped at submission, after the
  list is recorded (`defer_host_read`), so the list cannot hold a direct call for them.
- E, the heavy shaders: what to change waits for the census.

### Checked

- Windows-target `cargo check` (std built from source, no MSVC) of `victory-gpu` with and without
  diagnostics and tests, `victory-shader` with tests, and the workspace.
- `victory-shader`'s tests on Linux: 277 passed; they now check after every translation that the code is in
  SSA form (`Module::check_ssa`). `records_slot_with_and_without_its_hint` (run alone: it sets the records
  for the process) translates a heap texture with the hint and without, in title memory and in the copy;
  with a select read after the branch on purpose, the check catches it.
- Not built for Windows, not run, no `victory-gpu` tests run, `dxil.dll` not run on the new code.

### What the run should show

After `./run.sh shaders` and `warm`, with `run.conf` as it is, beside `play-20261204-002052`, walk / drive:

| Figure | Expected |
|---|---|
| frame time at 9,500 draws | down: by part of what the host's drains cost; how much is what this run measures |
| "waits of ours per frame" | narrow placed-copy waits in place of most of the 93 to 115 full waits; clamp renewals in a pass; records clamped on the CPU of the order of the title's single records |
| "host compute queue per frame" | flights each frame; the direct queue's waits for it about 12 a frame (section 10's waits in direct lists for a value a compute list wrote); fallback not said (said: its reason names what to move next); direct flights beside a compute flight: the stretch section 10 did not measure. Frame time from it: at most 2.7 ms down, likely far less [inference] |
| ExecuteCommandLists calls per frame | down by the flights that changed host copies in the card's memory (card copies sent in a flight's call) |
| records line, slot hints written | about the records told in a round; frame time of view-heavy passes down [inference] |
| the picture | the same. Wrong and right with a switch at 0: that switch's step, or `VICTORY_COMPUTE_QUEUE=verify` for the queue's order |

### Built and run on this PC (2026-12-04)

The branch built for Windows with no warning; the suites failed their known sets only (`victory-gpu` 350
passed, 6 failed; `victory-hle` 166 and 5; `victory-shader` 397 and 1, the multiply-add test); the card test
passed. `shaders`: 25,694 in 64 s; `warm`: 99,326 made in 595 s, none bad.

### The first run (`play-20261204-131659`): the game stood still as the world loaded

- Frames stopped at frame 2,632 (12:17:44 UTC), as the world loaded; our hang watch wrote every thread's
  stack at 10 and 20 s, and 30 s later the title stopped itself (`+0x23cf683`, a write to 0; its crash
  report: loading, `Unsignaled CrossQueueBarrier`).
- The stacks (symbolised against the build): list threads 6 and 7 in `image_fence::before`, called from
  `make_descriptor` in a bind, waiting in `Host::wait_through`; `victory-submit` in `drop(heaps_synced)` of
  `Host::submit`, waiting for the round of the heaps' records that those list threads hold up.
- `wait_through` is stage 2's (the only change of `image_fence.rs` on the branch): where no flight up to the
  cut is in `in_air` it waits on the direct queue's fence for the cut, which a flight on the compute queue
  never brings there [inference: read, not traced]. The same crash address in six runs of 2026-11-30 and
  12-01 was the title's own stop after hangs of other builds.
- Run again with `VICTORY_COMPUTE_QUEUE=0`: no hang. Stage 2 needs that fixed before it can be judged.

### The run with `VICTORY_COMPUTE_QUEUE=0` (`play-20261204-132133`, go 12:23:27 UTC)

29.3 fps, 34.7 ms a frame at 9,860 draws, the card 97.5 % busy. Beside `play-20261204-002052` (`main`), walk
/ drive, halves of the run:

| Figure | `-002052` | This run | Expected |
|---|---|---|---|
| frame time at 9,500 draws (1.2 ms for 1,000) | 31.2 / 35.4 ms | 31.3 / 37.2 ms | down: not so, the drive 1.8 ms up |
| every second: 95th; 99th; the worst | 39.5; 41.3; 41.9 ms | 42.9; 48.4; 51.9 ms | |
| full waits of ours a frame | 87.9 / 102.0 | 19.4 / 18.6 | most of them gone: so |
| placed-copy waits, named copies only / compute / draws | | 26.1 / 3.0 / 9.0 | narrow waits in their place: so |
| clamp budgets renewed in the first pass | | 55.3 a frame, none by a pass of their own | so |
| records clamped on the CPU | | 0.0 | of the order of the title's single records: not so, none |
| ExecuteCommandLists calls a frame | 18.5 / 18.2 | 17.6 / 17.5 | down: a little |
| the submitting thread's wait for the heaps' records (`port_journal`) | 1.30 / 1.20 ms | 18.6 / 18.6 ms | not named |
| preparing a frame | 4.9 / 6.5 ms | 21.8 / 24.2 ms | |
| the thread standing for the card (`stood_ms`); waiting for the card (`gpu_wait_ms`) | 15.3 / 14.6; 15.1 / 13.9 ms | 4.3 / 4.9; 4.3 / 4.9 ms | |
| the card idle a frame; of it behind our thread | 0.13 / 0.91; 0.11 / 0.64 ms | 0.37 / 1.53; 0.37 / 1.29 ms | |
| slot hints written in the heap's copy | | 32,756 / 29,311 a frame | about the records told: so (206,301 / 216,892 told) |

- The host's own waits narrowed as built: full waits a fifth of what they were.
- The frame did not get faster: the card is as busy as before (97.5 %), and the submitting thread, which
  stood for the card 15 ms a frame, now waits 18.6 ms a frame for the round of the heaps' records, where it
  waited 1.2 to 1.3. The round is the one that writes the slot hints (stage 3, C1: 30,000 a frame). The card
  idles a little more behind our thread (1.29 ms on the drive where 0.64), and the drive is 1.8 ms slower
  at the same draws, its worst seconds 10 ms worse [inference for the cause: the round's time is not split
  in the line; `VICTORY_SLOT_HINT=0` for one run says it].
- What did not move: ExecuteCommandLists calls (18 a frame); the card's share.
- No copy of a second and more; no hang.
- Next, in order: `VICTORY_SLOT_HINT=0` for one run (does the records' wait go back to 1.3 ms, and the
  frame with it); stage 2's `wait_through` when no flight up to the cut is in the air yet.

### `perf-processing` taken in, and the two mended (merge 4113863)

- `perf-processing` is merged into this branch whole: `tools/analyze.py` by frames (every second's frame
  time from the sender line or the new `stats: clock` fields, 95th and 99th, seconds late by 45 to 100 ms;
  every frame and the 1 % low with `VICTORY_PRESENT_TIMING=1`), upstream's translator round with the fork's
  own revision beside upstream's number, the records pair (off), the multiply-add rounded once, cache
  pruning, residency candidates on a wave's tick, the FSR 3.1 fallback. Its early depth test is off unless
  `VICTORY_EARLY_DEPTH=1`. Its arena batch (upstream's 2533c7c) goes: B8 here does the same.
- The compute queue's hang: a flight is noted in `in_air` before its number is made known
  (`Host::flight_begins`, before `image_fence::sending`), so a wait for it waits on its own queue's fence;
  the newest flight of each queue is still noted after the send, so a flight never waits for itself.
  [inference: read, not traced; the run says it.]
- The slot hints' round: with hints, a slot of the copy is written once, whole, in one 32-byte store
  (`records::put_slot`), from the record as `told_at` read it and its hint; before, the run was copied and a
  16-byte hint then stored beside each record told, 206,000 a frame, into card memory. A hint is written
  only where the shaders read it: off with `VICTORY_RECORD_PLACES` or `VICTORY_RECORD_RANGES`, which carry
  their words in the same bytes.
- Checked: built for Windows, no warning; `victory-shader` 417 passed, 0 failed (the multiply-add test
  passes); `victory-gpu` and `victory-hle` their known 6 and 5; the card test;
  `records_slot_with_and_without_its_hint`.

### What the next run should show

Every lever of the branch on, the compute queue included, after `shaders` and `warm` (a new key), beside
`play-20261204-132133` (compute queue off, the slow round) and `play-20261204-002052` (`main`), walk / drive:

| Figure | `-002052` | `-132133` | Expected |
|---|---|---|---|
| the game through the world's loading | yes | yes (queue off) | yes, with the queue on |
| the submitting thread's wait for the heaps' records | 1.30 / 1.20 ms | 18.6 / 18.6 ms | near 1.3 ms |
| frame time at 9,500 draws | 31.2 / 35.4 ms | 31.3 / 37.2 ms | under `-002052` by what the narrowed waits and the compute queue give; how much is what the run measures |
| every second: 95th; 99th | 39.5; 41.3 ms | 42.9; 48.4 ms | under `-132133` |
| full waits of ours a frame | 88 / 102 | 19 / 19 | about 19 |
| host compute queue: flights a frame; direct flights while one is in the air | | queue off | flights each frame; the second the overlap section 10 never measured |
| slot hints written a frame | | 32,756 / 29,311 | about the same |
| the picture | | | the same; if not, `VICTORY_COMPUTE_QUEUE=verify` first, then each lever's `=0` |

The new figures of `tools/analyze.py` (every second, the long frames counted every frame) are in this run's
log for the first time.

### The run with every lever on (`play-20261204-141829`, go 13:20:42 UTC, `VICTORY_PRESENT_TIMING=1`)

29.4 fps, 34.9 ms a frame at 9,555 draws, the card 98.4 % busy. Walk / drive, halves of the run:

| Figure | `-002052` (`main`) | `-132133` (queue off, slow round) | This run | Expected |
|---|---|---|---|---|
| the game through the world's loading | yes | yes | yes, the queue on | so |
| frame time at 9,500 draws | 31.2 / 35.4 ms | 31.3 / 37.2 ms | 32.8 / 36.6 ms | under `-002052`: not so, 1.6 / 1.2 ms above |
| every second: 95th; 99th | 39.5; 41.3 ms | 42.9; 48.4 ms | 42.7; 46.1 ms | under `-132133`: a little |
| every frame: 1 % low; 0.1 % low; over 60 ms | | | 11.8; 8.7 fps; 2.2 % (0.7 % walk, 3.8 % drive) | first figures of a run without frame generation |
| the submitting thread's wait for the heaps' records | 1.30 / 1.20 ms | 18.6 / 18.6 ms | 6.4 / 5.2 ms | near 1.3: not so, a third of what it was |
| preparing a frame | 4.9 / 6.5 ms | 21.8 / 24.2 ms | 9.9 / 11.1 ms | |
| the thread standing for the card | 15.3 / 14.6 ms | 4.3 / 4.9 ms | 13.1 / 13.8 ms | |
| full waits of ours a frame | 88 / 102 | 19 / 19 | 19 / 18 | about 19: so |
| ExecuteCommandLists calls a frame | 18.5 / 18.2 | 17.6 / 17.5 | 8.8 / 8.7 | |
| compute flights a frame; direct flights while one was in the air | | queue off | 9.2; 8.7 | flights each frame: so |
| the direct queue's waits for the compute queue; the other way | | | 5.3; 12.0 a frame | about 12: the other way round |
| the card idle; of it behind our thread | 0.13 / 0.91; 0.11 / 0.64 ms | 0.37 / 1.53; 0.37 / 1.29 ms | 0.20 / 0.98; 0.17 / 0.69 ms | |
| list translation, all threads | 48.1 / 53.2 ms | 47.6 / 56.3 ms | 53.8 / 61.8 ms | |

- The compute queue runs: nine flights a frame, and as many direct flights go while one is in the air, the
  overlap section 10 never had a figure for. The mend of the hang held through loading and play.
- The frame is no faster for it. The card is as busy as on `main` (98.4 %), the submitting thread stands for
  it 13 to 14 ms a frame as before, and the card idles as little: the frame is still the card's, and the card
  takes 1.2 to 1.6 ms a frame longer for the same draws. What makes it longer is not split by this run: since
  `-002052` the frame has the narrowed waits, the compute queue beside the draws, the slot hint's branch, the
  chunk handles once a block, and the translator round of `perf-processing` (wave32 lanes, the multiply-add
  kept fused, upstream's picks), each of which changes what the card runs [inference that it is one of
  these].
- The records' round is a third of what it was, and still 4 to 5 ms a frame above `main`'s.
- Calls to the queue halved (the compute flights go in their own call, and the joints).
- Next, one at a time beside this run: `VICTORY_COMPUTE_QUEUE=0` (no new key: what the queue costs or gives
  the card), then `VICTORY_SLOT_HINT=0` (a new key: `shaders` and `warm`).

### Lever A by itself, with the card's registers (`play-20261204-142938` and `play-20261204-143608`)

The plan's point is a fuller card, so the ruler is the card's own registers (`local/perf/gpu-status.py`,
500 a second for 125 s from the go mark) and its power, beside the frame. Two runs on one build, every
lever on; the second with `VICTORY_COMPUTE_QUEUE=0`, nothing else changed. Both with
`VICTORY_PRESENT_TIMING=1`. The register sample of 2026-12-01 (`gpu-status-20261201-022210`, `main` of that
day) is beside them for the order of things only: another build.

| Share of the time | 12-01 | Queue off (`-143608`, go 13:38:38) | Queue on (`-142938`, go 13:32:05) |
|---|---|---|---|
| graphics engine has work (`GUI_ACTIVE`) | 85.3 % | 90.4 % | 86.8 % |
| shader launch busy (`SPI_BUSY`) | 79.7 % | 86.0 % | 81.9 % |
| engine active with shading | 80.2 % | 86.7 % | 82.4 % |
| engine idle, nothing shading | 14.7 % | 9.6 % | 13.2 % |
| compute command processor busy (`CPC_BUSY`) | 0.3 % | 0.4 % | 9.0 % |
| graphics command processor busy (`CPG_BUSY`) | 84.3 % | 89.5 % | 77.9 % |
| the engine waiting for shaders to drain (`ME_WAITING_ON_PARTIAL_FLUSH`) | 33.9 % | 37.9 % | 30.2 % |
| an end-of-pipe event pending | 12.3 % | 15.3 % | 14.2 % |

| Figure, walk / drive | Queue off | Queue on |
|---|---|---|
| frame time at 9,500 draws | 31.1 / 36.9 ms | 33.2 / 37.2 ms |
| every second: 95th; 99th | 42.3; 43.3 ms | 44.2; 47.0 ms |
| every frame: 1 % low; over 60 ms | 12.6 fps; 2.1 % | 11.7 fps; 2.9 % |
| power; shader clock | 209 / 193 W; 2,740 / 2,700 MHz | 200 / 192 W; 2,718 / 2,715 MHz |
| the records' wait; calls to the queue a frame | 6.1 ms; 18.7 | 6.1 ms; 8.8 |

- Lever A does what it was built for in the registers: the compute processor carries the title's compute
  (9 % of the time where 0.4), and the graphics side drains less (30.2 % where 37.9).
- And the card is emptier for it: with the queue on, nothing shades 13.2 % of the time where 9.6, shader
  launch is busy 4 points less, the card draws 9 W less on the walk, and the walk's frame is 2.1 ms longer
  at the same draws. What the graphics side no longer drains, it now spends with no work at all: the
  queues hand over to each other through fences, compute waiting for direct 12 times a frame and direct
  for compute 5 (`play-20261204-141829`), and while one waits for the other nothing of the first runs
  [inference for "while": the registers are a share of the time, not a timeline]. Section 10 named this
  bound before anything was built: the title's queues take turns 13 times a frame through value waits.
- So on this title the compute queue costs: 2.1 ms on the walk, 0.3 on the drive, and a worse 1 % low.
  It stays in the tree, off by default, until a way exists to overlap without the hand-overs (the title's
  own wait points are what decide it).
- Lever B in the registers: with the queue off, the drain share on this build is 37.9 %, above 12-01's 33.9
  [another build and day: not a comparison of B]. The narrowed waits of ours did not lower it: most of the
  drain is the title's own 830 barriers a frame [inference], which no lever here touches.
- Against `main` (`-002052`, 31.2 / 35.4 ms): the walk the same with the queue off, the drive 1.5 ms slower;
  the records' wait is still 6.1 ms where 1.2.
