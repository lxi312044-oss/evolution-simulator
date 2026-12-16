#!/usr/bin/env python3
"""Issue #93 stage 0: what limits the hunters (diet value 0.5 and above).

Usage: analyze_issue93_s0.py RUN_DIR [CONTROL_DIR]

RUN_DIR holds a/ and b/ with STD1203_<seed>.csv (the run with the new counters). CONTROL_DIR,
when given, holds a/ and b/ with STD1202_TP50_TR50_<seed>.csv (Issue #92 stage 3, the same
arm): every column the control has must match the run row for row, apart from `arm`.

Diet classes: 0 below 0.3, 1 from 0.3 to below 0.5, 2 from 0.5 to below 0.7, 3 at 0.7 and above.
"""
import csv
import glob
import os
import statistics as st
import sys

NAMES = ["<0.3", "0.3-0.5", "0.5-0.7", ">=0.7"]
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
COST = ["basal", "move", "attack", "resist", "toxin", "injury", "offspring", "work"]
GATE = ["capacity", "age", "cooldown", "hp", "energy", "satiety", "food", "body_n",
        "reserve_n", "transfer_e", "born"]
STATE = ["hp_max", "speed", "vision", "aggression", "fear", "age", "reserve", "stomach", "hp"]
WINDOWS = [(0, 100000), (100000, 200000)]


def rows(path):
    with open(path) as f:
        return list(csv.DictReader(f))


def check_identical(run_dir, control_dir):
    total, same, files = 0, 0, 0
    for path in sorted(glob.glob(os.path.join(control_dir, "*", "STD1202_TP50_TR50_9*.csv"))):
        seed = path.rsplit("_", 1)[1]
        new = glob.glob(os.path.join(run_dir, "*", f"STD1203_{seed}"))
        assert len(new) == 1, (seed, new)
        old_rows, new_rows = rows(path), rows(new[0])
        assert len(old_rows) == len(new_rows), (seed, len(old_rows), len(new_rows))
        keys = [k for k in old_rows[0] if k != "arm"]
        for a, b in zip(old_rows, new_rows):
            total += 1
            same += all(a[k] == b[k] for k in keys)
        files += 1
    return files, total, same, len(keys)


def window(files, lo, hi):
    t = {}
    for path in files:
        r = rows(path)
        a = next(x for x in r if int(x["tick"]) == lo)
        b = next(x for x in r if int(x["tick"]) == hi)
        for k, v in b.items():
            try:
                t[k] = t.get(k, 0.) + float(v or 0) - float(a[k] or 0)
            except ValueError:
                pass
    return t


def per_class(t, d):
    at = sum(t[f"why_d{d}_{w}"] for w in WHY)
    out = {"ticks": at}
    out["births"] = sum(t[f"birth_d{d}_to_d{c}"] for c in range(4))
    deaths = [t[f"death_d{d}_{c}"] for c in ("pred", "age", "other")]
    out["deaths"] = sum(deaths)
    out["death_parts"] = [x / max(out["deaths"], 1) for x in deaths]
    out["killers"] = [t[f"kill_d{k}_to_d{d}"] for k in range(4)]
    out["death_age"] = t[f"death_age_d{d}"] / max(out["deaths"], 1)
    out["gain"] = sum(t[f"{w}_e_d{d}"] for w in ("plant", "meat", "carcass")) / at
    out["gain_parts"] = [t[f"{w}_e_d{d}"] / at for w in ("plant", "meat", "carcass")]
    out["cost"] = [t[f"cost_d{d}_{k}"] / at for k in COST]
    gates = [t[f"gate_d{d}_{g}"] for g in GATE]
    out["gates"] = gates
    out["food_chance"] = t[f"food_chance_d{d}"] / max(t[f"food_draws_d{d}"], 1)
    out["state"] = [t[f"state_d{d}_{s}"] / at for s in STATE]
    out["why"] = [t[f"why_d{d}_{w}"] / at for w in WHY]
    out["chase"] = t[f"chase_d{d}"]
    out["kills"] = t[f"kill_d{d}"]
    return out


def gate_shares(gates, adult_only):
    born = gates[GATE.index("born")]
    blocked = [g for i, g in enumerate(gates) if GATE[i] != "born"
               and not (adult_only and GATE[i] in ("age", "capacity"))]
    total = sum(blocked)
    names = [n for n in GATE if n != "born" and not (adult_only and n in ("age", "capacity"))]
    return dict(zip(names, [x / total if total else 0. for x in blocked])), born


