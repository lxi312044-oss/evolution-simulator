#!/usr/bin/env python3
"""Issue #88 stage 0: is Batesian mimicry happening in the standard (STD1203)? The standard
against its control without prey color learning (STD1203_LX), 16 seeds x 200000 Ticks
(readings fixed in Issue #88 before the runs).

Usage: python tools/analyze_issue88_s0.py RUN_ROOT STAGE1_ROOT

RUN_ROOT holds a/ (seeds 90001-90008) and b/ (90009-90016) with both arms. STAGE1_ROOT holds
Issue #93 stage 1 (a/ and b/, STD1203): every column it has must match the standard arm row for
row.

Groups (by the last mimicry census): defended (toxin stock 0.5 or more), toxic trait but not
defended, and animals without the toxic trait by the color distance to the nearest defended
animal: near0 (< 0.1), near1 (0.1-0.25), far0 (0.25-0.5), far1 (>= 0.5), none (no defended).
"Near" is near0 + near1, "far" is far1.
"""
import csv
import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue85_s3 as s85  # noqa: E402
from analyze_issue78 import fmt, mean, runs  # noqa: E402

S, L = "STD1203", "STD1203_LX"
ARMS = [("S（今の標準）", S), ("L0（色の学習なし）", L)]
GROUPS = ["defended", "toxic_trait", "near0", "near1", "far0", "far1", "none"]
NAMES = {
    "defended": "守られた（毒 0.5 以上）",
    "toxic_trait": "毒の性質あり・守られていない",
    "near0": "無毒・0.1 未満",
    "near1": "無毒・0.1〜0.25",
    "far0": "無毒・0.25〜0.5",
    "far1": "無毒・0.5 以上",
    "none": "無毒・守られた動物なし",
}
FIELDS = ["ticks", "hunted_ticks", "avoid", "chased", "killed", "born", "died"]
END = 200000


def same_rows(new_path, old_path):
    """Every column of the old file matches the new file, row for row."""
    with open(new_path, newline="") as fa, open(old_path, newline="") as fb:
        ra, rb = list(csv.reader(fa)), list(csv.reader(fb))
    k = len(rb[0])
    if ra[0][:k] != rb[0] or len(ra) != len(rb):
        return False, len(rb) - 1, k
    return all(x[:k] == y for x, y in zip(ra[1:], rb[1:])), len(rb) - 1, k


def totals(by_seed, lo, hi):
    t = {}
    for rows in by_seed.values():
        a = next((r for r in rows if r["tick"] == lo), None)
        b = next((r for r in rows if r["tick"] == hi), None)
        if b is None:
            continue
        for g in GROUPS:
            for f in FIELDS:
                k = f"mb_{g}_{f}"
                t[k] = t.get(k, 0.) + (b.get(k) or 0) - ((a.get(k) or 0) if a else 0)
    return t


def group_rates(t, groups):
    ticks = sum(t[f"mb_{g}_ticks"] for g in groups)
    hunted = sum(t[f"mb_{g}_hunted_ticks"] for g in groups)
    k = 1000 / ticks if ticks else None
    out = {"ticks": ticks}
    out["avoid"] = sum(t[f"mb_{g}_avoid"] for g in groups) / hunted if hunted else None
    for f in ("chased", "killed", "born", "died"):
        out[f] = k * sum(t[f"mb_{g}_{f}"] for g in groups) if k else None
    out["net"] = out["born"] - out["died"] if k else None
    return out


def spread(by_seed, lo, hi):
    """Mean of `nontoxic_near_toxic_color` over the rows in [lo, hi], per seed, then over seeds."""
    per = []
    for rows in by_seed.values():
        per.append(mean([r.get("nontoxic_near_toxic_color") for r in rows if lo <= r["tick"] <= hi]))
    return mean(per)


