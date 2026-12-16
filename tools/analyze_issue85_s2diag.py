"""Issue #85 stage 2 diagnosis (readings fixed in Issue #85, 2026-12-01). Usage:
python tools/analyze_issue85_s2diag.py DIR TL_ARM TC_ARM TLC_ARM
Window 50000..100000 (cumulative counters as differences).
(a) refusal by the chooser's diet level, hunters = levels 1 and 2 (value >= 0.3);
(b) for hunters, the share of nearest eligible prey whose color has harm in memory;
(c) counterattacks per bite, TLC lower than TC in >= 6/8 seeds.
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
    return None if a is None or b is None else b[key] - a[key]


def ratio(a, b):
    return a / b if a is not None and b else None


def seed_summary(rows):
    s = {}
    for c in CLASSES:
        seen = [diff(rows, f"uni_seen_l{k}_{c}") for k in range(3)]
        ref = [diff(rows, f"uni_refused_l{k}_{c}") for k in range(3)]
        s[f"seen_{c}"] = seen
        s[f"ref_level_{c}"] = [ratio(r, n) for r, n in zip(ref, seen)]
        s[f"ref_hunter_{c}"] = ratio(ref[1] + ref[2], seen[1] + seen[2])
        s[f"harm_{c}"] = ratio(diff(rows, f"uni_harm_known_{c}"), seen[1] + seen[2])
        s[f"hunts_{c}"] = diff(rows, f"uni_hunts_started_{c}")
    t, o = s["ref_hunter_toxic"], s["ref_hunter_nontoxic"]
    s["p2"] = t is not None and o is not None and t >= 0.2 and t >= 2 * o
    s["counter_per_bite"] = ratio(diff(rows, "uni_counterattacks"), diff(rows, "uni_bites"))
    s["counter"] = diff(rows, "uni_counterattacks")
    s["bite_toxic"] = ratio(
        diff(rows, "uni_bites_toxic"), diff(rows, "uni_bites_toxic") + diff(rows, "uni_bites_nontoxic")
    )
    s["hunt_toxic"] = ratio(s["hunts_toxic"], (s["hunts_toxic"] or 0) + (s["hunts_nontoxic"] or 0))
    return s


def main():
    directory, tl, tc, tlc = sys.argv[1:5]
    found = runs(directory)
    arms = [("TL", tl), ("TC", tc), ("TLC", tlc)]
    summ = {a: {sd: seed_summary(r) for sd, r in found[a].items()} for _, a in arms}

    print("### 診断 (a)(b)：選ぶ側の段ごとの、色で避けた割合（50000〜100000 Tick、8 seed の平均）")
    print("| 条件 | 草食の段 有毒／無毒 | 雑食の段 有毒／無毒 | 肉食の段 有毒／無毒 | 狩る側（0.3 以上）有毒／無毒 | 段階 2 と同じ形の seed | 狩る側が見た有毒な獲物の色の害を覚えていた割合 有毒／無毒 | 追い始めた相手のうち有毒 | かみついた相手のうち有毒 |")
    print("|" + "---|" * 9)
    for name, arm in arms:
        ss = list(summ[arm].values())
        lv = []
        for k in range(3):
            lv.append(" / ".join(fmt(mean([s[f"ref_level_{c}"][k] for s in ss]), 3) for c in CLASSES))
        hunter = " / ".join(fmt(mean([s[f"ref_hunter_{c}"] for s in ss]), 3) for c in CLASSES)
        harm = " / ".join(fmt(mean([s[f"harm_{c}"] for s in ss]), 3) for c in CLASSES)
        print(
            f"| {name} | {lv[0]} | {lv[1]} | {lv[2]} | {hunter} | {sum(s['p2'] for s in ss)}/{len(ss)} | {harm} | "
            f"{fmt(mean([s['hunt_toxic'] for s in ss]), 3)} | {fmt(mean([s['bite_toxic'] for s in ss]), 3)} |"
        )

    print()
    print("### 選ぶ側が見た回数 有毒／無毒（8 seed の合計）")
    print("| 条件 | 草食の段 | 雑食の段 | 肉食の段 |")
    print("|---|---|---|---|")
    for name, arm in arms:
        ss = list(summ[arm].values())
        cells = [
            " / ".join(f"{sum((s[f'seen_{c}'][k] or 0) for s in ss):.0f}" for c in CLASSES) for k in range(3)
        ]
        print(f"| {name} | {cells[0]} | {cells[1]} | {cells[2]} |")

    print()
    print("### 診断 (c)：かみつき 1 回あたりの反撃（seed ごと）")
    print("| seed | TC | TLC | TLC が少ない | TL 狩る側 避けた割合 有毒／無毒 | TL 害を覚えていた割合 有毒 |")
    print("|---|---|---|---|---|---|")
    fewer = 0
    for sd in sorted(summ[tlc]):
        a, b, t = summ[tc].get(sd), summ[tlc][sd], summ[tl].get(sd)
        low = a is not None and a["counter_per_bite"] is not None and b["counter_per_bite"] is not None and (
            b["counter_per_bite"] < a["counter_per_bite"]
        )
        fewer += low
        print(
            f"| {sd} | {fmt(a['counter_per_bite'] if a else None, 4)} | {fmt(b['counter_per_bite'], 4)} | {'○' if low else '×'} | "
            f"{fmt(t['ref_hunter_toxic'] if t else None, 3)} / {fmt(t['ref_hunter_nontoxic'] if t else None, 3)} | "
            f"{fmt(t['harm_toxic'] if t else None, 3)} |"
        )
    n = len(summ[tlc])
    print()
    print(
        f"(c) 反撃が TLC で TC より少ない seed：{fewer}/{n}（目安 {math.ceil(n * 3 / 4)}）。"
        f"反撃の回数（8 seed の合計）TC {sum(s['counter'] or 0 for s in summ[tc].values()):.0f}、"
        f"TLC {sum(s['counter'] or 0 for s in summ[tlc].values()):.0f}"
    )


if __name__ == "__main__":
    main()
