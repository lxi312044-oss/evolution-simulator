"""Issue #85 stage 2: item 6 (hunters avoid toxic prey by color) and the stage 2 observations
(readings fixed in Issue #85, 2026-12-01). Usage:
python tools/analyze_issue85_s2.py DIR T_ARM TL_ARM [NAME=ARM ...]
Window 50000..100000 (cumulative counters as differences). Per seed (P2 form, pass if >= 6/8):
toxic refusal = refused / seen of toxic nearest prey >= 0.2 and >= 2x the non-toxic refusal.
Also: the toxic share of bites is lower in TL than in T in >= 6/8 seeds.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

W0, W1 = 50000, 100000


def diff(rows, key):
    a = next((r for r in rows if r["tick"] == W0), None)
    b = next((r for r in rows if r["tick"] == W1), None)
    if a is None or b is None:
        return None
    return b[key] - a[key]


def ratio(a, b):
    return a / b if a is not None and b else None


def seed_summary(rows):
    w = [r for r in rows if W0 <= r["tick"] <= W1]
    s = {"complete": rows[-1]["tick"] >= W1}
    seen = [diff(rows, "uni_seen_toxic"), diff(rows, "uni_seen_nontoxic")]
    refused = [diff(rows, "uni_refused_toxic"), diff(rows, "uni_refused_nontoxic")]
    bites = [diff(rows, "uni_bites_toxic"), diff(rows, "uni_bites_nontoxic")]
    s["seen"], s["refused"], s["bites"] = seen, refused, bites
    s["refuse"] = [ratio(refused[k], seen[k]) for k in range(2)]
    total = None if None in bites else sum(bites)
    s["bite_toxic_share"] = ratio(bites[0], total)
    s["dose"] = diff(rows, "uni_toxin_dose")
    s["counter"] = diff(rows, "uni_counterattacks")
    s["counter_e"] = diff(rows, "uni_counter_energy")
    s["toxic_share"] = mean([r["toxic_animals"] / r["herbivores"] for r in w if r["herbivores"] > 0])
    t = s["refuse"]
    s["item6a"] = t[0] is not None and t[1] is not None and t[0] >= 0.2 and t[0] >= 2 * t[1]
    return s


def main():
    directory, t_arm, tl_arm = sys.argv[1], sys.argv[2], sys.argv[3]
    found = runs(directory)
    arms = [("T（被毒・反撃）", t_arm), ("TL（＋色の学習）", tl_arm)] + [
        tuple(a.split("=", 1)) for a in sys.argv[4:]
    ]
    summ = {arm: {sd: seed_summary(rows) for sd, rows in found[arm].items()} for _, arm in arms}

    print("### 項目 6 と段階 2 の観察（50000〜100000 Tick）")
    print("| 条件 | 完走 | 色で避けた割合 有毒／無毒 | 有毒≥0.2 かつ 無毒の 2 倍以上の seed | かみついた相手のうち有毒 | 移った毒の量 | 反撃の回数 | 反撃で失ったエネルギー | 有毒な動物の割合 |")
    print("|" + "---|" * 9)
    for name, arm in arms:
        ss = list(summ[arm].values())
        n = len(ss)
        ref = [mean([s["refuse"][k] for s in ss]) for k in range(2)]
        print(
            f"| {name} | {sum(s['complete'] for s in ss)}/{n} | {fmt(ref[0], 3)} / {fmt(ref[1], 3)} | "
            f"{sum(s['item6a'] for s in ss)}/{n} | {fmt(mean([s['bite_toxic_share'] for s in ss]), 3)} | "
            f"{fmt(sum(s['dose'] or 0 for s in ss), 0)} | {fmt(sum(s['counter'] or 0 for s in ss), 0)} | "
            f"{fmt(sum(s['counter_e'] or 0 for s in ss), 0)} | {fmt(mean([s['toxic_share'] for s in ss]), 3)} |"
        )

    print()
    print("### seed ごと（TL と T）")
    print("| seed | TL 避けた割合 有毒／無毒 | TL 見た回数 有毒／無毒 | 項目 6 前半 | かみついた相手のうち有毒 T → TL | TL が低い |")
    print("|---|---|---|---|---|---|")
    t, tl = summ[t_arm], summ[tl_arm]
    lower = 0
    for sd in sorted(tl):
        a, b = tl[sd], t.get(sd)
        low = b is not None and a["bite_toxic_share"] is not None and b["bite_toxic_share"] is not None and (
            a["bite_toxic_share"] < b["bite_toxic_share"]
        )
        lower += low
        print(
            f"| {sd} | {fmt(a['refuse'][0], 3)} / {fmt(a['refuse'][1], 3)} | {fmt(a['seen'][0], 0)} / {fmt(a['seen'][1], 0)} | "
            f"{'○' if a['item6a'] else '×'} | {fmt(b['bite_toxic_share'] if b else None, 3)} → {fmt(a['bite_toxic_share'], 3)} | "
            f"{'○' if low else '×'} |"
        )
    n = len(tl)
    need = math.ceil(n * 3 / 4)
    first = sum(s["item6a"] for s in tl.values())
    print()
    print(
        f"項目 6：避けた割合の条件 {first}/{n}（必要 {need}）、有毒にかみつく割合が T より低い {lower}/{n}（必要 {need}）"
        f" → {'○' if first >= need and lower >= need else '×'}"
    )


if __name__ == "__main__":
    main()