def density(files):
    """Per 500-Tick step: hunters (0.5 and above) at the start; their deaths, the deaths among
    them by hunters 0.5 and above, and their births, over their animal-ticks in the step."""
    bins = [(1, 4), (5, 19), (20, 49), (50, 10 ** 9)]
    acc = {b: [0., 0., 0., 0., 0] for b in bins}
    for path in files:
        r = rows(path)
        for a, b in zip(r, r[1:]):
            n = sum(int(a[f"herbivore_diet_hist{k}"]) for k in range(5, 10))
            box = next((x for x in bins if x[0] <= n <= x[1]), None)
            if box is None:
                continue
            d = lambda k: float(b[k]) - float(a[k])
            ticks = sum(d(f"why_d{c}_{w}") for c in (2, 3) for w in WHY)
            deaths = sum(d(f"death_d{c}_{x}") for c in (2, 3) for x in ("pred", "age", "other"))
            hh = sum(d(f"kill_d{k}_to_d{v}") for k in (2, 3) for v in (2, 3))
            births = sum(d(f"birth_d{c}_to_d{x}") for c in (2, 3) for x in range(4))
            s = acc[box]
            s[0] += ticks
            s[1] += deaths
            s[2] += hh
            s[3] += births
            s[4] += 1
    return acc


def density_detail(files):
    """Like `density`, with the deaths split by cause and killer, births from parents below 0.5,
    and the state of the hunters, per size of the hunter group."""
    bins = [(1, 4), (5, 19), (20, 49), (50, 10 ** 9)]
    acc = {b: {} for b in bins}

    def add(s, k, v):
        s[k] = s.get(k, 0.) + v

    for path in files:
        r = rows(path)
        for a, b in zip(r, r[1:]):
            n = sum(int(a[f"herbivore_diet_hist{k}"]) for k in range(5, 10))
            box = next((x for x in bins if x[0] <= n <= x[1]), None)
            if box is None:
                continue
            d = lambda k: float(b[k]) - float(a[k])
            s = acc[box]
            add(s, "steps", 1)
            add(s, "prey", sum(int(a[f"herbivore_diet_hist{k}"]) for k in range(5)))
            add(s, "tick", int(a["tick"]))
            for c in (2, 3):
                add(s, "ticks", sum(d(f"why_d{c}_{w}") for w in WHY))
                for w in WHY:
                    add(s, "why_" + w, d(f"why_d{c}_{w}"))
                for x in ("age", "other"):
                    add(s, "death_" + x, d(f"death_d{c}_{x}"))
                add(s, "by_low", sum(d(f"kill_d{k}_to_d{c}") for k in (0, 1)))
                add(s, "by_high", sum(d(f"kill_d{k}_to_d{c}") for k in (2, 3)))
                add(s, "births", sum(d(f"birth_d{c}_to_d{x}") for x in range(4)))
                add(s, "from_low", sum(d(f"birth_d{p}_to_d{c}") for p in (0, 1)))
                add(s, "gain", sum(d(f"{w}_e_d{c}") for w in ("plant", "meat", "carcass")))
                add(s, "reserve", d(f"state_d{c}_reserve"))
                add(s, "chase", d(f"chase_d{c}"))
                add(s, "kill", d(f"kill_d{c}"))
    return acc


