"""Issue #87 stage 0: how the walls act on the ecology (reads diet_goal CSVs with wall_* columns).

Usage: python tools/analyze_issue87_s0.py <run dir> [control run dir]

<run dir> holds <arm>_<seed>.csv files (e.g. exp-results unified-s0/run-*/w). With a control
run dir (stage 3, same arms and seeds), the columns both runs have are compared row by row.

Ratios (decided before the run, Issue #87 comment of 2026-12-01):
- density: share of plants / prey / predators in the edge band (time average over records,
  individuals weighted) divided by the band's share of the area (22.6% for 2000 x 2000, band 120)
- per capita (edge band / interior): kills and attacks per prey record, births per parent record
- "large" when a ratio is below 0.8 or above 1.25 in at least 6 of 8 seeds
"""
import csv
import glob
import math
import os
import statistics
import sys

BAND = 120.0
WIDTH = HEIGHT = 2000.0
LOW, HIGH = 0.8, 1.25

ARMS = [
    ("今の標準", "DE_H20_M15_K50_RK"),
    ("U2", "DE_H20_M15_K75_RK_UN20_UC5_UO_UD10_UA10_KB60_KN_PT_PL_PS_PG400"),
    ("U3", "DE_H20_M15_K75_RK_UN20_UC5_UO_UD10_UA10_KB60_KN_PT_PL_PS_PG400_PR20_CP20_CS20"),
]


def area_shares():
    inner = (WIDTH - 2 * BAND) * (HEIGHT - 2 * BAND)
    return 1 - inner / (WIDTH * HEIGHT), 4 * BAND * BAND / (WIDTH * HEIGHT)


def read(path):
    with open(path, newline="") as f:
        return list(csv.DictReader(f))


def ratio(a, b):
    return a / b if b else math.nan


def seed_stats(rows):
    """Ratios for one run (one arm, one seed)."""
    band, corner_area = area_shares()
    num = lambda r, k: float(r[k]) if r[k] != "" else 0.0
    sums = {}
    for what in ["plants", "prey", "predators"]:
        e = sum(num(r, f"wall_{what}_edge") for r in rows)
        c = sum(num(r, f"wall_{what}_corner") for r in rows)
        t = sum(num(r, f"wall_{what}_total") for r in rows)
        sums[what] = (e, c, t)
    last = rows[-1]
    out = {"ticks": int(last["tick"])}
    for what, (e, c, t) in sums.items():
        out[f"density_{what}"] = ratio(ratio(e, t), band)
        out[f"corner_density_{what}"] = ratio(ratio(c, t), corner_area)
    # Per capita: events per individual record, edge band vs interior.
    prey_e, prey_c, prey_t = sums["prey"]
    pred_e, _, pred_t = sums["predators"]
    prey_i, pred_i = prey_t - prey_e, pred_t - pred_e
    for event, (e_pop, i_pop) in {
        "kills": (prey_e, prey_i),
        "attacks": (prey_e, prey_i),
        "prey_births": (prey_e, prey_i),
        "predator_births": (pred_e, pred_i),
    }.items():
        e_n = num(last, f"wall_{event}_edge")
        i_n = num(last, f"wall_{event}_interior")
        out[f"per_capita_{event}"] = ratio(ratio(e_n, e_pop), ratio(i_n, i_pop))
        out[f"n_{event}"] = e_n + i_n
    out["corner_per_capita_kills"] = ratio(
        ratio(num(last, "wall_kills_corner"), prey_c), ratio(num(last, "wall_kills_interior"), prey_i)
    )
    out["n_corner_kills"] = num(last, "wall_kills_corner")
    plants_e = num(last, "wall_plant_births_edge")
    plants_i = num(last, "wall_plant_births_interior")
    out["plant_births_edge_share"] = ratio(ratio(plants_e, plants_e + plants_i), band)
    out["seeds_on_wall_per_1000_plants"] = 1000 * ratio(num(last, "wall_seeds_on_wall"), plants_e + plants_i)
    moves, pushes = num(last, "wall_animal_moves"), num(last, "wall_animal_pushes")
    flee_moves, flee_pushes = num(last, "wall_flee_moves"), num(last, "wall_flee_pushes")
    out["pushes_per_1000_moves"] = 1000 * ratio(pushes, moves)
    out["flee_pushes_per_1000"] = 1000 * ratio(flee_pushes, flee_moves)
    out["other_pushes_per_1000"] = 1000 * ratio(pushes - flee_pushes, moves - flee_moves)
    out["flee_vs_other_pushes"] = ratio(out["flee_pushes_per_1000"], out["other_pushes_per_1000"])
    out["turns_per_1000_moves"] = 1000 * ratio(num(last, "wall_animal_turns"), moves)
    out["carnivore_pushes_per_1000"] = 1000 * ratio(
        num(last, "wall_carnivore_pushes"), num(last, "wall_carnivore_moves")
    )
    return out


