"""Issue #85 C1 (measurement only): how far apart the colors of toxic and non-toxic animals are,
in the standards and in the one-body world (readings fixed in Issue #85, 2026-12-01). Usage:
python tools/analyze_issue85_c1.py DIR NAME=ARM [NAME=ARM ...]
Windows 10000..30000 (where the mimicry criteria were read) and 50000..100000.
Separated if the share of non-toxic animals near a toxic color is <= 0.8; not separated if
>= 0.95; partly in between.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

WINDOWS = [(10000, 30000), (50000, 100000)]
KEYS = [
    ("nontoxic_near_toxic_color", "無毒が有毒の色の近くにいる割合"),
    ("nontoxic_toxic_color_distance", "無毒から一番近い有毒の色までの距離"),
    ("toxic_near_nontoxic_color", "有毒が無毒の色の近くにいる割合"),
    ("color_spread", "色の広がり（平均の色からの距離）"),
    ("toxic_nontoxic_mean_color_distance", "有毒と無毒の平均の色の距離"),
]


def verdict(near):
    if near is None:
        return "—"
    if near <= 0.8:
        return "分かれている"
    if near >= 0.95:
        return "分かれていない"
    return "一部"


def main():
    directory = sys.argv[1]
    found = runs(directory)
    arms = [tuple(a.split("=", 1)) for a in sys.argv[2:]]
    for lo, hi in WINDOWS:
        print(f"### {lo}〜{hi} Tick（8 seed の平均）")
        print("| 条件 | " + " | ".join(label for _, label in KEYS) + " | 判断 |")
        print("|" + "---|" * (len(KEYS) + 2))
        for name, arm in arms:
            seeds = found[arm]
            per_seed = {
                k: [mean([r[k] for r in rows if lo <= r["tick"] <= hi]) for rows in seeds.values()]
                for k, _ in KEYS
            }
            vals = {k: mean(v) for k, v in per_seed.items()}
            cells = " | ".join(fmt(vals[k], 3) for k, _ in KEYS)
            print(f"| {name} | {cells} | {verdict(vals['nontoxic_near_toxic_color'])} |")
        print()
    print("### seed ごと（無毒が有毒の色の近くにいる割合、10000〜30000 / 50000〜100000）")
    print("| 条件 | " + " | ".join(str(s) for s in sorted(next(iter(found.values())))) + " |")
    print("|" + "---|" * 9)
    for name, arm in arms:
        cells = []
        for sd, rows in sorted(found[arm].items()):
            a, b = (
                mean([r["nontoxic_near_toxic_color"] for r in rows if lo <= r["tick"] <= hi])
                for lo, hi in WINDOWS
            )
            cells.append(f"{fmt(a, 2)} / {fmt(b, 2)}")
        print(f"| {name} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
