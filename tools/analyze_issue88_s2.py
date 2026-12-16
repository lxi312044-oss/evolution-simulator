#!/usr/bin/env python3
"""Issue #88 stage 2: why does one toxic trait vanish so soon? Reads the stage 1 runs of B
(founders red with the toxic trait, blue-green without, no trait flips) and B0 (B without prey
color learning). Readings were fixed in Issue #88 before the analysis. Observation only.

Usage: python tools/analyze_issue88_s2.py RUN_ROOT   (a/ and b/ of Issue #88 stage 1)
"""
import os
import statistics as st
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, runs  # noqa: E402

ARMS = [("B（学習あり）", "STD1203_IC_TF0"), ("B0（学習なし）", "STD1203_IC_TF0_LX")]
NT = ["near0", "near1", "far0", "far1", "none"]
TX = ["defended", "toxic_trait"]
STEP = 500


def series(rows):
    """Per row from the second: tick, animals, plants, founder lineages, mean toxic / non-toxic
    count over the last interval, and the cumulative counters needed for windows."""
    out, prev = [], None
    for r in rows:
        nt = sum(r[f"mb_{g}_ticks"] for g in NT)
        tx = sum(r[f"mb_{g}_ticks"] for g in TX)
        if prev is not None:
            out.append({"tick": r["tick"], "animals": r["herbivores"], "plants": r["plants"],
                        "lineages": r["founder_lineages"],
                        "tox": (tx - prev[0]) / STEP, "non": (nt - prev[1]) / STEP, "row": r})
        prev = (tx, nt)
    return out


def loss(s):
    """The trait that ends in the minority and the tick after which its share stays below 5%."""
    tail = s[-20:]
    loser = "non" if sum(x["tox"] for x in tail) >= sum(x["non"] for x in tail) else "tox"
    tick = s[0]["tick"]
    for x in s:
        total = x["tox"] + x["non"]
        if total > 0 and x[loser] / total >= 0.05:
            tick = x["tick"] + STEP
    return loser, tick


def window_rates(seeds, spans):
    """Per trait: deaths per 1000 animal-ticks by cause, pooled over seeds and their windows."""
    acc = {t: {"ticks": 0., "pred": 0., "age": 0., "other": 0., "born": 0.} for t in ("toxic", "nontoxic")}
    for rows, (lo, hi) in zip(seeds, spans):
        a = next(r for r in rows if r["tick"] == lo)
        b = next(r for r in rows if r["tick"] == hi)
        for t, groups in (("toxic", TX), ("nontoxic", NT)):
            acc[t]["ticks"] += sum(b[f"mb_{g}_ticks"] - a[f"mb_{g}_ticks"] for g in groups)
            acc[t]["born"] += sum(b[f"mb_{g}_born"] - a[f"mb_{g}_born"] for g in groups)
            for c, col in (("pred", "predation"), ("age", "age"), ("other", "other")):
                acc[t][c] += b[f"death_{col}_{t}"] - a[f"death_{col}_{t}"]
    out = {}
    for t, v in acc.items():
        k = 1000 / v["ticks"] if v["ticks"] else None
        out[t] = {c: (v[c] * k if k else None) for c in ("pred", "age", "other", "born")}
        out[t]["died"] = sum(out[t][c] for c in ("pred", "age", "other")) if k else None
    return out


def main():
    root = sys.argv[1]
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    verdict = {}
    for name, arm in ARMS:
        seeds = {**a[arm], **b[arm]}
        print(f"\n## {name}")
        print("| seed | 消えた側 | 消えた Tick | 前 5000 Tick の最小の数 | 最初の山（Tick・数） | 最初の谷（Tick・数） | 谷での有毒 / 無毒 | 系統 5000・10000・20000 |")
        print("|---|---|---:|---:|---|---|---|---|")
        bottle, spans, rows_list, lin = 0, [], [], {5000: [], 10000: [], 20000: []}
        loser_count = {"tox": 0, "non": 0}
        plants = {"peak": [], "trough": []}
        for seed in sorted(seeds):
            s = series(seeds[seed])
            loser, tick = loss(s)
            loser_count[loser] += 1
            before = [x["animals"] for x in s if tick - 5000 <= x["tick"] <= tick]
            low = min(before) if before else None
            if low is not None and low < 150:
                bottle += 1
            early = [x for x in s if x["tick"] <= 10000]
            peak = max(early, key=lambda x: x["animals"])
            after = [x for x in s if peak["tick"] < x["tick"] <= peak["tick"] + 10000]
            trough = min(after, key=lambda x: x["animals"])
            spans.append((peak["tick"], trough["tick"]))
            rows_list.append(seeds[seed])
            plants["peak"].append(peak["plants"])
            plants["trough"].append(trough["plants"])
            for t in lin:
                lin[t].append(next(x["lineages"] for x in s if x["tick"] == t))
            print(f"| {seed} | {'無毒' if loser == 'non' else '有毒'} | {tick:.0f} | {fmt(low, 0)} | "
                  f"{peak['tick']:.0f}・{peak['animals']:.0f} | {trough['tick']:.0f}・{trough['animals']:.0f} | "
                  f"{trough['tox']:.0f} / {trough['non']:.0f} | "
                  + "・".join(f"{lin[t][-1]:.0f}" for t in lin) + " |")
        n = len(seeds)
        print(f"- 消えた側：無毒 {loser_count['non']}、有毒 {loser_count['tox']}")
        print(f"- ボトルネック（消えた前 5000 Tick に 150 未満）：{bottle}/{n}")
        print(f"- 最初の系統の数（中央値）：" + "、".join(f"{t} Tick {st.median(v):.0f}" for t, v in lin.items()))
        print(f"- 植物の数（中央値）：最初の山 {st.median(plants['peak']):.0f}、最初の谷 {st.median(plants['trough']):.0f}")
        r = window_rates(rows_list, spans)
        print("\n最初の落ち込み（山から谷まで、16 seed の合計、1000 動物 Tick あたり）")
        print("| 性質 | 殺された | 飢えなど | 寿命 | 死ぬ（計） | 産む |")
        print("|---|---:|---:|---:|---:|---:|")
        for t, label in (("toxic", "有毒"), ("nontoxic", "無毒")):
            v = r[t]
            print(f"| {label} | {fmt(v['pred'], 3)} | {fmt(v['other'], 3)} | {fmt(v['age'], 3)} | "
                  f"{fmt(v['died'], 3)} | {fmt(v['born'], 3)} |")
        ratio = r["nontoxic"]["died"] / r["toxic"]["died"] if r["toxic"]["died"] else None
        print(f"- 無毒 / 有毒 の死ぬ割合：{fmt(ratio)}")
        verdict[arm] = (bottle * 3 >= 2 * n, ratio)
    (bb, rb), (_, r0) = verdict[ARMS[0][1]], verdict[ARMS[1][1]]
    sel = rb is not None and r0 is not None and rb >= 1.5 and 0.67 <= r0 <= 1.5
    print("\n## 判断の目安")
    print(f"- ボトルネック説（B）：{'○' if bb else '×'}")
    print(f"- 学習による選択：B {fmt(rb)}（1.5 以上）、B0 {fmt(r0)}（0.67〜1.5） → {'○' if sel else '×'}")
    print("- 読み：" + ("落ち込みのたびに、学習で無毒が多く死に、少数になった側が偶然で消える" if bb and sel else
                       "主に偶然（遺伝的浮動）で消える" if bb else
                       "学習による選択はあるが、ボトルネックでは説明できない" if sel else "別の理由を探す"))


if __name__ == "__main__":
    main()
