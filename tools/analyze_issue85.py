"""Issue #85 stage 1: one body (diet gradient). Usage:
python tools/analyze_issue85.py DIR CONTROL NAME=ARM [NAME=ARM ...]
DIR holds diet_goal CSVs (<arm>_<seed>.csv) with the uni_* columns. With one body every
animal is in the herbivore columns; "hunters" are animals with a diet value of 0.5 or more
(histogram bins 5..9). Window 10000..30000 (records every 500 Ticks).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

W0, W1 = 10000, 30000


def hist(r, lo, hi):
    return sum(r[f"herbivore_diet_hist{b}"] for b in range(lo, hi + 1))


def first_crash(rows):
    peak = max(r["herbivores"] for r in rows if r["tick"] <= 6000)
    low = [r["tick"] for r in rows if 3000 <= r["tick"] <= 12000 and r["herbivores"] < 0.1 * peak]
    return (low[0], low[-1]) if low else None


def main():
    directory, control = sys.argv[1], sys.argv[2]
    found = runs(directory)
    arms = [("対照（今の標準）", control)] + [tuple(s.split("=", 1)) for s in sys.argv[3:]]
    print("### 数と食性の値（10000〜30000 Tick、8 seed の平均）")
    print("| 条件 | 完走 | 動物の絶滅 | 動物（草食の体）の数 | 肉食の体の数 | 植物の数 | 食性の値の平均 | 値 0.5 以上の数 | 値 0.5 以上がいた割合 | 中間（0.3〜0.7）の割合 |")
    print("|" + "---|" * 10)
    for name, arm in arms:
        per = []
        for rows in found[arm].values():
            w = [r for r in rows if W0 <= r["tick"] <= W1]
            tot = [hist(r, 0, 9) for r in w]
            per.append({
                "complete": rows[-1]["tick"] >= W1,
                "extinct": any(r["herbivores"] == 0 for r in rows),
                "animals": mean([r["herbivores"] for r in w]),
                "carn": mean([r["carnivores"] for r in w]),
                "plants": mean([r["plants"] for r in w]),
                "diet": mean([r["herbivore_diet_mean"] for r in w if r["herbivores"] > 0]),
                "hunters": mean([hist(r, 5, 9) for r in w]),
                "present": mean([1.0 if hist(r, 5, 9) > 0 else 0.0 for r in w]),
                "mid": mean([hist(r, 3, 6) / t for r, t in zip(w, tot) if t > 0]),
            })
        n = len(per)
        print(f"| {name} | {sum(p['complete'] for p in per)}/{n} | {sum(p['extinct'] for p in per)}/{n} | "
              f"{fmt(mean([p['animals'] for p in per]), 0)} | {fmt(mean([p['carn'] for p in per]), 1)} | "
              f"{fmt(mean([p['plants'] for p in per]), 0)} | {fmt(mean([p['diet'] for p in per]), 3)} | "
              f"{fmt(mean([p['hunters'] for p in per]), 1)} | {fmt(mean([p['present'] for p in per]))} | "
              f"{fmt(mean([p['mid'] for p in per]), 3)} |")

    print()
    print("### 食性の値の分布の移り変わり（8 seed の合計、10 区間：0〜0.1 … 0.9〜1）")
    print("| 条件 | Tick | 分布 |")
    print("|---|---|---|")
    for name, arm in arms:
        for t in (0, 5000, 10000, 20000, 30000):
            bins = [0] * 10
            for rows in found[arm].values():
                r = next((r for r in rows if r["tick"] == t), None)
                if r is None:
                    continue
                for b in range(10):
                    bins[b] += r[f"herbivore_diet_hist{b}"]
            print(f"| {name} | {t} | {' / '.join(str(int(x)) for x in bins)} |")

    print()
    print("### 狩り（10000〜30000 Tick、8 seed の合計。率は動物 1 体 1000 Tick あたり）")
    print("| 条件 | 狩りを選んだ割合 | かみつき | 仕留めた数 | 肉から得たエネルギー | 狩る相手を見た割合 | 最初の絶滅期を値 0.5 以上が越えた seed |")
    print("|" + "---|" * 7)
    for name, arm in arms:
        tot = {k: 0.0 for k in ("hunt_ticks", "bites", "kills", "meat_energy", "threat_ticks")}
        ticks = 0.0
        survived = 0
        for rows in found[arm].values():
            a = next(r for r in rows if r["tick"] == W0)
            b = next(r for r in rows if r["tick"] == W1)
            for k in tot:
                tot[k] += b[f"uni_{k}"] - a[f"uni_{k}"]
            ticks += sum(r["herbivores"] * 500 for r in rows if W0 < r["tick"] <= W1)
            c = first_crash(rows)
            start, end = c if c else (3000, 12000)
            span = [r for r in rows if start <= r["tick"] <= end + 1000]
            survived += bool(span) and min(hist(r, 5, 9) for r in span) > 0
        k = ticks / 1000
        print(f"| {name} | {fmt(tot['hunt_ticks'] / ticks if ticks else None, 4)} | {fmt(tot['bites'] / k if k else None, 3)} | "
              f"{fmt(tot['kills'] / k if k else None, 4)} | {fmt(tot['meat_energy'] / k if k else None, 3)} | "
              f"{fmt(tot['threat_ticks'] / ticks if ticks else None, 4)} | {survived}/{len(found[arm])} |")


if __name__ == "__main__":
    main()
