"""Issue #85 H1: safe-meal relief for prey colors, paired with its control by seed
(readings fixed in Issue #85, 2026-12-01). Usage:
python tools/analyze_issue85_h1.py DIR CONTROL NAME=ARM ...
Window 50000..100000 (1000-Tick points). Per seed, against the control:
color variance explained by toxicity higher, share of non-toxic animals near a toxic color
lower, and avoidance of mimics relative to defended (avoid_mimic / avoid_defended) lower.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

W0, W1 = 50000, 100000


def wmean(rows, key):
    return mean([r[key] for r in rows if W0 <= r["tick"] <= W1 and r["tick"] % 1000 == 0])


def diff(rows, key):
    a = next((r for r in rows if r["tick"] == W0), None)
    b = next((r for r in rows if r["tick"] == W1), None)
    return None if a is None or b is None else b[key] - a[key]


def seed_summary(rows):
    s = {
        "r2": wmean(rows, "color_toxicity_r2"),
        "near": wmean(rows, "nontoxic_near_toxic_color"),
        "dist": wmean(rows, "toxic_nontoxic_mean_color_distance"),
        "spread": wmean(rows, "color_spread"),
        "lineages": wmean(rows, "founder_lineages"),
        "toxic_share": mean(
            [r["toxic_animals"] / r["herbivores"] for r in rows
             if W0 <= r["tick"] <= W1 and r["tick"] % 1000 == 0 and r["herbivores"]]
        ),
        "safe": [diff(rows, "uni_safe_bites_toxic"), diff(rows, "uni_safe_bites_nontoxic")],
        "bites": [diff(rows, "uni_bites_toxic"), diff(rows, "uni_bites_nontoxic")],
    }
    ad, am = wmean(rows, "mim_avoid_defended"), wmean(rows, "mim_avoid_mimic")
    s["ad"], s["am"] = ad, am
    s["ratio"] = am / ad if ad and am is not None else None
    return s


def main():
    directory, control = sys.argv[1], sys.argv[2]
    found = runs(directory)
    arms = [("対照", control)] + [tuple(a.split("=", 1)) for a in sys.argv[3:]]
    summ = {arm: {sd: seed_summary(r) for sd, r in found[arm].items()} for _, arm in arms}
    c = summ[control]
    print("### 50000〜100000 Tick（8 seed の平均）と、対照と比べた seed の数")
    print("| 条件 | 毒で説明できる割合 | 対照より高い seed | 無毒が有毒の色の近くにいる割合 | 対照より低い seed | 避ける割合 守られた/擬態 | 擬態÷守られた | 対照より低い seed | 有毒と無毒の平均の色の距離 | 色の広がり | 対照より広い seed | 系統の数 | 有毒（遺伝）の割合 | 毒のない食事の割合 有毒/無毒 |")
    print("|" + "---|" * 14)
    for name, arm in arms:
        ss = summ[arm]
        vals = list(ss.values())

        def better(key, higher):
            if arm == control:
                return "—"
            n = 0
            for sd, s in ss.items():
                x, y = s[key], c.get(sd, {}).get(key)
                if x is not None and y is not None and ((x > y) if higher else (x < y)):
                    n += 1
            return f"{n}/{len(ss)}"

        safe = []
        for k in range(2):
            sb = sum(s["safe"][k] or 0 for s in vals)
            b = sum(s["bites"][k] or 0 for s in vals)
            safe.append(sb / b if b else None)
        print(
            f"| {name} | {fmt(mean([s['r2'] for s in vals]), 3)} | {better('r2', True)} | "
            f"{fmt(mean([s['near'] for s in vals]), 3)} | {better('near', False)} | "
            f"{fmt(mean([s['ad'] for s in vals]), 2)}/{fmt(mean([s['am'] for s in vals]), 2)} | "
            f"{fmt(mean([s['ratio'] for s in vals]), 3)} | {better('ratio', False)} | "
            f"{fmt(mean([s['dist'] for s in vals]), 3)} | {fmt(mean([s['spread'] for s in vals]), 3)} | {better('spread', True)} | "
            f"{fmt(mean([s['lineages'] for s in vals]), 1)} | {fmt(mean([s['toxic_share'] for s in vals]), 3)} | "
            f"{fmt(safe[0], 3)}/{fmt(safe[1], 3)} |"
        )


if __name__ == "__main__":
    main()
