"""Issue #83: judge each option's diet_goal runs against the control (criteria fixed in #83).

Usage: python tools/analyze_issue83.py CONTROL_DIR CONTROL_ARM NAME=DIR:ARM [NAME=DIR:ARM ...]
Criteria (fixed 2026-11-28 before the runs), per option against the control:
  1. mean carnivores (10000..30000, pooled) at least 2 x the control
  2. carnivores present in >= 0.7 of 10000..30000 in >= 6/8 seeds, herbivores extinct in
     <= 2/8 seeds, every run reaches 30000 Ticks
  3. mean herbivores >= 0.7 x the control, and in >= 6/8 seeds the minimum herbivores over
     10000..30000 is >= 0.3 x the control's mean herbivores
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import W0, W1, fmt, mean, runs, summary  # noqa: E402


def stats(found, arm):
    seeds = sorted(found[arm])
    sums = [summary(found[arm][sd]) for sd in seeds]
    mins = [min(r["herbivores"] for r in found[arm][sd] if W0 <= r["tick"] <= W1) for sd in seeds]
    return seeds, sums, mins


def main():
    control_dir, control_arm = sys.argv[1], sys.argv[2]
    _, ctrl, _ = stats(runs(control_dir), control_arm)
    c_carn = mean([s["carnivores"] for s in ctrl])
    c_herb = mean([s["herbivores"] for s in ctrl])
    print("| 案 | 肉食の数（平均） | 対照比 | 1 | 肉食がいた割合（平均） | ≥0.7 の seed | 草食の絶滅 | 完走 | 2 | 草食の数（平均） | 対照比 | 草食の最小が対照平均の0.3倍以上の seed | 3 | 合格 |")
    print("|" + "---|" * 14)
    present_c = sum(1 for s in ctrl if s["present"] is not None and s["present"] >= 0.7)
    print(f"| 対照（現在の標準） | {fmt(c_carn, 1)} | 1 | — | {fmt(mean([s['present'] for s in ctrl]))} | "
          f"{present_c}/{len(ctrl)} | {sum(s['extinct'] for s in ctrl)}/{len(ctrl)} | — | — | {fmt(c_herb, 0)} | 1 | — | — | （対照） |")
    for spec in sys.argv[3:]:
        name, rest = spec.split("=", 1)
        directory, arm = rest.rsplit(":", 1)
        seeds, sums, mins = stats(runs(directory), arm)
        n = len(sums)
        carn = mean([s["carnivores"] for s in sums])
        herb = mean([s["herbivores"] for s in sums])
        present = sum(1 for s in sums if s["present"] is not None and s["present"] >= 0.7)
        extinct = sum(1 for s in sums if s["extinct"])
        complete = all(s["ticks"] >= 30000 for s in sums)
        floor = sum(1 for m in mins if m >= 0.3 * c_herb)
        c1 = carn >= 2 * c_carn
        c2 = present >= math.ceil(n * 3 / 4) and extinct <= n // 4 and complete
        c3 = herb >= 0.7 * c_herb and floor >= math.ceil(n * 3 / 4)
        print(f"| {name} | {fmt(carn, 1)} | {fmt(carn / c_carn)} | {fmt(c1)} | {fmt(mean([s['present'] for s in sums]))} | "
              f"{present}/{n} | {extinct}/{n} | {fmt(complete)} | {fmt(c2)} | {fmt(herb, 0)} | {fmt(herb / c_herb)} | "
              f"{floor}/{n} | {fmt(c3)} | {fmt(c1 and c2 and c3)} |")


if __name__ == "__main__":
    main()
