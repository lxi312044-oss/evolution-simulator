"""Issue #85 stage 1b: items 1-5 of the completion definition (readings fixed in Issue #85,
2026-11-30). Usage:
python tools/analyze_issue85_1b.py DIR CONTROL NOHUNT NAME=ARM [NAME=ARM ...]
Levels by diet value: herbivore < 0.3, omnivore 0.3-0.7, carnivore >= 0.7 (histogram bins
0-2, 3-6, 7-9). Window 50000..100000; drift compares 50000..75000 with 75000..100000.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

W0, WM, W1 = 50000, 75000, 100000
LEVELS = [(0, 2), (3, 6), (7, 9)]


def level_counts(r):
    return [sum(r[f"herbivore_diet_hist{b}"] for b in range(lo, hi + 1)) for lo, hi in LEVELS]


def window(rows, lo, hi):
    return [r for r in rows if lo <= r["tick"] <= hi]


def delta(rows, key):
    a = next(r for r in rows if r["tick"] == W0)
    b = next(r for r in rows if r["tick"] == W1)
    return b[key] - a[key]


def seed_summary(rows):
    w = window(rows, W0, W1)
    counts = [mean([level_counts(r)[k] for r in w]) for k in range(3)]
    total = [sum(level_counts(r)) for r in w]
    s = {
        "complete": rows[-1]["tick"] >= W1,
        "extinct": any(r["herbivores"] == 0 for r in rows),
        "levels": counts,
        "carn_present": mean([1.0 if level_counts(r)[2] > 0 else 0.0 for r in w]),
        "drift": drift(rows),
        "share03": mean([(c[1] + c[2]) / t for c, t in zip((level_counts(r) for r in w), total) if t > 0]),
    }
    if "uni_plant_energy_l0" in rows[0]:
        s["plant"] = [delta(rows, f"uni_plant_energy_l{k}") for k in range(3)]
        s["meat"] = [delta(rows, f"uni_meat_energy_l{k}") for k in range(3)]
        s["upkeep"] = delta(rows, "uni_upkeep_energy")
        s["kills"] = delta(rows, "uni_kills")
    # Item 4 (observation): lag (in 500-Tick records) at which hunters (>= 0.3) best follow
    # herbivores (< 0.3), from the correlation of their changes.
    hv = [level_counts(r)[0] for r in w]
    hu = [level_counts(r)[1] + level_counts(r)[2] for r in w]
    s["lag"] = best_lag(hv, hu)
    return s


def drift(rows):
    late = mean([r["herbivore_diet_mean"] for r in window(rows, WM, W1) if r["herbivores"] > 0])
    early = mean([r["herbivore_diet_mean"] for r in window(rows, W0, WM) if r["herbivores"] > 0])
    return None if late is None or early is None else late - early


def best_lag(x, y, max_lag=20):
    def corr(a, b):
        if len(a) < 3:
            return None
        ma, mb = sum(a) / len(a), sum(b) / len(b)
        va = sum((u - ma) ** 2 for u in a)
        vb = sum((v - mb) ** 2 for v in b)
        if va == 0 or vb == 0:
            return None
        return sum((u - ma) * (v - mb) for u, v in zip(a, b)) / (va * vb) ** 0.5
    best = None
    for lag in range(0, max_lag + 1):
        c = corr(x[: len(x) - lag] if lag else x, y[lag:])
        if c is not None and (best is None or c > best[1]):
            best = (lag, c)
    return best


def main():
    directory, control, nohunt = sys.argv[1], sys.argv[2], sys.argv[3]
    found = runs(directory)
    arms = [("対照（今の標準）", control), ("狩りなし", nohunt)] + [tuple(s.split("=", 1)) for s in sys.argv[4:]]
    summ = {arm: {sd: seed_summary(rows) for sd, rows in found[arm].items()} for _, arm in arms}
    nh = summ[nohunt]

    print("### 項目 1 ピラミッドと安定（50000〜100000 Tick、8 seed の平均）")
    print("| 条件 | 完走 | 絶滅 | 草食（<0.3） | 雑食（0.3〜0.7） | 肉食（≥0.7） | 草食＞雑食＞肉食 | 肉食がいた時間 | 植物から（草食の段） | 肉から（雑食＋肉食の段） | 値の平均の変化 | 判定 |")
    print("|" + "---|" * 12)
    for name, arm in arms:
        ss = list(summ[arm].values())
        lv = [mean([s["levels"][k] for s in ss]) for k in range(3)]
        order = lv[0] > lv[1] > lv[2] > 0
        present = mean([s["carn_present"] for s in ss])
        drift = mean([s["drift"] for s in ss if s["drift"] is not None])
        if "plant" in ss[0]:
            plant0 = sum(s["plant"][0] for s in ss)
            meat12 = sum(s["meat"][1] + s["meat"][2] for s in ss)
            flow = plant0 > meat12
            flow_txt = (f"{plant0:.0f}", f"{meat12:.0f}")
        else:
            flow, flow_txt = None, ("—", "—")
        ok = (order and present >= 0.5 and flow and drift is not None and abs(drift) < 0.03
              and not any(s["extinct"] for s in ss) and all(s["complete"] for s in ss))
        print(f"| {name} | {sum(s['complete'] for s in ss)}/{len(ss)} | {sum(s['extinct'] for s in ss)}/{len(ss)} | "
              f"{fmt(lv[0], 0)} | {fmt(lv[1], 1)} | {fmt(lv[2], 1)} | {'○' if order else '×'} | {fmt(present)} | "
              f"{flow_txt[0]} | {flow_txt[1]} | {fmt(drift, 3)} | {'○' if ok else '×'} |")

    print()
    print("### 項目 2 肉の割合（段ごと、50000〜100000 Tick、8 seed の合計）・項目 3 狩りなしとの比較・項目 4 周期")
    print("| 条件 | 肉の割合 草食／雑食／肉食の段 | 段が上がるほど高い | 値 0.3 以上の割合 | 狩りなしより高い seed | 仕留めた数 | 牙のコスト | 狩る側が草食に遅れる（記録の数、相関） |")
    print("|" + "---|" * 8)
    for name, arm in arms:
        ss = summ[arm]
        vals = list(ss.values())
        if "plant" in vals[0]:
            shares = []
            for k in range(3):
                p = sum(s["plant"][k] for s in vals)
                m = sum(s["meat"][k] for s in vals)
                shares.append(m / (p + m) if p + m > 0 else None)
            rising = all(a is not None and b is not None and a < b for a, b in zip(shares, shares[1:]))
            share_txt = " / ".join(fmt(x) for x in shares)
            kills = f"{sum(s['kills'] for s in vals):.0f}"
            upkeep = f"{sum(s['upkeep'] for s in vals):.0f}"
        else:
            rising, share_txt, kills, upkeep = None, "—", "—", "—"
        higher = sum(
            1
            for sd, s in ss.items()
            if sd in nh and s["share03"] is not None and nh[sd]["share03"] is not None
            and s["share03"] > nh[sd]["share03"]
        )
        lags = [s["lag"] for s in vals if s["lag"]]
        lag_txt = f"{fmt(mean([l[0] for l in lags]), 1)}、{fmt(mean([l[1] for l in lags]))}" if lags else "—"
        print(f"| {name} | {share_txt} | {'—' if rising is None else ('○' if rising else '×')} | "
              f"{fmt(mean([s['share03'] for s in vals if s['share03'] is not None]), 3)} | {higher}/{len(ss)} | {kills} | {upkeep} | {lag_txt} |")

    print()
    print("### 食性の値の分布（8 seed の合計、10 区間：0〜0.1 … 0.9〜1）")
    print("| 条件 | Tick | 分布 |")
    print("|---|---|---|")
    for name, arm in arms:
        for t in (10000, 30000, 50000, 75000, 100000):
            bins = [0] * 10
            for rows in found[arm].values():
                r = next((r for r in rows if r["tick"] == t), None)
                if r:
                    for b in range(10):
                        bins[b] += r[f"herbivore_diet_hist{b}"]
            print(f"| {name} | {t} | {' / '.join(str(int(x)) for x in bins)} |")


if __name__ == "__main__":
    main()