def main():
    run_dir = sys.argv[1]
    files = sorted(glob.glob(os.path.join(run_dir, "*", "STD1203_9*.csv")))
    print(f"files: {len(files)}")
    if len(sys.argv) > 2:
        f, total, same, cols = check_identical(run_dir, sys.argv[2])
        print(f"identical check: {f} seeds, {same}/{total} rows equal over {cols} columns")
    for lo, hi in WINDOWS:
        t = window(files, lo, hi)
        span = (hi - lo) * len(files)
        c = [per_class(t, d) for d in range(4)]
        print(f"\n=== {lo}-{hi} Ticks")
        print("class     N      births/1k deaths/1k  pred  age  other  age@death  E in/tick (plant meat carcass)")
        for d in range(4):
            x = c[d]
            print(f"{NAMES[d]:8} {x['ticks'] / span:7.1f}  {1000 * x['births'] / x['ticks']:8.3f} "
                  f"{1000 * x['deaths'] / x['ticks']:8.3f}  "
                  + " ".join(f"{p:.2f}" for p in x["death_parts"])
                  + f"  {x['death_age']:8.0f}  {x['gain']:.4f} ("
                  + " ".join(f"{g:.4f}" for g in x["gain_parts"]) + ")")
        print("\nkillers of each class (row = victim, columns = killer class)")
        for d in range(4):
            k = c[d]["killers"]
            s = sum(k)
            print(f"{NAMES[d]:8} " + " ".join(f"{x / s if s else 0:.2f}" for x in k) + f"  (n={int(s)})")
        print("\nenergy spent per animal-tick: " + " ".join(COST) + " | total | net")
        for d in range(4):
            x = c[d]
            tot = sum(x["cost"])
            print(f"{NAMES[d]:8} " + " ".join(f"{v:.4f}" for v in x["cost"])
                  + f" | {tot:.4f} | {x['gain'] - tot:+.4f}")
        for adult in (False, True):
            label = "adults past the age gate" if adult else "all checks"
            print(f"\nreproduction gates, share of checks that did not give birth ({label})")
            for d in range(4):
                shares, born = gate_shares(c[d]["gates"], adult)
                print(f"{NAMES[d]:8} " + " ".join(f"{k}:{v:.3f}" for k, v in shares.items())
                      + f"  born={int(born)}  food chance={c[d]['food_chance']:.3f}")
        print("\nbody and state (means over animal-ticks)")
        print("class    " + " ".join(f"{s:>9}" for s in STATE))
        for d in range(4):
            print(f"{NAMES[d]:8} " + " ".join(f"{v:9.3f}" for v in c[d]["state"]))
        print("\nwhat they did (share of ticks)")
        for d in range(4):
            print(f"{NAMES[d]:8} " + " ".join(f"{w}:{v:.3f}" for w, v in zip(WHY, c[d]["why"])))
        # The criteria fixed in the plan, for classes 2 and 3 against class 0.
        print("\ncriteria (against <0.3)")
        base = c[0]
        sb, _ = gate_shares(base["gates"], False)
        sb_a, _ = gate_shares(base["gates"], True)
        for d in (2, 3):
            x = c[d]
            sx, _ = gate_shares(x["gates"], False)
            sx_a, _ = gate_shares(x["gates"], True)
            a = [k for k in sx if sx[k] - sb[k] >= 0.10]
            a_adult = [k for k in sx_a if sx_a[k] - sb_a[k] >= 0.10]
            net = x["gain"] - sum(x["cost"])
            net0 = base["gain"] - sum(base["cost"])
            ratio = (x["deaths"] / x["ticks"]) / (base["deaths"] / base["ticks"])
            print(f"{NAMES[d]}: A gates +10pt: {a or 'none'} (adults: {a_adult or 'none'}); "
                  f"B net E {net:+.4f} vs {net0:+.4f}; C death rate x{ratio:.2f}")
        victims = c[0]["killers"]
        print(f"D share of <0.3 killed by 0.5 and above: {(victims[2] + victims[3]) / sum(victims):.3f}")
    print("\nE density (0-200000, steps of 500 Ticks, hunters 0.5 and above at the start)")
    print("hunters   steps   deaths/1k  of which by hunters/1k  births/1k")
    for (lo, hi), s in density(files).items():
        if s[0] > 0:
            print(f"{lo:>3}-{hi if hi < 10 ** 9 else '':<4} {s[4]:6d}  {1000 * s[1] / s[0]:9.3f}  "
                  f"{1000 * s[2] / s[0]:9.3f}  {1000 * s[3] / s[0]:9.3f}")


    print("\nE detail (per 1000 hunter-ticks): killed by <0.5, killed by >=0.5, age, hunger or toxin |"
          " births, arrivals from parents <0.5 | prey (<0.5) | mean Tick | E/tick reserve |"
          " hunt noprey full | kills per chase")
    for (lo, hi), s in density_detail(files).items():
        t = s["ticks"]
        if t <= 0:
            continue
        k = 1000 / t
        print(f"{lo:>3}-{hi if hi < 10 ** 9 else '':<4} {k * s['by_low']:.3f} {k * s['by_high']:.3f} "
              f"{k * s['death_age']:.3f} {k * s['death_other']:.3f} | {k * s['births']:.3f} "
              f"{k * s['from_low']:.3f} | {s['prey'] / s['steps']:.0f} | {s['tick'] / s['steps']:.0f} | "
              f"{s['gain'] / t:.4f} {s['reserve'] / t:.3f} | {s['why_hunt'] / t:.3f} "
              f"{s['why_noprey'] / t:.3f} {s['why_full'] / t:.3f} | {s['kill'] / max(s['chase'], 1):.3f}")


if __name__ == "__main__":
    main()
