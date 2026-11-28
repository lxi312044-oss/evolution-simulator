"""Issue #83 diagnosis: what limits carnivores in the current standard (plan fixed in #83).

Usage: python tools/analyze_issue83_diag.py DIR CONTROL_ARM NAME=ARM [NAME=ARM ...]
DIR holds diet_goal CSVs (<arm>_<seed>.csv) with the Issue 83 carn_* columns.
Reading (fixed 2026-11-29 before the run): the factor whose removal raises mean carnivores
(10000..30000) the most is the main candidate; >= 2 x the control is "large", < 1.3 x "small".
Cumulative counts are taken as the difference between Tick 10000 and Tick 30000.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import W0, W1, fmt, mean, runs, summary  # noqa: E402

STEP = 500


def window(rows, key):
    a = next(r[key] for r in rows if r["tick"] == W0)
    b = next(r[key] for r in rows if r["tick"] == W1)
    return b - a


def carn_ticks(rows):
    return sum(r["carnivores"] * STEP for r in rows if W0 < r["tick"] <= W1)


def pooled(found, arm, keys):
    out = {k: 0.0 for k in keys}
    out["carn_ticks"] = 0.0
    for rows in found[arm].values():
        if rows[-1]["tick"] < W1:
            continue
        for k in keys:
            out[k] += window(rows, k)
        out["carn_ticks"] += carn_ticks(rows)
    return out


KEYS = [
    "carnivore_births",
    "carnivore_deaths",
    "carn_deaths_starvation",
    "carn_deaths_age",
    "carn_deaths_toxin",
    "carn_death_prey_visible",
    "carn_death_prey_absent",
    "carn_death_feeding_paused",
    "carn_death_age_total",
    "carn_hunt_attempts",
    "carn_hunt_positive_energy",
    "carn_hunt_energy",
    "carn_target_ticks",
    "carn_search_ticks",
    "carn_satiated_ticks",
    "carn_color_skips",
    "carn_kills_with_meal",
]


def div(a, b):
    return a / b if b else None


def main():
    directory, control = sys.argv[1], sys.argv[2]
    found = runs(directory)
    arms = [("対照（今の標準）", control)] + [tuple(s.split("=", 1)) for s in sys.argv[3:]]
    base = mean([summary(r)["carnivores"] for r in found[control].values()])

    print("### 数")
    print("| 条件 | 肉食の数（平均） | 対照比 | 肉食がいた割合 | 草食の数（平均） | 植物の数（平均） | 草食の絶滅 | 肉食の食性の値（平均） | 完走 |")
    print("|" + "---|" * 9)
    for name, arm in arms:
        sums = [summary(found[arm][sd]) for sd in sorted(found[arm])]
        w = [r for sd in found[arm] for r in found[arm][sd] if W0 <= r["tick"] <= W1 and r["tick"] % 1000 == 0]
        carn = mean([s["carnivores"] for s in sums])
        print(f"| {name} | {fmt(carn, 1)} | {fmt(carn / base)} | {fmt(mean([s['present'] for s in sums]))} | "
              f"{fmt(mean([s['herbivores'] for s in sums]), 0)} | {fmt(mean([r['plants'] for r in w]), 0)} | "
              f"{sum(s['extinct'] for s in sums)}/{len(sums)} | {fmt(mean([r['carnivore_diet_mean'] for r in w]))} | "
              f"{sum(1 for s in sums if s['ticks'] >= W1)}/{len(sums)} |")

    print()
    print("### 出産と死（10000〜30000 Tick、8 seed の合計。率は肉食 1 体 1000 Tick あたり）")
    print("| 条件 | 出産 | 死亡 | 出産率 | 死亡率 | 餓死 | 寿命 | 毒 | 餓死の割合 | 死んだ時に獲物が見えていた | 獲物がいなかった | 食べるのを休んでいた | 死亡時の年齢（平均） |")
    print("|" + "---|" * 13)
    for name, arm in arms:
        p = pooled(found, arm, KEYS)
        k = p["carn_ticks"] / 1000
        deaths = p["carn_deaths_starvation"] + p["carn_deaths_age"] + p["carn_deaths_toxin"]
        print(f"| {name} | {p['carnivore_births']:.0f} | {p['carnivore_deaths']:.0f} | {fmt(div(p['carnivore_births'], k))} | "
              f"{fmt(div(p['carnivore_deaths'], k))} | {p['carn_deaths_starvation']:.0f} | {p['carn_deaths_age']:.0f} | "
              f"{p['carn_deaths_toxin']:.0f} | {fmt(div(p['carn_deaths_starvation'], deaths))} | "
              f"{fmt(div(p['carn_death_prey_visible'], deaths))} | {fmt(div(p['carn_death_prey_absent'], deaths))} | "
              f"{fmt(div(p['carn_death_feeding_paused'], deaths))} | {fmt(div(p['carn_death_age_total'], deaths), 0)} |")

    print()
    print("### 狩り（肉食 1 体 1000 Tick あたり。割合は肉食の Tick に対して）")
    print("| 条件 | かみつき | エネルギーを得た割合 | 得たエネルギー | 1 回あたり | 食事のある仕留め | 獲物を追っていた割合 | 探していた割合 | 満腹で休んでいた割合 | 色で避けた回数 |")
    print("|" + "---|" * 10)
    for name, arm in arms:
        p = pooled(found, arm, KEYS)
        k = p["carn_ticks"] / 1000
        ticks = p["carn_target_ticks"] + p["carn_search_ticks"]
        print(f"| {name} | {fmt(div(p['carn_hunt_attempts'], k), 1)} | "
              f"{fmt(div(p['carn_hunt_positive_energy'], p['carn_hunt_attempts']))} | "
              f"{fmt(div(p['carn_hunt_energy'], k), 1)} | {fmt(div(p['carn_hunt_energy'], p['carn_hunt_attempts']))} | "
              f"{fmt(div(p['carn_kills_with_meal'], k))} | {fmt(div(p['carn_target_ticks'], ticks))} | "
              f"{fmt(div(p['carn_search_ticks'], ticks))} | {fmt(div(p['carn_satiated_ticks'], ticks))} | "
              f"{fmt(div(p['carn_color_skips'], k), 1)} |")


if __name__ == "__main__":
    main()
