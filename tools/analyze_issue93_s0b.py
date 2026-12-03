#!/usr/bin/env python3
"""Issue #93 stage 0b: hunger and toxin deaths, and hunters by generation.

Usage: analyze_issue93_s0b.py RUN_DIR [STAGE0_DIR]

RUN_DIR holds a/ and b/ with STD1203_<seed>.csv from the run with the stage 0b counters.
STAGE0_DIR, when given, holds the stage 0 run: every column it has must match row for row.

Diet classes: 0 below 0.3, 1 from 0.3 to below 0.5, 2 from 0.5 to below 0.7, 3 at 0.7 and above.
Hunters are classes 2 and 3. Generation groups: new (the parent was below 0.5), mid (two to
four generations in a row at 0.5 or above), old (five and more).
"""
import csv
import glob
import os
import sys

WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
GROUPS = ["new", "mid", "old"]
STATE = ["value", "speed", "vision", "hp_max", "aggression", "fear", "resistance", "reserve", "age"]
DEATHS = ["by_low", "by_hunter", "age", "hunger", "toxin", "unknown"]
ZERO = ["hunger", "toxin", "unknown"]
SIZES = [(1, 4), (5, 19), (20, 49), (50, 10 ** 9)]


def rows(path):
    """Rows as dicts. The run of stage 0b (e98484a) wrote two columns named
    `hg_<group>_death_age`: the first counts deaths of old age, the second sums the ages at
    death. A repeated name gets `#2` so both are kept."""
    with open(path) as f:
        reader = csv.reader(f)
        header = next(reader)
        seen = set()
        names = []
        for name in header:
            names.append(name + "#2" if name in seen else name)
            seen.add(name)
        return [dict(zip(names, r)) for r in reader]


def check_identical(run_dir, stage0_dir):
    total = same = 0
    for path in sorted(glob.glob(os.path.join(stage0_dir, "*", "STD1203_9*.csv"))):
        seed = os.path.basename(path)
        new = glob.glob(os.path.join(run_dir, "*", seed))
        assert len(new) == 1, (seed, new)
        old_rows, new_rows = rows(path), rows(new[0])
        assert len(old_rows) == len(new_rows), (seed, len(old_rows), len(new_rows))
        keys = list(old_rows[0])
        for a, b in zip(old_rows, new_rows):
            total += 1
            same += all(a[k] == b[k] for k in keys)
    return total, same, len(keys)


def age_sum(t, g):
    """Sum of the ages at death of group g (`#2` in the stage 0b run, renamed later)."""
    return t.get(f"hg_{g}_death_age#2", t.get(f"hg_{g}_age_at_death_sum", 0.))


def delta(a, b, k):
    return float(b[k]) - float(a[k])


def window(files, lo, hi):
    t = {}
    for path in files:
        r = rows(path)
        a = next(x for x in r if int(x["tick"]) == lo)
        b = next(x for x in r if int(x["tick"]) == hi)
        for k in b:
            try:
                t[k] = t.get(k, 0.) + delta(a, b, k)
            except ValueError:
                pass
    return t


def group_report(t, label):
    print(f"\n-- hunters by generation, {label}")
    total_ticks = sum(t[f"hg_{g}_ticks"] for g in GROUPS)
    print("group  share  deaths/1k (" + " ".join(DEATHS) + ")  births/1k  E/tick  chases/1k"
          "  kills/chase  age@death  toxin dmg/death")
    out = {}
    for g in GROUPS:
        ticks = t[f"hg_{g}_ticks"]
        if ticks <= 0:
            print(f"{g:5}  no ticks")
            continue
        deaths = [t[f"hg_{g}_death_{k}"] for k in DEATHS]
        n = sum(deaths)
        k = 1000 / ticks
        out[g] = {"ticks": ticks, "death_rate": k * n, "deaths": deaths, "births": k * t[f"hg_{g}_births"]}
        print(f"{g:5}  {ticks / total_ticks:.3f}  {k * n:.3f} ("
              + " ".join(f"{k * x:.3f}" for x in deaths) + f")  {k * t[f'hg_{g}_births']:.3f}"
              f"  {t[f'hg_{g}_gain'] / ticks:.4f}  {k * t[f'hg_{g}_chases']:.2f}"
              f"  {t[f'hg_{g}_kills'] / max(t[f'hg_{g}_chases'], 1):.3f}"
              f"  {age_sum(t, g) / max(n, 1):.0f}"
              f"  {t[f'hg_{g}_death_toxin_damage'] / max(n, 1):.2f}")
    print("group  " + " ".join(f"{s:>10}" for s in STATE))
    for g in GROUPS:
        ticks = t[f"hg_{g}_ticks"]
        if ticks > 0:
            print(f"{g:5}  " + " ".join(f"{t[f'hg_{g}_{s}'] / ticks:10.3f}" for s in STATE))
    print("group  " + " ".join(f"{w:>8}" for w in WHY[:6]))
    for g in GROUPS:
        ticks = t[f"hg_{g}_ticks"]
        if ticks > 0:
            print(f"{g:5}  " + " ".join(f"{t[f'hg_{g}_why_{w}'] / ticks:8.3f}" for w in WHY[:6]))
    if "new" in out and "old" in out:
        ratio = out["new"]["death_rate"] / out["old"]["death_rate"]
        print(f"criterion: death rate new / old = {ratio:.2f} "
              f"({'newcomers weaker' if ratio >= 1.2 else 'below 1.2'})")


