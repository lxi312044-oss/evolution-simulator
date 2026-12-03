#!/usr/bin/env python3
"""Issue #88 stage 1: from different colors, do non-toxic animals move toward the toxic colors
only where hunters learn colors? Founders are red with the toxic trait and blue-green without
it (`IC`). Readings E1-E3 were fixed in Issue #88 before the runs.

Usage: python tools/analyze_issue88_s1.py RUN_ROOT STAGE0_ROOT

RUN_ROOT holds a/ (seeds 90001-90008) and b/ (90009-90016) with the four arms, and a/ also the
30000-Tick check of the standard (STD1203). STAGE0_ROOT holds Issue #88 stage 0 (a/ STD1203):
every row of the check must equal the first rows of the stage 0 standard.

Groups (stage 0 counters `mb_*`): defended (toxin stock 0.5 or more), toxic trait but not
defended, and animals without the toxic trait by the color distance to the nearest defended
animal: near0 (< 0.1), near1 (0.1-0.25), far0 (0.25-0.5), far1 (>= 0.5), none (no defended).
"Near" is near0 + near1, "far" is far1.
"""
import csv
import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, runs  # noqa: E402
from analyze_issue88_s0 import GROUPS, group_rates  # noqa: E402

B, B0, A, A0 = "STD1203_IC_TF0", "STD1203_IC_TF0_LX", "STD1203_IC", "STD1203_IC_LX"
ARMS = [("B（入れ替わりなし）", B), ("B0（B・学習なし）", B0),
        ("A（入れ替わり 0.02）", A), ("A0（A・学習なし）", A0)]
NONTOXIC = ["near0", "near1", "far0", "far1", "none"]
NEAR = ["near0", "near1"]
END = 200000


def window(rows, lo, hi):
    """Interval totals of the mb_ counters for one seed (None if the run did not reach hi)."""
    a = next((r for r in rows if r["tick"] == lo), None)
    b = next((r for r in rows if r["tick"] == hi), None)
    if b is None:
        return None
    t = {}
    for g in GROUPS:
        for f in ("ticks", "hunted_ticks", "avoid", "chased", "killed", "born", "died"):
            k = f"mb_{g}_{f}"
            t[k] = (b.get(k) or 0) - ((a.get(k) or 0) if a and lo > 0 else 0)
    return t


def pooled(by_seed, lo, hi):
    t = {f"mb_{g}_{f}": 0 for g in GROUPS
         for f in ("ticks", "hunted_ticks", "avoid", "chased", "killed", "born", "died")}
    for rows in by_seed.values():
        w = window(rows, lo, hi)
        for k, v in (w or {}).items():
            t[k] = t.get(k, 0) + v
    return t


def near_share(t):
    nt = sum(t.get(f"mb_{g}_ticks", 0) for g in NONTOXIC)
    return sum(t.get(f"mb_{g}_ticks", 0) for g in NEAR) / nt if nt else None


def both_present(t):
    """Both traits present in the window: non-toxic animal-ticks with a defended animal around,
    and toxic-trait animal-ticks."""
    if t is None:
        return False
    nontoxic_with_defended = sum(t[f"mb_{g}_ticks"] for g in NONTOXIC if g != "none")
    toxic = t["mb_defended_ticks"] + t["mb_toxic_trait_ticks"]
    return nontoxic_with_defended > 0 and toxic > 0


def same_prefix(new_path, old_path):
    with open(new_path, newline="") as fa, open(old_path, newline="") as fb:
        ra, rb = list(csv.reader(fa)), list(csv.reader(fb))
    return len(ra) > 1 and ra == rb[:len(ra)], len(ra) - 1, len(ra[0])


