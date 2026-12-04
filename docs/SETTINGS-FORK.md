# Settings of this fork

[Back to README](../README.md)

[docs/SETTINGS.md](SETTINGS.md) is upstream's page, held here as upstream wrote
it (`docs/upstream-verbatim.txt`). This page holds what differs in this fork:
the rows of that page that do nothing here, what a row says that is not so
here, and the switches that page does not have.

Every name below was checked against the code at d6d4993
(`git grep -w <name> -- crates apps run.sh tools`).

## Rows of upstream's page that do nothing here

No code and no script of this fork reads these. Setting one changes nothing.

| Setting | Why not here | What this fork has in its place |
|---|---|---|
| `VICTORY_FSR_4K` | This fork's FSR is older than upstream's and kept its first name | `VICTORY_FSR`, with the same three values |
| `VICTORY_CARD_PULL`, `VICTORY_CARD_PULL_BATCH` | Upstream's copies for the processor's reads of the card (`pull.rs`) are not here | A page the card reads gets a copy on the card and keeps its place in RAM, so the processor reads RAM (`VICTORY_PAGE_COPIES`) |
| `VICTORY_PAGE_PASS_MS`, `VICTORY_PAGE_MOVE_MB`, `VICTORY_PAGE_ADAPTIVE` | They tune upstream's page mover. This fork moves pages its own way (`docs/DESIGN-UM-PAGE-MOVES.md`) | None |
| `VICTORY_LATE_FENCE` | Left out: it speeds up a wait between queues that this game does not make, as counted here (`docs/ARCHITECTURE-PERF.md`, sections 10 and 11) | `VICTORY_LATE_MOST` is another thing: how many host lists may be in flight |
| `VICTORY_PARTS_ONE_CALL` | Upstream's switch for a submission's joined parts in one call | This fork's own code for the same, on by default (`VICTORY_ONE_EXECUTE=0` turns it off) |
| `VICTORY_HEAP_SPAN_INDEX` | Upstream's index of the view heap's buffer-copy bounds | This fork's packed index (`HeapRanges` in `crates/victory-gpu/src/draw.rs`), always on |
| `VICTORY_GPU_GUARD`, `VICTORY_STEAMDECK`, `VICTORY_GPU_GUARD_PERCENT`, `VICTORY_RAM_GUARD_STALL` | `run.sh` here does not have upstream's memory guard | None |

Of upstream's [diagnostics page](DIAGNOSTICS.md), `VICTORY_PAGE_SAMPLE` is not
read here.

Upstream's page links to two chapters of upstream's README, "Presets" and
"16 GB of RAM", which this fork's README does not have. A preset is the file
`presets/<name>.conf`. 16 GB of RAM has not been tried here.

## Rows that say something that is not so here

| Setting | Upstream's page | Here |
|---|---|---|
| `KEEP_FREE` | 2048 by default on hosts with 18 GiB or less | 8192 on every host |

## Switches only this fork has

Upstream's code does not read these.

| Setting | Effect |
|---|---|
| `VICTORY_FSR=quality` | FSR 4 (`quality`, `balanced`, `performance`) to the `VICTORY_OUTPUT` size, after `./setup.sh fsr4` |
| `NOSAM=1` | RADV keeps its command buffers and uploads in system memory (`RADV_PERFTEST=nosam`). Off by default: the picture flickers less without it. Upstream's `run.sh` always sets it |
| `RUN_STALE=1` | `run.sh` starts a game binary that was built from an older checkout. By default it stops and says what to run |
| `VICTORY_PAGE_COPIES=0` | A page that goes to the card moves there whole, and back at the processor's next touch, which waits for the move. By default it gets a copy on the card and keeps its own memory, and no touch waits |
| `VICTORY_TITLE_VRAM_MB=<MB>` | The card's room for title memory. By default what the processor reaches of the card minus 12 GiB (8 GiB on a 20 GB card), at least 1 GiB |
| `VICTORY_ONWARD_MB=<MB>` | How far past the address of a root buffer the card is shown the title's memory as it is mapped (64; 4 to 1024, and 1024 is what it was). Fewer pages are written into the card's page tables with less; 16 was tried and showed more flicker and wrong textures for no gain. Geometry or textures that are missing or wrong with the default and right with 1024 are read further on than that |
| `VICTORY_TEXTURE_KEEP=line` | Idle texture copies are let go by the room line instead of at a fixed 80/86/92 %. Needed with a room line under 80. Off by default |
| `VICTORY_LATE_MOST=<n>` | Host lists in flight before a submission waits for them (256; 64 to 1024) |
| `VICTORY_THIN_URGENT=0` | Lists the title submitted wait behind lists still being recorded, as before. By default they are translated first |
| `VICTORY_ONE_EXECUTE=0` | The parts of a joined submission go to the queue in a call each, as before. By default they go in one `ExecuteCommandLists` call with one drain between two parts (`crates/victory-gpu/src/host.rs`, `one_execute`) |
| `VICTORY_RECORDS_COPY=0` | The card reads the records of the title's view heap in title memory, as before. By default it reads them in a copy on the card that is brought up to date each round (`crates/victory-gpu/src/records.rs`, `copy_wanted`) |
| `VICTORY_CARD_DIRTY_SCAN=1` | Every copy in the card's memory is walked at each submission, as before. By default only the copies touched since the last one |
| `VICTORY_DSTORAGE_ORDER=fair`, `VICTORY_DSTORAGE_WAKE=all` | DirectStorage shares its workers between queues and wakes them all for a read, as before. By default the oldest batch goes first and one worker wakes for each read |
| `VICTORY_DSTORAGE_LIBDEFLATE=1` | Off by default. DirectStorage zlib streams are inflated by libdeflate (C, MIT; Rust bindings libdeflater, Apache-2.0; pinned 1.26.1) in one call instead of by zlib-rs. Same bytes (11,332 of 11,332 real streams); one thread inflates 882 instead of 688 MB/s. 30-s flights (route v3, two series: 6 runs against 9, 5 against 5): frame 24.8 instead of 28.1-28.3 ms (-12 %), 1% low 11.1-11.4 instead of 9.9-10.1 fps, 0.1% low 8.5-8.6 instead of 7.7-8.0 fps. These figures are its author's (kroeeee-eeee/RDNA-proton-line 560437d), not measured on this machine |
| `VICTORY_DSP_DUMP=1` | Saves each distinct impulse response the game hands the audio DSP (phone and radio voices, reverbs) to `local/dsp/`, for `tools/dsp-ir.py` to work out their layout |