def main():
    root, stage1 = sys.argv[1:3]
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    all16 = {arm: {**a[arm], **b[arm]} for _, arm in ARMS}

    print("## 今の標準が #93 段階 1 と一致するか")
    res = []
    for path in sorted(glob.glob(os.path.join(stage1, "*", f"{S}_9*.csv"))):
        sub = os.path.basename(os.path.dirname(path))
        ok, n, k = same_rows(os.path.join(root, sub, os.path.basename(path)), path)
        res.append(ok)
    print(f"- {sum(res)}/{len(res)} seed が全行一致（各 {n} 行、{k} 列）")
    for name, arm in ARMS:
        done = sum(1 for r in all16[arm].values() if r[-1]["tick"] >= END)
        alive = sum(1 for r in all16[arm].values() if r[-1]["herbivores"] > 0)
        print(f"- {name}：{done}/{len(all16[arm])} seed が {END} Tick まで、最後に動物がいた seed {alive}")

    rates = {}
    for span in ((0, END), (0, 100000), (100000, END)):
        print(f"\n## 組ごと（{span[0]}〜{span[1]} Tick、16 seed の合計。1000 動物 Tick あたり）")
        print("| 世界 | 組 | 時間の割合 | 色で避けられる割合 | 追跡を向けられた | 殺された | 産んだ | 死んだ | 産む − 死ぬ |")
        print("|---|---|---:|---:|---:|---:|---:|---:|---:|")
        for name, arm in ARMS:
            t = totals(all16[arm], *span)
            total = sum(t[f"mb_{g}_ticks"] for g in GROUPS)
            rows = [(NAMES[g], [g]) for g in GROUPS] + [("無毒・近い（0.25 未満）", ["near0", "near1"])]
            for label, gs in rows:
                r = group_rates(t, gs)
                share = r["ticks"] / total if total else None
                print(f"| {name} | {label} | {fmt(share, 3)} | {fmt(r['avoid'], 3)} | {fmt(r['chased'], 3)} | "
                      f"{fmt(r['killed'], 3)} | {fmt(r['born'], 3)} | {fmt(r['died'], 3)} | {fmt(r['net'], 3)} |")
            rates[(arm, span)] = {
                "near": group_rates(t, ["near0", "near1"]),
                "far": group_rates(t, ["far1"]),
                "defended": group_rates(t, ["defended"]),
                "toxic_share": (t["mb_toxic_trait_ticks"]
                                / sum(t[f"mb_{g}_ticks"] for g in GROUPS if g != "defended")),
            }

    print("\n## 広がり：無毒のうち、毒の性質を持つ動物の色から 0.25 未満の割合（`nontoxic_near_toxic_color`）")
    print("| 世界 | 0〜50000 | 50000〜100000 | 100000〜150000 | 150000〜200000 | 増え方（最後 − 最初） |")
    print("|---|---:|---:|---:|---:|---:|")
    grow = {}
    for name, arm in ARMS:
        vals = [spread(all16[arm], lo, lo + 50000) for lo in (0, 50000, 100000, 150000)]
        grow[arm] = vals[-1] - vals[0] if None not in (vals[0], vals[-1]) else None
        print(f"| {name} | " + " | ".join(fmt(v, 3) for v in vals) + f" | {fmt(grow[arm], 3)} |")

    print("\n## P2 と、守られていない動物のうち毒の性質を持つものの割合（参考）")
    for name, arm in ARMS:
        p2 = sum(1 for rows in all16[arm].values()
                 if s85.a76.judge(s85.e1.summary(rows, 150000, END), None)["P2"])
        share = rates[(arm, (0, END))]["toxic_share"]
        print(f"- {name}：P2（150000〜200000）{p2}/16、守られていない動物 Tick のうち毒の性質あり {fmt(share, 3)}")

    print("\n## 判断の目安（Issue #88 段階 0 で前もって決めたもの、0〜200000 Tick）")
    sn, sf = rates[(S, (0, END))]["near"], rates[(S, (0, END))]["far"]
    ln, lf = rates[(L, (0, END))]["near"], rates[(L, (0, END))]["far"]
    ratio_s = sn["killed"] / sf["killed"] if sf["killed"] else None
    ratio_l = ln["killed"] / lf["killed"] if lf["killed"] else None
    c1 = ratio_s is not None and ratio_l is not None and ratio_s <= 0.8 and ratio_l >= 0.9
    diff_s = sn["net"] - sf["net"]
    diff_l = ln["net"] - lf["net"]
    c2 = diff_s > 0 and diff_l <= 0.5 * diff_s
    c3 = grow[S] is not None and grow[L] is not None and grow[S] - grow[L] >= 0.05
    print(f"- C1 守り：殺される割合 近い / 遠い：S {fmt(ratio_s)}、L0 {fmt(ratio_l)} → {'○' if c1 else '×'}")
    print(f"- C2 得：（産む − 死ぬ）近い − 遠い：S {fmt(diff_s, 3)}、L0 {fmt(diff_l, 3)} → {'○' if c2 else '×'}")
    print(f"- C3 広がり：増え方 S {fmt(grow[S], 3)}、L0 {fmt(grow[L], 3)}、差 "
          f"{fmt(grow[S] - grow[L] if None not in (grow[S], grow[L]) else None, 3)} → {'○' if c3 else '×'}")
    verdict = ("擬態が起きている" if c1 and c3 else
               "守りはあるが、擬態は広がっていない" if c1 else
               "今の標準では擬態の証拠はない")
    print(f"- 読み：{verdict}")


if __name__ == "__main__":
    main()