def main():
    root, stage0 = sys.argv[1:3]
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    all16 = {arm: {**a.get(arm, {}), **b.get(arm, {})} for _, arm in ARMS}

    print("## 今の標準が段階 0 と一致するか（設定を指定しない STD1203）")
    res = []
    for path in sorted(glob.glob(os.path.join(root, "a", "STD1203_9*.csv"))):
        ok, n, k = same_prefix(path, os.path.join(stage0, "a", os.path.basename(path)))
        res.append(ok)
    print(f"- {sum(res)}/{len(res)} seed が段階 0 の最初の行と全行一致（各 {n} 行、{k} 列）" if res
          else "- 確認の実行がない")
    for name, arm in ARMS:
        seeds = all16[arm]
        done = sum(1 for r in seeds.values() if r[-1]["tick"] >= END)
        alive = sum(1 for r in seeds.values() if r[-1]["herbivores"] > 0)
        both = sum(1 for r in seeds.values() if both_present(window(r, 150000, END)))
        print(f"- {name}：{done}/{len(seeds)} seed が {END} Tick まで、最後に動物がいた {alive}、"
              f"150000〜200000 Tick に両方の性質がいた {both}")

    print("\n## 無毒のうち、守られた動物の色から 0.25 未満にいる時間の割合（16 seed の合計）")
    spans = [(0, 10000), (10000, 25000), (25000, 50000), (50000, 100000), (100000, 150000), (150000, END)]
    print("| 世界 | " + " | ".join(f"{lo}〜{hi}" for lo, hi in spans) + " |")
    print("|---|" + "---:|" * len(spans))
    share = {}
    for name, arm in ARMS:
        vals = [near_share(pooled(all16[arm], lo, hi)) for lo, hi in spans]
        share[arm] = vals
        print(f"| {name} | " + " | ".join(fmt(v, 3) for v in vals) + " |")

    print("\n## 無毒の色の距離ごとの時間の割合（150000〜200000 Tick、16 seed の合計）")
    print("| 世界 | 0.1 未満 | 0.1〜0.25 | 0.25〜0.5 | 0.5 以上 | 守られた動物なし | 無毒の動物 Tick | 毒の性質あり（守られた＋その他）の動物 Tick |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    for name, arm in ARMS:
        t = pooled(all16[arm], 150000, END)
        nt = sum(t[f"mb_{g}_ticks"] for g in NONTOXIC)
        cells = [fmt(t[f"mb_{g}_ticks"] / nt, 3) if nt else "—" for g in NONTOXIC]
        tox = t["mb_defended_ticks"] + t["mb_toxic_trait_ticks"]
        print(f"| {name} | " + " | ".join(cells) + f" | {int(nt)} | {int(tox)} |")

    print("\n## 組ごと（0〜50000 Tick、16 seed の合計。1000 動物 Tick あたり）")
    print("| 世界 | 組 | 動物 Tick | 色で避けられる割合 | 追跡を向けられた | 殺された | 産む − 死ぬ |")
    print("|---|---|---:|---:|---:|---:|---:|")
    early = {}
    for name, arm in ARMS:
        t = pooled(all16[arm], 0, 50000)
        early[arm] = {"near": group_rates(t, NEAR), "far": group_rates(t, ["far1"])}
        for label, gs in (("守られた", ["defended"]), ("無毒・近い（0.25 未満）", NEAR),
                          ("無毒・0.25〜0.5", ["far0"]), ("無毒・遠い（0.5 以上）", ["far1"])):
            r = group_rates(t, gs)
            print(f"| {name} | {label} | {int(r['ticks'])} | {fmt(r['avoid'], 3)} | {fmt(r['chased'], 3)} | "
                  f"{fmt(r['killed'], 3)} | {fmt(r['net'], 3)} |")

    print("\n## seed ごと：150000〜200000 Tick の無毒のうち近い割合")
    print("| seed | B | B0 | A | A0 |")
    print("|---|---:|---:|---:|---:|")
    seeds = sorted(set().union(*(all16[arm].keys() for _, arm in ARMS)))
    per = {arm: {} for _, arm in ARMS}
    for s in seeds:
        cells = []
        for _, arm in ARMS:
            w = window(all16[arm][s], 150000, END) if s in all16[arm] else None
            v = near_share(w) if both_present(w) else None
            per[arm][s] = v
            cells.append(fmt(v, 3) if v is not None else "—")
        print(f"| {s} | " + " | ".join(cells) + " |")

    def judge(x, x0, label):
        grow = share[x][-1] - share[x][0] if None not in (share[x][-1], share[x][0]) else None
        grow0 = share[x0][-1] - share[x0][0] if None not in (share[x0][-1], share[x0][0]) else None
        paired = [s for s in seeds if per[x][s] is not None and per[x0][s] is not None]
        wins = sum(1 for s in paired if per[x][s] > per[x0][s])
        e1 = (grow is not None and grow0 is not None and grow - grow0 >= 0.20
              and paired and wins * 3 >= 2 * len(paired))
        n, f = early[x]["near"], early[x]["far"]
        n0, f0 = early[x0]["near"], early[x0]["far"]
        r = n["killed"] / f["killed"] if n["killed"] is not None and f["killed"] else None
        r0 = n0["killed"] / f0["killed"] if n0["killed"] is not None and f0["killed"] else None
        e2 = r is not None and r0 is not None and r <= 0.8 and r0 >= 0.9
        d = n["net"] - f["net"] if None not in (n["net"], f["net"]) else None
        d0 = n0["net"] - f0["net"] if None not in (n0["net"], f0["net"]) else None
        e3 = d is not None and d0 is not None and d > 0 and d0 <= 0.5 * d
        print(f"\n## 判断の目安：{label}")
        print(f"- E1 広がり：増え方 {fmt(grow, 3)}、対照 {fmt(grow0, 3)}、差 "
              f"{fmt(grow - grow0 if None not in (grow, grow0) else None, 3)}（0.20 以上）；"
              f"seed ごと {wins}/{len(paired)} で上（3 分の 2 以上） → {'○' if e1 else '×'}")
        print(f"- E2 守り：殺される割合 近い / 遠い {fmt(r)}（0.8 以下）、対照 {fmt(r0)}（0.9 以上） → "
              f"{'○' if e2 else '×'}")
        print(f"- E3 得（補助）：（産む − 死ぬ）近い − 遠い {fmt(d, 3)}、対照 {fmt(d0, 3)} → {'○' if e3 else '×'}")
        verdict = ("違う色から、学習による選択で擬態が進化した" if e1 and e2 else
                   "守りはあるが、色は寄っていかない" if e2 else
                   "色は寄るが、守りの仕組みは確かめられない" if e1 else
                   "この条件では擬態は進化しない")
        print(f"- 読み：{verdict}")

    judge(B, B0, "B と B0（主）")
    judge(A, A0, "A と A0（補助、毒をやめる道を含む）")


if __name__ == "__main__":
    main()