The batched clamp of indirect draws (`crates/victory-gpu/src/indirect/batch.rs`,
`merge.rs`). These had no row anywhere before this page; what they do is read
from the comments at the places that read them, and none was measured for it.

| Setting | Effect |
|---|---|
| `VICTORY_CLAMP_SCAN=0` | The clamp pass runs as groups of 64 jobs, as before. By default as one group and a prefix sum |
| `VICTORY_INDIRECT_BATCH_WIDE=1` | Wide tables for a clamp pass (more jobs and sources a table). Off by default: on the card they pay only where they save about a quarter of the passes |
| `VICTORY_BATCH_FINAL=1` | An open batch ends only at a title barrier that names indirect arguments final, not at every barrier group that waits for a stage a storing shader ran in. Off by default: a title that wrote records without that barrier would have an execution read a stale record |
| `VICTORY_INDIRECT_MERGE=1` | An indirect execution of one record that comes right after another on the same host list is recorded with it as one `ExecuteIndirect`, when nothing could tell the two apart. Off by default; the frame line counts what could have joined either way |

Measuring only. Each costs time while it is on.

| Setting | Effect |
|---|---|
| `VICTORY_PAGE_AUDIT=1` | A page that goes to the card is summed, and summed again from the card when the processor first reaches it or it comes down; the `page touches:` line counts the pages the card changed. Touch waits are longer with it, and pages move whole (as with `VICTORY_PAGE_COPIES=0`). Off by default |
| `VICTORY_PAGE_READS=1` | The `page reads:` line counts what asks the card to read title memory where it lies (geometry, descriptor tables, the buffers they name, ray-tracing structures, title buffers in place), by pool and by whether the pages were on the card or in RAM, and each pool's pages the card read lately by why they are where they are. Every such ask looks its pages up. Off by default |

For the floor tests of `crates/victory-gpu/src/indirect/floor.rs` only:
`VICTORY_DXCOMPILER`, `VICTORY_DXIL_LISTING`.

## Switches upstream reads too and lists on neither page

Upstream's code reads these as this fork's does. They are here because
upstream's settings page has no row for them.

| Setting | Effect |
|---|---|
| `VICTORY_UPSCALER=<kind>` | The upscaler the title picks: 6 (its own) or 7 (FidelityFX). Series S runs with 6 unless this is set |
| `VICTORY_HDR=1` | HDR10 output: the game is told the display is HDR (`VICTORY_HDR_NITS`, 1000, is the peak brightness it is told) and presents PQ/BT.2020. Needs an HDR display and a surface that presents HDR (e.g. `gamescope --hdr-enabled`); without one the log says so and the frame goes out as SDR. Off by default; not tried on the test machine |
| `VICTORY_TEXTURE_ROOM_PERCENT`, `VICTORY_TEXTURE_ROOM_CAP_PERCENT` | Where new host textures stop (86) and the cap (92), in percent of the card's budget |
| `VICTORY_MESH_ONE_DIM=0` | Indirect mesh records with a zero second or third count run no group, as before (beaches shaded black). By default they run as their first count alone |
| `VICTORY_ARROWS_DPAD=0` | The arrow keys are the actions of `native-keys.txt`, as before. By default they are the d-pad in play |
| `VICTORY_LSFG_V1_BRIDGE=1` | Gives the game's Vulkan device the surface and swap chain extensions lsfg-vk 1.0 looks for. `run.sh` sets it with `LSFG_PROCESS=<entry>` |
| `VICTORY_PAD_EFFECTS_LOG=1` | Logs each change of a DualSense trigger's effect |
| `VICTORY_KEYS_FILE=<file>` | Diagnostics build: holds the keys the file names, to drive a running game from a shell |

`VICTORY_BENCH`, `VICTORY_FIDELITYFX_FRAMEGEN_DEBUG` and `VICTORY_SHADER_OPT`
are on upstream's [diagnostics page](DIAGNOSTICS.md).
