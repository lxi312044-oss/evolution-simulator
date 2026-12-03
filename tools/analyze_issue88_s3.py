#!/usr/bin/env python3
"""Issue #88 stage 3: do the deep population drops recur, and who kills during them? Reads
Issue #88 stage 1 (B, B0) and stage 0 (S, L0). Readings were fixed in Issue #88 before the
analysis. Observation only.

Usage: python tools/analyze_issue88_s3.py STAGE1_ROOT STAGE0_ROOT   (each with a/ and b/)

A drop: on the 500-Tick count of all animals, a fall from a peak to half or less. The trough is
the lowest count after it; once the count rises above twice the trough, the next peak is sought.
"""
import os
import statistics as st
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, runs  # noqa: E402

ARMS = [("S（今の標準）", "STD1203", 1), ("L0（S・学習なし）", "STD1203_LX", 1),
        ("B（色を分けて始める）", "STD1203_IC_TF0", 0), ("B0（B・学習なし）", "STD1203_IC_TF0_LX", 0)]
PERIODS = [(0, 10000), (10000, 50000), (50000, 200000)]
CLASSES = ["0.3 未満", "0.3〜0.5", "0.5〜0.7", "0.7 以上"]
BINS = [range(0, 3), range(3, 5), range(5, 7), range(7, 10)]


def drops(rows):
    out, peak, trough = [], None, None
    for r in rows:
        v = r["herbivores"]
        if trough is None:
            if peak is None or v > peak["herbivores"]:
                peak = r
            elif v <= peak["herbivores"] / 2:
                trough = r
        else:
            if v < trough["herbivores"]:
                trough = r
            elif v > 2 * trough["herbivores"]:
                out.append((peak, trough))
                peak, trough = r, None
    if trough is not None:
        out.append((peak, trough))
    return out


def main():
    roots = sys.argv[1:3]
    data = {}
    for name, arm, k in ARMS:
        a, b = runs(os.path.join(roots[k], "a")), runs(os.path.join(roots[k], "b"))
        data[arm] = {**a[arm], **b[arm]}

    print("## 落ち込みの回数と深さ（seed ごとの値の中央値）")
    print("| 世界 | 期間 | 20000 Tick あたりの回数 | 深さ（谷 / 山） | 谷の数 | 山の数 | 谷での植物 / 山での植物 |")
    print("|---|---|---:|---:|---:|---:|---:|")
    verdict = {}
    for name, arm, _ in ARMS:
        for lo, hi in PERIODS:
            rate, depth, low, high, plant = [], [], [], [], []
            for rows in data[arm].values():
                ds = [d for d in drops(rows) if lo < d[1]["tick"] <= hi]
                rate.append(len(ds) * 20000 / (hi - lo))
                for p, t in ds:
                    depth.append(t["herbivores"] / p["herbivores"])
                    low.append(t["herbivores"])
                    high.append(p["herbivores"])
                    if p["plants"]:
                        plant.append(t["plants"] / p["plants"])
            med = lambda v: st.median(v) if v else None  # noqa: E731
            print(f"| {name} | {lo}〜{hi} | {fmt(med(rate), 2)} | {fmt(med(depth), 3)} | {fmt(med(low), 0)} | "
                  f"{fmt(med(high), 0)} | {fmt(med(plant), 2)} |")
            if (lo, hi) == PERIODS[-1]:
                verdict[arm] = (med(rate), med(low))

    print("\n## 落ち込みの間（山から谷まで）の殺し：殺した側の食性ごとの割合（16 seed の合計）")
    print("| 世界 | 期間 | 殺しの数 | " + " | ".join(f"殺した側 {c}" for c in CLASSES)
          + " | 殺された側が 0.3 未満 | 動物のうち 0.3 未満の割合 |")
    print("|---|---|---:|" + "---:|" * (len(CLASSES) + 2))
    share0 = {}
    for name, arm, _ in ARMS:
        for lo, hi in ((0, 10000), (10000, 200000)):
            m = [[0.] * 4 for _ in range(4)]
            frac = []
            for rows in data[arm].values():
                by_tick = {r["tick"]: r for r in rows}
                for p, t in drops(rows):
                    if not lo < t["tick"] <= hi:
                        continue
                    for a_ in range(4):
                        for b_ in range(4):
                            k = f"kill_d{a_}_to_d{b_}"
                            m[a_][b_] += t[k] - p[k]
                    for tick in range(int(p["tick"]), int(t["tick"]) + 1, 500):
                        r = by_tick.get(tick)
                        tot = sum(r[f"herbivore_diet_hist{i}"] for i in range(10)) if r else 0
                        if tot:
                            frac.append(sum(r[f"herbivore_diet_hist{i}"] for i in BINS[0]) / tot)
            total = sum(map(sum, m))
            killers = [sum(m[a_]) / total if total else None for a_ in range(4)]
            victims0 = sum(m[a_][0] for a_ in range(4)) / total if total else None
            share0[(arm, lo)] = killers[0]
            print(f"| {name} | {lo}〜{hi} | {total:.0f} | " + " | ".join(fmt(x, 3) for x in killers)
                  + f" | {fmt(victims0, 3)} | {fmt(st.mean(frac) if frac else None, 3)} |")

    print("\n## 判断の目安")
    for name, arm, _ in ARMS:
        rate, low = verdict[arm]
        ok = rate is not None and low is not None and rate >= 1 and low < 150
        print(f"- {name}：50000〜200000 Tick の回数 {fmt(rate, 2)}（1 以上）、谷の数 {fmt(low, 0)}（150 未満） → "
              f"繰り返す深い落ち込み {'○' if ok else '×'}")
    for name, arm, _ in ARMS:
        s0, s1 = share0[(arm, 0)], share0[(arm, 10000)]
        print(f"- {name}：殺しのうち食性 0.3 未満が殺した割合 0〜10000 {fmt(s0, 3)}、10000〜200000 {fmt(s1, 3)}"
              f"（0.5 以上で「主に草食どうし」）")


if __name__ == "__main__":
    main()
