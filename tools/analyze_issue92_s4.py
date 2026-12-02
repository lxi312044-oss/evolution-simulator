"""Issue #92 stage 4: stronger toxic food bonus (P100, P50R60, A100) against the standard and P50
from stage 3, 16 seeds x 200000 Ticks (readings fixed in Issue #92 before the runs).

Usage: python tools/analyze_issue92_s4.py STAGE4_ROOT STAGE3_ROOT CONTROL_DIR

Both roots hold a/ (seeds 90001-90008) and b/ (seeds 90009-90016). S and P50 come from stage 3
(same sim-core sources and seeds); the new arms from stage 4. CONTROL_DIR holds
DE_H20_M15_K50_RK (base of the Issue #83 criteria).
- Criterion 1: the mean resistance (all animals, types 0 and 1) over 150000-200000 Ticks, over
  the 16 seeds, at least 0.05 above the standard's.
- Criterion 2: in each seed group (a and b), the stage 2 ruler on rows up to 100000 Ticks: at
  least as many Issue #83 criteria, the avoidance of defended prey at least 0.8 times early and
  late, Issue #83 criterion 5 met, hunters present at least 0.8 times as long late.
- Among recommended arms: the larger sum of Issue #83 criteria over both groups, then the higher
  mean resistance over 150000-200000 Ticks.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue89_s2 as a89  # noqa: E402
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402
from analyze_issue92_s3 import LONG, long_window, mean_resistance  # noqa: E402

OLD = [("S（今の標準）", "STD1202"), ("P50（強さ 0.5・始まり 0.5）", "STD1202_TP50_TR50")]
NEW = [
    ("P100（強さ 1.0・始まり 0.5）", "STD1202_TP100_TR50"),
    ("P50R60（強さ 0.5・始まり 0.6）", "STD1202_TP50_TR60"),
    ("A100（植物と獲物・強さ 1.0）", "STD1202_TP100_TM100_TR50"),
]
ARMS = OLD + NEW
S = "STD1202"
CONTROL = "DE_H20_M15_K50_RK"


def load(root):
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    return {arm: {"a": a[arm], "b": b[arm]} for arm in a}


def main():
    root4, root3, control_dir = sys.argv[1:4]
    data = {**{k: v for k, v in load(root3).items() if k in dict((a, a) for _, a in OLD)}, **load(root4)}
    all16 = {arm: {**data[arm]["a"], **data[arm]["b"]} for _, arm in ARMS}
    done = {arm: sum(1 for r in all16[arm].values() if r[-1]["tick"] >= 200000) for _, arm in ARMS}

    print("## 平均耐性（全動物、種類 0 と 1、16 seed の合計）")
    step = 25000
    spans = [(i * step, (i + 1) * step) for i in range(8)]
    print("| 腕 | 200000 Tick まで | " + " | ".join(f"{lo // 1000}〜{hi // 1000}k" for lo, hi in spans) + " | 150〜200k | S より高い seed |")
    print("|---|---|" + "---:|" * (len(spans) + 2))
    res_long = {}
    for name, arm in ARMS:
        cells = [fmt(mean_resistance(all16[arm], lo, hi), 3) for lo, hi in spans]
        res_long[arm] = mean_resistance(all16[arm], *LONG)
        higher = sum(
            1 for sd in all16[arm]
            if mean_resistance({sd: all16[arm][sd]}, *LONG) > mean_resistance({sd: all16[S][sd]}, *LONG)
        ) if arm != S else None
        print(f"| {name} | {done[arm]}/{len(all16[arm])} | " + " | ".join(cells)
              + f" | {fmt(res_long[arm], 3)} | {'—' if higher is None else f'{higher}/16'} |")

    control = runs(control_dir)[CONTROL]
    cv = {sd: seed_values(r, True) for sd, r in control.items()}
    c_herb = mean([v["herbivores"] for v in cv.values()])
    c_pred = mean([v["predators"] for v in cv.values()])
    ck = counts(cv, c_herb)
    need = math.ceil(len(cv) * 5 / 8)

    def conditions(k):
        c = [
            k["survived"] >= need,
            k["old"] >= need,
            k["ext"] < ck["ext"],
            k["pred"] >= c_pred,
            k["herb_ext"] == 0 and k["herb"] >= 0.7 * c_herb and k["floor"] > ck["floor"] - 2,
            all(k[p] > ck[p] - 2 for p in ("P1", "P2", "M1new")),
        ]
        return c, sum(c)

    ruler = {}
    for group in ("a", "b"):
        for _, arm in ARMS:
            cut = {sd: [r for r in rows if r["tick"] <= 100000] for sd, rows in data[arm][group].items()}
            vals = {sd: seed_values(r, False) for sd, r in cut.items()}
            ext = [a89.extra(r) for r in cut.values()]
            k = counts(vals, c_herb)
            c, tot = conditions(k)
            ruler[(group, arm)] = {
                "c": c, "tot": tot, "k": k,
                "avoid": [mean([x["avoid_early"] for x in ext]), mean([x["avoid_late"] for x in ext])],
            }

    for group, title in (("a", "Seed 90001〜90008"), ("b", "Seed 90009〜90016")):
        print()
        print(f"## {title}：0〜100000 Tick、段階 2 と同じ物差し")
        print("| 腕 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 避ける割合 前半 / 後半 | P2 前半 / 後半 | 狩る側がいた時間（後半） | 0 になった回数 |")
        print("|---|---|---|---|---|---|---|")
        for name, arm in ARMS:
            x = ruler[(group, arm)]
            print(f"| {name} | {x['tot']}/6 | {' / '.join('○' if y else '×' for y in x['c'])} | "
                  f"{fmt(x['avoid'][0], 3)} / {fmt(x['avoid'][1], 3)} | {x['k']['P2']} / {x['k']['P2_late']} | "
                  f"{fmt(x['k']['present_late'])} | {x['k']['ext']} |")

    print()
    print("## 150000〜200000 Tick（16 seed の平均）")
    print("| 腕 | 避ける割合（守られた / その他の無毒） | P2 | 狩る側がいた時間 | 狩る側の数 | 動物 / 植物 | 200000 Tick で動物が残った seed | 植物から食べた N のうち毒あり（0.3 未満） | 上乗せ E / 得た E |")
    print("|---|---|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        ws = [long_window(rows) for rows in all16[arm].values()]
        m = lambda k: mean([w[k] for w in ws])  # noqa: E731
        print(f"| {name} | {fmt(m('avoid'), 3)} / {fmt(m('avoid_other'), 3)} | {sum(1 for w in ws if w['p2'])}/{len(ws)} | "
              f"{fmt(m('present'))} | {fmt(m('hunters'), 1)} | {fmt(m('animals'), 0)} / {fmt(m('plants'), 0)} | "
              f"{sum(1 for w in ws if w['alive'])}/{len(ws)} | {fmt(m('plant_toxic'), 3)} | {fmt(m('bonus_e'), 3)} |")

    print()
    print("## 判断の目安（Issue #92 段階 4 で前もって決めたもの、S と比べる）")
    picks = []
    for name, arm in [x for x in ARMS if x[1] != S]:
        tag = "" if arm in dict((a, a) for _, a in NEW) else "（参考）"
        c1 = res_long[arm] - res_long[S] >= 0.05
        c2 = []
        for group in ("a", "b"):
            sx, px = ruler[(group, S)], ruler[(group, arm)]
            ratio = [p / s if p is not None and s else None for p, s in zip(px["avoid"], sx["avoid"])]
            present = px["k"]["present_late"] / sx["k"]["present_late"] if sx["k"]["present_late"] else None
            ok = [px["tot"] >= sx["tot"], all(q is not None and q >= 0.8 for q in ratio), px["c"][4],
                  present is not None and present >= 0.8]
            c2.append((group, ok, px["tot"], sx["tot"], ratio, present))
        all_ok = c1 and all(all(x[1]) for x in c2)
        parts = "／".join(
            f"組 {g}：#83 {s_}→{p_} {'○' if ok[0] else '×'}・避ける {fmt(r[0])}・{fmt(r[1])} {'○' if ok[1] else '×'}"
            f"・草食 {'○' if ok[2] else '×'}・狩る側 {fmt(pr)} {'○' if ok[3] else '×'}"
            for g, ok, p_, s_, r, pr in c2
        )
        print(f"- {name}{tag}：1. 耐性 {fmt(res_long[S], 3)}→{fmt(res_long[arm], 3)}（差 {fmt(res_long[arm] - res_long[S], 3)}）"
              f" {'○' if c1 else '×'}／2. {parts} → 推す {'はい' if all_ok else 'いいえ'}")
        if all_ok and not tag:
            picks.append((sum(x[2] for x in c2), res_long[arm], name))
    if picks:
        print(f"- 推せる腕のうち選ぶもの：{max(picks)[2]}")


if __name__ == "__main__":
    main()