def by_size(files):
    """Per 500-Tick step, grouped by hunters (0.5 and above) at the start: hunter ticks by
    generation group, hunter zero-HP deaths by what took the last HP, and the death rate of
    each generation group."""
    acc = {s: {} for s in SIZES}

    def add(s, k, v):
        s[k] = s.get(k, 0.) + v

    for path in files:
        r = rows(path)
        for a, b in zip(r, r[1:]):
            n = sum(int(a[f"herbivore_diet_hist{k}"]) for k in range(5, 10))
            box = next((x for x in SIZES if x[0] <= n <= x[1]), None)
            if box is None:
                continue
            s = acc[box]
            for g in GROUPS:
                add(s, f"{g}_ticks", delta(a, b, f"hg_{g}_ticks"))
                add(s, f"{g}_deaths", sum(delta(a, b, f"hg_{g}_death_{k}") for k in DEATHS))
                add(s, f"{g}_births", delta(a, b, f"hg_{g}_births"))
            for z in ZERO:
                add(s, z, sum(delta(a, b, f"zero_d{c}_{z}") for c in (2, 3)))
    print("\n-- by hunter group size (0-200000): share of hunter ticks new/mid/old |"
          " zero-HP hunter deaths hunger/toxin/unknown | deaths/1k and births/1k new, mid, old")
    for (lo, hi), s in acc.items():
        ticks = sum(s[f"{g}_ticks"] for g in GROUPS)
        if ticks <= 0:
            continue
        zero = sum(s[z] for z in ZERO)
        rates = []
        for g in GROUPS:
            gt = s[f"{g}_ticks"]
            rates.append(f"{1000 * s[f'{g}_deaths'] / gt:.3f}/{1000 * s[f'{g}_births'] / gt:.3f}"
                         if gt > 0 else "-")
        print(f"{lo:>3}-{hi if hi < 10 ** 9 else '':<4} "
              + " ".join(f"{s[f'{g}_ticks'] / ticks:.3f}" for g in GROUPS)
              + " | " + " ".join(f"{s[z] / max(zero, 1):.3f}" for z in ZERO) + f" (n={int(zero)})"
              + " | " + "  ".join(rates))


def main():
    run_dir = sys.argv[1]
    files = sorted(glob.glob(os.path.join(run_dir, "*", "STD1203_9*.csv")))
    print(f"files: {len(files)}")
    if len(sys.argv) > 2:
        total, same, cols = check_identical(run_dir, sys.argv[2])
        print(f"identical check: {same}/{total} rows equal over {cols} columns")
    names = ["<0.3", "0.3-0.5", "0.5-0.7", ">=0.7"]
    for lo, hi in [(0, 100000), (100000, 200000), (0, 200000)]:
        t = window(files, lo, hi)
        print(f"\n=== {lo}-{hi} Ticks\nzero-HP deaths (not kills) by what took the last HP:"
              " hunger toxin unknown (n)")
        for c in range(4):
            z = [t[f"zero_d{c}_{k}"] for k in ZERO]
            n = sum(z)
            print(f"{names[c]:8} " + " ".join(f"{x / max(n, 1):.3f}" for x in z) + f"  ({int(n)})")
        z = [sum(t[f"zero_d{c}_{k}"] for c in (2, 3)) for k in ZERO]
        n = sum(z)
        share = max(z[0], z[1]) / max(n, 1)
        print(f"0.5 and above: " + " ".join(f"{x / max(n, 1):.3f}" for x in z)
              + f"  ({int(n)}); the larger of hunger and toxin holds {share:.2f}"
              + (" (6 in 10 or more)" if share >= 0.6 else " (below 6 in 10)"))
        group_report(t, f"{lo}-{hi}")
    by_size(files)


if __name__ == "__main__":
    main()