RATIO_KEYS = [
    ("density_plants", "植物の密度（端の帯 ÷ 面積の割合）"),
    ("density_prey", "獲物の密度"),
    ("density_predators", "捕食者の密度"),
    ("corner_density_prey", "獲物の密度（角）"),
    ("corner_density_predators", "捕食者の密度（角）"),
    ("per_capita_kills", "1 体あたり捕食で死ぬ（端 ÷ 内側）"),
    ("per_capita_attacks", "1 体あたり攻撃される"),
    ("corner_per_capita_kills", "1 体あたり捕食で死ぬ（角 ÷ 内側）"),
    ("per_capita_prey_births", "1 体あたり出生（獲物の親）"),
    ("per_capita_predator_births", "1 体あたり出生（捕食者の親）"),
    ("plant_births_edge_share", "植物の出生（端の帯の割合 ÷ 面積の割合）"),
]
RATE_KEYS = [
    ("pushes_per_1000_moves", "動物の移動 1000 回あたり壁で短くなった"),
    ("flee_pushes_per_1000", "  逃げているとき"),
    ("other_pushes_per_1000", "  逃げていないとき"),
    ("flee_vs_other_pushes", "  逃げているとき ÷ 逃げていないとき"),
    ("turns_per_1000_moves", "動物の移動 1000 回あたり壁で向きを変えた"),
    ("carnivore_pushes_per_1000", "肉食の体の移動 1000 回あたり壁で短くなった"),
    ("seeds_on_wall_per_1000_plants", "新しい植物 1000 本あたり壁の上に置かれた種子"),
]


def fmt(x, digits=2):
    return "—" if x is None or (isinstance(x, float) and math.isnan(x)) else f"{x:.{digits}f}"


def summarize(stats, key):
    values = [s[key] for s in stats if not math.isnan(s[key])]
    if not values:
        return "—", 0, 0, 0
    low = sum(v < LOW for v in values)
    high = sum(v > HIGH for v in values)
    return fmt(statistics.median(values)), len(values), low, high


def compare(run_dir, control_dir):
    """Row-by-row identity of the columns both runs have."""
    total, mismatched = 0, []
    for _, arm in ARMS:
        for path in sorted(glob.glob(os.path.join(run_dir, f"{arm}_9*.csv"))):
            control = os.path.join(control_dir, os.path.basename(path))
            if not os.path.exists(control):
                mismatched.append((os.path.basename(path), "no control"))
                continue
            a, b = read(path), read(control)
            shared = [k for k in b[0].keys() if k in a[0]]
            if len(a) != len(b):
                mismatched.append((os.path.basename(path), f"rows {len(a)} vs {len(b)}"))
                continue
            for ra, rb in zip(a, b):
                if any(ra[k] != rb[k] for k in shared):
                    mismatched.append((os.path.basename(path), f"tick {ra['tick']}"))
                    break
            total += 1
    return total, len(shared), mismatched


def main():
    run_dir = sys.argv[1]
    band, corner = area_shares()
    print(f"端の帯（{BAND:.0f}）の面積の割合 {band:.4f}、角 {corner:.4f}")
    if len(sys.argv) > 2:
        n, cols, bad = compare(run_dir, sys.argv[2])
        print(f"対照との一致：{n} 実行・共通 {cols} 列、不一致 {len(bad)} {bad[:5]}")
    for name, arm in ARMS:
        stats = []
        for path in sorted(glob.glob(os.path.join(run_dir, f"{arm}_9*.csv"))):
            rows = read(path)
            if rows:
                s = seed_stats(rows)
                s["seed"] = os.path.basename(path)[len(arm) + 1 : -4]
                stats.append(s)
        print(f"\n## {name}（{len(stats)} seed、最後の Tick {sorted({s['ticks'] for s in stats})}）")
        print("| 比 | 中央値 | seed 数 | 0.8 未満 | 1.25 超 | 大きい（6/8 以上） |")
        print("|---|---|---|---|---|---|")
        for key, label in RATIO_KEYS:
            med, n, low, high = summarize(stats, key)
            big = "はい" if n >= 8 and max(low, high) >= 6 else ""
            print(f"| {label} | {med} | {n} | {low} | {high} | {big} |")
        print("\n| 回数 | 中央値 | seed ごと |")
        print("|---|---|---|")
        for key, label in RATE_KEYS:
            values = [s[key] for s in stats]
            finite = [v for v in values if not math.isnan(v)]
            med = fmt(statistics.median(finite)) if finite else "—"
            print(f"| {label} | {med} | {' '.join(fmt(v, 1) for v in values)} |")
        print("\n| seed | " + " | ".join(k for k, _ in RATIO_KEYS[:3] + RATIO_KEYS[5:7]) + " | 捕食数 |")
        print("|---" * 7 + "|")
        for s in stats:
            cells = " | ".join(fmt(s[k]) for k, _ in RATIO_KEYS[:3] + RATIO_KEYS[5:7])
            print(f"| {s['seed']} | {cells} | {s['n_kills']:.0f} |")


if __name__ == "__main__":
    main()
