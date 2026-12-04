#!/usr/bin/env python3
"""Issue #88 stage 4: the founder-color comparison of stage 1 with herbivores (diet value below
0.3) not hunting (`NH30`): BN against BN0 (no prey color learning), with stage 1's B and B0 as
the reference without NH30. Readings F1, F2 and E1-E3 were fixed in Issue #88 before the runs.

Usage: python tools/analyze_issue88_s4.py RUN_ROOT STAGE1_ROOT [ARM ARM0 LABEL]
(each root with a/ and b/). Issue #88 stage 5 passes its own world (ARM, with learning) and
control (ARM0, without) in place of BN and BN0, with a short LABEL for them.
RUN_ROOT a/ also holds a 30000-Tick reproduction of B (STD1203_IC_TF0) that must equal the
first rows of stage 1's B.
"""
import glob
import os
import statistics as st
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, runs  # noqa: E402
from analyze_issue88_s0 import group_rates  # noqa: E402
from analyze_issue88_s1 import NEAR, both_present, near_share, pooled, same_prefix, window  # noqa: E402
from analyze_issue88_s2 import loss, series  # noqa: E402

B, B0 = "STD1203_IC_TF0", "STD1203_IC_TF0_LX"
BN, BN0 = "STD1203_IC_TF0_NH30", "STD1203_IC_TF0_NH30_LX"
ARMS = [("B（参照）", B, 1), ("B0（参照）", B0, 1), ("BN（草食は狩らない）", BN, 0),
        ("BN0（BN・学習なし）", BN0, 0)]
END = 200000
CLASS_BINS = [range(0, 3), range(3, 5), range(5, 7), range(7, 10)]


def first_trough(rows):
    s = series(rows)
    peak = max((x for x in s if x["tick"] <= 10000), key=lambda x: x["animals"])
    after = [x for x in s if peak["tick"] < x["tick"] <= peak["tick"] + 10000]
    return peak, min(after, key=lambda x: x["animals"])


