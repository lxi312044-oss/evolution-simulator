"""Issue #85 stage 2, A (color overlap and toxin sources) and B (separate prey memory).
Readings fixed in Issue #85 on 2026-12-01 before the run. Usage:
python tools/analyze_issue85_s2ab.py DIR NAME=ARM[:COMPARE_ARM] ...
COMPARE_ARM is the no-learning arm for the toxic share of bites (item 6, second half).
Window 50000..100000; cumulative counters as differences.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

W0, W1 = 50000, 100000
CLASSES = ["toxic", "nontoxic"]


def diff(rows, key):
    a = next((r for r in rows if r["tick"] == W0), None)
    b = next((r for r in rows if r["tick"] == W1), None)
    if a is None or b is None or key not in a or a[key] is None or b[key] is None:
        return None
    return b[key] - a[key]


def ratio(a, b):
    return a / b if a is not None and b else None


def seed_summary(rows):
    w = [r for r in rows if W0 <= r["tick"] <= W1]
    s = {}
    s["near"] = mean([r.get("nontoxic_near_toxic_color") for r in w])
    s["dist"] = mean([r.get("nontoxic_toxic_color_distance") for r in w])
    s["near_rev"] = mean([r.get("toxic_near_nontoxic_color") for r in w])
    dose = {(c, src): diff(rows, f"uni_dose_{c}_{src}") for c in CLASSES for src in ["made", "plant"]}
    bites = {c: diff(rows, f"uni_bites_{c}") for c in CLASSES}
    s["dose_per_bite"] = {
        c: ratio((dose[(c, "made")] or 0) + (dose[(c, "plant")] or 0), bites[c]) for c in CLASSES
    }
    total = sum(v or 0 for v in dose.values())
    s["plant_share"] = ratio(sum(dose[(c, "plant")] or 0 for c in CLASSES), total)
    s["bite_toxic"] = ratio(bites["toxic"], (bites["toxic"] or 0) + (bites["nontoxic"] or 0))
    # Item 6, hunters only (value >= 0.3) and all animals (stage 2 reading).
    s["hunter"] = {}
    s["all"] = {}
    for c in CLASSES:
        seen = [diff(rows, f"uni_seen_l{k}_{c}") for k in range(3)]
        ref = [diff(rows, f"uni_refused_l{k}_{c}") for k in range(3)]
        s["hunter"][c] = ratio((ref[1] or 0) + (ref[2] or 0), (seen[1] or 0) + (seen[2] or 0))
        s["all"][c] = ratio(diff(rows, f"uni_refused_{c}"), diff(rows, f"uni_seen_{c}"))
    for k in ("hunter", "all"):
        t, o = s[k]["toxic"], s[k]["nontoxic"]
        s[f"p2_{k}"] = t is not None and o is not None and t >= 0.2 and t >= 2 * o
    s["strong"] = ratio(diff(rows, "uni_refused_strong"), diff(rows, "uni_seen_strong"))
    s["weak"] = ratio(diff(rows, "uni_refused_weak"), diff(rows, "uni_seen_weak"))
    s["strong2x"] = s["strong"] is not None and s["weak"] is not None and s["strong"] > 0 and (
        s["strong"] >= 2 * s["weak"]
    )
    s["counter"] = diff(rows, "uni_counterattacks")
    return s


def main():
    directory = sys.argv[1]
    found = runs(directory)
    specs = []
    for a in sys.argv[2:]:
        name, rest = a.split("=", 1)
        arm, _, compare = rest.partition(":")
        specs.append((name, arm, compare or None))
    summ = {}
    for _, arm, compare in specs:
        for x in filter(None, [arm, compare]):
            if x not in summ:
                summ[x] = {sd: seed_summary(r) for sd, r in found[x].items()}

    print("### A：有毒と無毒の色の離れ方・毒の出どころ（50000〜100000 Tick、8 seed の平均）")
    print("| 条件 | 無毒が有毒の色の近く（0.25 未満）にいる割合 | 無毒から一番近い有毒の色までの距離 | 有毒が無毒の色の近くにいる割合 | かみつき 1 回あたりの毒 有毒／無毒 | 移った毒のうち植物から来た割合 |")
    print("|---|---|---|---|---|---|")
    for name, arm, _ in specs:
        ss = list(summ[arm].values())
        dpb = " / ".join(fmt(mean([s["dose_per_bite"][c] for s in ss]), 3) for c in CLASSES)
        print(
            f"| {name} | {fmt(mean([s['near'] for s in ss]), 3)} | {fmt(mean([s['dist'] for s in ss]), 3)} | "
            f"{fmt(mean([s['near_rev'] for s in ss]), 3)} | {dpb} | {fmt(mean([s['plant_share'] for s in ss]), 3)} |"
        )

    print()
    print("### 項目 6（狩る側だけ、値 0.3 以上）と、段階 2 の読み方（すべての動物）")
    print("| 条件 | 狩る側 避けた割合 有毒／無毒 | 狩る側で条件を満たした seed | すべての動物 避けた割合 有毒／無毒 | すべての動物で満たした seed | かみついた相手のうち有毒（比較相手 → この条件） | 比較相手より低い seed | 項目 6 |")
    print("|---|---|---|---|---|---|---|---|")
    for name, arm, compare in specs:
        ss = summ[arm]
        vals = list(ss.values())
        n = len(vals)
        need = math.ceil(n * 3 / 4)
        h = " / ".join(fmt(mean([s["hunter"][c] for s in vals]), 3) for c in CLASSES)
        al = " / ".join(fmt(mean([s["all"][c] for s in vals]), 3) for c in CLASSES)
        ph = sum(s["p2_hunter"] for s in vals)
        pa = sum(s["p2_all"] for s in vals)
        if compare:
            cs = summ[compare]
            lower = sum(
                1
                for sd, s in ss.items()
                if sd in cs and s["bite_toxic"] is not None and cs[sd]["bite_toxic"] is not None
                and s["bite_toxic"] < cs[sd]["bite_toxic"]
            )
            bt = f"{fmt(mean([s['bite_toxic'] for s in cs.values()]), 3)} → {fmt(mean([s['bite_toxic'] for s in vals]), 3)}"
            verdict = "○" if ph >= need and lower >= need else "×"
            lower_txt = f"{lower}/{n}"
        else:
            bt, lower_txt, verdict = fmt(mean([s["bite_toxic"] for s in vals]), 3), "—", "—"
        print(f"| {name} | {h} | {ph}/{n} | {al} | {pa}/{n} | {bt} | {lower_txt} | {verdict} |")

    print()
    print("### 強さ（狩る側が色で避けた割合 強い／弱い）と反撃")
    print("| 条件 | 強い／弱い | 強いが弱いの 2 倍以上の seed | 反撃（8 seed の合計） |")
    print("|---|---|---|---|")
    for name, arm, _ in specs:
        vals = list(summ[arm].values())
        print(
            f"| {name} | {fmt(mean([s['strong'] for s in vals]), 3)} / {fmt(mean([s['weak'] for s in vals]), 3)} | "
            f"{sum(s['strong2x'] for s in vals)}/{len(vals)} | {sum(s['counter'] or 0 for s in vals):.0f} |"
        )

    print()
    print("### seed ごと")
    print("| 条件 | seed | 無毒が有毒の色の近く | 毒/かみつき 有毒／無毒 | 狩る側 避けた割合 有毒／無毒 | かみついた相手のうち有毒 |")
    print("|---|---|---|---|---|---|")
    for name, arm, _ in specs:
        for sd, s in sorted(summ[arm].items()):
            print(
                f"| {name} | {sd} | {fmt(s['near'], 3)} | {fmt(s['dose_per_bite']['toxic'], 3)} / {fmt(s['dose_per_bite']['nontoxic'], 3)} | "
                f"{fmt(s['hunter']['toxic'], 3)} / {fmt(s['hunter']['nontoxic'], 3)} | {fmt(s['bite_toxic'], 3)} |"
            )


if __name__ == "__main__":
    main()
