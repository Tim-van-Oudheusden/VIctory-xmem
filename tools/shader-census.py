#!/usr/bin/env python3
"""Census of the translated pipelines as RADV compiled them: registers, spills, occupancy.

The research of 2026-12-04 (docs/ARCHITECTURE-PERF.md, section 19) asks whether the translated
programs reach the card at the console's occupancy: the record counted instructions and memory waits
of three culling pipelines, never registers, spills or waves per SIMD of any of them. This reads what
the driver prints and says it per stage, worst first.

Make the input (no game run):

    RADV_DEBUG=shaders,shaderstats ./run.sh exe translate --pipelines > local/perf/census.txt 2>&1

(any way of running `victory translate --pipelines` with those RADV_DEBUG flags; the driver writes its
dumps to stderr, which must go to the same file). Then:

    python3 tools/shader-census.py local/perf/census.txt [--console console.csv] [--top 40]

Blocks are the driver's `*** SHADER STATS ***` sections (and ACO's statistics lines where they are
printed instead). A line with a 16-digit hex hash before a block names it; without one a block is
counted by stage only. `--console` takes a CSV of `hash,vgprs,wave64` (the console program's own
register count and wave size, from `victory shader-info`) to set beside the host's.

What it prints: for each stage, how many shaders, the share with spills, the occupancy spread; then
the shaders with spills or with the lowest occupancy, with their registers, and the console's where
given.
"""

import argparse
import collections
import csv
import re
import sys

STAGE = re.compile(r"(?i)\b(compute|vertex|fragment|pixel|mesh|task|geometry)\s+shader\b")
HASH = re.compile(r"\b([0-9a-f]{16})\b")
STAT = re.compile(r"^\s*([A-Za-z][A-Za-z /()_-]*?)\s*[:=]\s*(-?\d+)\s*$")
BEGIN = re.compile(r"\*\*\* SHADER STATS \*\*\*|^\s*(Shader|Pipeline) statistics", re.I)
END = re.compile(r"^\*{8,}\s*$")

KEYS = {
    "sgprs": "sgprs",
    "vgprs": "vgprs",
    "spilled sgprs": "spilled_sgprs",
    "spilled vgprs": "spilled_vgprs",
    "privmem vgprs": "privmem",
    "scratch size": "scratch",
    "code size": "code",
    "lds size": "lds",
    "subgroups per simd": "occupancy",
    "occupancy": "occupancy",
    "max waves": "occupancy",
    "instructions": "instructions",
}


def blocks(lines):
    """Each stats block with the stage and hash seen last before it."""
    stage, name, cur = "?", None, None
    for line in lines:
        m = STAGE.search(line)
        if m and cur is None:
            stage = m.group(1).lower().replace("pixel", "fragment")
        h = HASH.search(line)
        if h and cur is None:
            name = h.group(1)
        if BEGIN.search(line):
            cur = {"stage": stage, "hash": name}
            continue
        if cur is not None:
            s = STAT.match(line)
            if s:
                key = KEYS.get(s.group(1).strip().lower())
                if key:
                    cur[key] = int(s.group(2))
                continue
            if END.match(line) or not line.strip():
                if len(cur) > 2:
                    yield cur
                cur = None
    if cur is not None and len(cur) > 2:
        yield cur


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("dump")
    ap.add_argument("--console", help="CSV hash,vgprs,wave64 of the console programs")
    ap.add_argument("--top", type=int, default=40)
    a = ap.parse_args()
    with open(a.dump, errors="replace") as f:
        found = list(blocks(f))
    if not found:
        sys.exit("no shader statistics found: was RADV_DEBUG=shaders,shaderstats set, and stderr kept?")
    console = {}
    if a.console:
        with open(a.console) as f:
            for row in csv.reader(f):
                if len(row) >= 3 and HASH.fullmatch(row[0]):
                    console[row[0]] = (int(row[1]), row[2].strip() in ("1", "true", "64"))
    by_stage = collections.defaultdict(list)
    for b in found:
        by_stage[b["stage"]].append(b)
    print(f"{len(found)} shaders with statistics")
    print(f"{'stage':10} {'shaders':>8} {'spill':>7} {'occupancy: min':>15} {'median':>7} {'VGPRs: median':>14} {'max':>5}")
    for stage, bs in sorted(by_stage.items()):
        spilled = sum(1 for b in bs if b.get("spilled_vgprs", 0) or b.get("spilled_sgprs", 0) or b.get("scratch", 0))
        occ = sorted(b["occupancy"] for b in bs if "occupancy" in b)
        vg = sorted(b["vgprs"] for b in bs if "vgprs" in b)
        mid = lambda v: v[len(v) // 2] if v else "-"
        print(
            f"{stage:10} {len(bs):>8} {spilled / len(bs):>6.1%} {occ[0] if occ else '-':>15} {mid(occ):>7} "
            f"{mid(vg):>14} {vg[-1] if vg else '-':>5}"
        )
    worst = sorted(
        found,
        key=lambda b: (
            -(b.get("spilled_vgprs", 0) + b.get("spilled_sgprs", 0) + b.get("scratch", 0)),
            b.get("occupancy", 99),
            -b.get("vgprs", 0),
        ),
    )[: a.top]
    print(f"\nThe {len(worst)} worst: spills first, then the fewest waves per SIMD")
    print(f"{'hash':16} {'stage':9} {'VGPRs':>6} {'SGPRs':>6} {'spilled V/S':>12} {'scratch':>8} {'waves':>6} {'console VGPRs':>14}")
    for b in worst:
        c = console.get(b.get("hash") or "")
        print(
            f"{b.get('hash') or '-':16} {b['stage']:9} {b.get('vgprs', '-'):>6} {b.get('sgprs', '-'):>6} "
            f"{str(b.get('spilled_vgprs', 0)) + '/' + str(b.get('spilled_sgprs', 0)):>12} {b.get('scratch', 0):>8} "
            f"{b.get('occupancy', '-'):>6} {(str(c[0]) + (' w64' if c[1] else ' w32')) if c else '-':>14}"
        )


if __name__ == "__main__":
    main()