def main():
    global BN, BN0, ARMS
    root, stage1 = sys.argv[1:3]
    if len(sys.argv) > 5:
        BN, BN0, label = sys.argv[3:6]
        ARMS = ARMS[:2] + [(f"{label}（学習あり）", BN, 0), (f"{label}0（学習なし）", BN0, 0)]
    roots = [root, stage1]
    data = {}
    for _, arm, k in ARMS:
        a, b = runs(os.path.join(roots[k], "a")), runs(os.path.join(roots[k], "b"))
        data[arm] = {**a.get(arm, {}), **b.get(arm, {})}

    print("## 再現の確認（B、30000 Tick）")
    res = []
    for path in sorted(glob.glob(os.path.join(root, "a", f"{B}_9*.csv"))):
        ok, n, k = same_prefix(path, os.path.join(stage1, "a", os.path.basename(path)))
        res.append(ok)
    print(f"- {sum(res)}/{len(res)} seed が段階 1 の B と全行一致（各 {n} 行、{k} 列）" if res else "- 確認の実行がない")

    print("\n## 世界ごとのまとめ（seed ごとの値の中央値、または 16 seed 中の数）")
    print("| 世界 | 200000 Tick まで | 最後に動物がいた | 最初の山 | 最初の谷 | 有毒が残った | 無毒が残った | "
          "負けた側が消えた Tick | 150000〜200000 に両方いた | 後半の動物の数 | 後半の食性 0.3 以上の割合 |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    summary = {}
    for name, arm, _ in ARMS:
        seeds = data[arm]
        done = sum(1 for r in seeds.values() if r[-1]["tick"] >= END)
        alive = sum(1 for r in seeds.values() if r[-1]["herbivores"] > 0)
        peaks, troughs, gone, kept = [], [], [], {"tox": 0, "non": 0}
        both = 0
        animals, hunters = [], []
        for rows in seeds.values():
            p, t = first_trough(rows)
            peaks.append(p["animals"])
            troughs.append(t["animals"])
            loser, tick = loss(series(rows))
            kept["non" if loser == "tox" else "tox"] += 1
            w = window(rows, 150000, END)
            if both_present(w):
                both += 1
                tick = END
            gone.append(tick)
            late = [r for r in rows if 100000 <= r["tick"] <= END]
            animals.append(st.mean(r["herbivores"] for r in late))
            tot = sum(sum(r[f"herbivore_diet_hist{i}"] for i in range(10)) for r in late)
            hi = sum(sum(r[f"herbivore_diet_hist{i}"] for i in range(3, 10)) for r in late)
            hunters.append(hi / tot if tot else 0.)
        summary[arm] = {"trough": st.median(troughs), "gone": st.median(gone), "both": both}
        print(f"| {name} | {done}/16 | {alive} | {st.median(peaks):.0f} | {st.median(troughs):.0f} | {kept['tox']} | "
              f"{kept['non']} | {st.median(gone):.0f} | {both} | {st.median(animals):.0f} | {fmt(st.median(hunters), 3)} |")
    print("- 両方の性質が最後まで残った seed は、「負けた側が消えた Tick」を 200000 として数えた")

    print("\n## 無毒のうち、守られた動物の色から 0.25 未満にいる時間の割合（16 seed の合計）")
    spans = [(0, 10000), (10000, 25000), (25000, 50000), (50000, 100000), (100000, 150000), (150000, END)]
    print("| 世界 | " + " | ".join(f"{lo}〜{hi}" for lo, hi in spans) + " |")
    print("|---|" + "---:|" * len(spans))
    share = {}
    for name, arm, _ in ARMS:
        share[arm] = [near_share(pooled(data[arm], lo, hi)) for lo, hi in spans]
        print(f"| {name} | " + " | ".join(fmt(v, 3) for v in share[arm]) + " |")

    print("\n## 組ごと（0〜50000 Tick、16 seed の合計。1000 動物 Tick あたり）")
    print("| 世界 | 組 | 動物 Tick | 色で避けられる割合 | 殺された | 産む − 死ぬ |")
    print("|---|---|---:|---:|---:|---:|")
    early = {}
    for name, arm, _ in ARMS:
        t = pooled(data[arm], 0, 50000)
        early[arm] = {"near": group_rates(t, NEAR), "far": group_rates(t, ["far1"])}
        for label, gs in (("守られた", ["defended"]), ("無毒・近い（0.25 未満）", NEAR),
                          ("無毒・0.25〜0.5", ["far0"]), ("無毒・遠い（0.5 以上）", ["far1"])):
            r = group_rates(t, gs)
            print(f"| {name} | {label} | {int(r['ticks'])} | {fmt(r['avoid'], 3)} | {fmt(r['killed'], 3)} | "
                  f"{fmt(r['net'], 3)} |")

    print("\n## 判断の目安")
    sb, sn = summary[B], summary[BN]
    f1 = sn["trough"] >= 150
    # The plan in Issue #88 gave B as 16500 (stage 1's count); by stage 2's count used here B is
    # lower, so the stricter bar 2 x 16500 applies.
    bar = max(2 * sb["gone"], 33000)
    f2 = sn["both"] >= 4 or sn["gone"] >= bar
    print(f"- F1 落ち込みが浅くなる：最初の谷 BN {sn['trough']:.0f}（150 以上）、B {sb['trough']:.0f} → {'○' if f1 else '×'}")
    print(f"- F2 並んで暮らす：両方いた seed BN {sn['both']}（4 以上）、負けた側が消えた Tick BN {sn['gone']:.0f}"
          f"（{bar:.0f} 以上。B はこの数え方で {sb['gone']:.0f}） → {'○' if f2 else '×'}")
    seeds = sorted(data[BN])
    per = {arm: {s: (near_share(window(data[arm][s], 150000, END))
                     if both_present(window(data[arm][s], 150000, END)) else None) for s in seeds}
           for arm in (BN, BN0)}
    g = share[BN][-1] - share[BN][0] if None not in (share[BN][-1], share[BN][0]) else None
    g0 = share[BN0][-1] - share[BN0][0] if None not in (share[BN0][-1], share[BN0][0]) else None
    paired = [s for s in seeds if per[BN][s] is not None and per[BN0][s] is not None]
    wins = sum(1 for s in paired if per[BN][s] > per[BN0][s])
    e1 = g is not None and g0 is not None and g - g0 >= 0.20 and bool(paired) and wins * 3 >= 2 * len(paired)
    n, f = early[BN]["near"], early[BN]["far"]
    n0, f0 = early[BN0]["near"], early[BN0]["far"]
    r = n["killed"] / f["killed"] if n["killed"] is not None and f["killed"] else None
    r0 = n0["killed"] / f0["killed"] if n0["killed"] is not None and f0["killed"] else None
    e2 = r is not None and r0 is not None and r <= 0.8 and r0 >= 0.9
    d = n["net"] - f["net"] if None not in (n["net"], f["net"]) else None
    d0 = n0["net"] - f0["net"] if None not in (n0["net"], f0["net"]) else None
    e3 = d is not None and d0 is not None and d > 0 and d0 <= 0.5 * d
    print(f"- E1 広がり：増え方 BN {fmt(g, 3)}、BN0 {fmt(g0, 3)}（差 0.20 以上）、seed ごと {wins}/{len(paired)} → "
          f"{'○' if e1 else '×'}")
    print(f"- E2 守り：殺される割合 近い / 遠い BN {fmt(r)}（0.8 以下）、BN0 {fmt(r0)}（0.9 以上） → {'○' if e2 else '×'}")
    print(f"- E3 得（補助）：BN {fmt(d, 3)}、BN0 {fmt(d0, 3)} → {'○' if e3 else '×'}")
    verdict = ("草食の殺し合いを止めると、違う色から擬態が進化した" if f1 and f2 and e1 and e2 else
               "並んで暮らせるようになったが、色は寄らない" if f1 and f2 else
               "草食の殺し合いを止めても、片方の性質はすぐ消える" if not f2 else
               "並んで暮らせるが、落ち込みは浅くならない")
    print(f"- 読み：{verdict}")


if __name__ == "__main__":
    main()
