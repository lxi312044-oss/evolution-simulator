"""Issue #85 G3 (measurement only): why the colors of toxic animals do not gather.
Readings fixed in Issue #85 on 2026-12-01. Usage:
python tools/analyze_issue85_g3.py DIR NAME=ARM ... [--pair LEARN=NOLEARN ...]
"""
import os
import statistics
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402

TICKS = [0, 5000, 10000, 20000, 30000, 50000, 75000, 100000]
WINDOWS = [(10000, 30000), (50000, 100000)]
G = ["defended", "mimic", "other"]


def at(rows, tick):
    return next((r for r in rows if r["tick"] == tick), None)


def interval(rows, key, a, b):
    ra, rb = at(rows, a), at(rows, b)
    if ra is None or rb is None or ra[key] is None or rb[key] is None:
        return None
    return rb[key] - ra[key]


def window_mean(rows, key, a, b):
    return mean([r[key] for r in rows if a <= r["tick"] <= b and r["tick"] % 1000 == 0])


def main():
    args = sys.argv[2:]
    pairs = []
    if "--pair" in args:
        k = args.index("--pair")
        pairs = [tuple(p.split("=", 1)) for p in args[k + 1:]]
        args = args[:k]
    found = runs(sys.argv[1])
    arms = [tuple(a.split("=", 1)) for a in args]
    names = {arm: name for name, arm in arms}

    for key, label in [
        ("founder_lineages", "創始者の系統の数（8 seed の中央値）"),
        ("color_spread", "色の広がり（8 seed の平均）"),
        ("color_toxicity_r2", "色のばらつきのうち毒の有無で説明できる割合（8 seed の平均）"),
        ("herbivores", "動物の数（8 seed の平均）"),
    ]:
        print(f"### {label}")
        print("| 条件 | " + " | ".join(str(t) for t in TICKS) + " |")
        print("|" + "---|" * (len(TICKS) + 1))
        for name, arm in arms:
            cells = []
            for t in TICKS:
                v = [at(rows, t)[key] for rows in found[arm].values() if at(rows, t) is not None]
                v = [x for x in v if x is not None]
                if not v:
                    cells.append("—")
                elif key == "founder_lineages":
                    cells.append(fmt(statistics.median(v), 1))
                else:
                    cells.append(fmt(mean(v), 3 if key != "herbivores" else 0))
            print(f"| {name} | " + " | ".join(cells) + " |")
        print()

    print("### 系統の数が 5 以下になった seed と、30000 Tick までの動物の数の最小")
    print("| 条件 | 30000 Tick で 5 以下の seed | 100000 Tick で 5 以下の seed | 30000 Tick までの最小（seed ごと） |")
    print("|---|---|---|---|")
    for name, arm in arms:
        seeds = found[arm]
        f30 = [at(r, 30000)["founder_lineages"] for r in seeds.values()]
        f100 = [at(r, 100000)["founder_lineages"] for r in seeds.values()]
        mins = [min(x["herbivores"] for x in r if x["tick"] <= 30000) for r in seeds.values()]
        print(
            f"| {name} | {sum(x <= 5 for x in f30)}/{len(f30)} | {sum(x <= 5 for x in f100)}/{len(f100)} | "
            + " / ".join(f"{m:.0f}" for m in mins)
            + " |"
        )
    print()

    for a, b in WINDOWS:
        print(f"### {a}〜{b} Tick：仕留められた割合（1000 個体 Tick あたり）と、色の指標（8 seed の平均）")
        print("| 条件 | 仕留められた 守られた/擬態/その他 | その他が擬態の 2 倍以上の seed | 色の広がり | 毒で説明できる割合 | 有毒と無毒の平均の色の距離 |")
        print("|---|---|---|---|---|---|")
        for name, arm in arms:
            rates = {g: [] for g in G}
            twice = 0
            n = 0
            for rows in found[arm].values():
                r = {}
                for g in G:
                    k = interval(rows, f"mim_kills_{g}", a, b)
                    e = interval(rows, f"mim_exposure_{g}", a, b)
                    r[g] = k * 1000 / e if k is not None and e else None
                    rates[g].append(r[g])
                n += 1
                if r["other"] is not None and r["mimic"] is not None and r["other"] >= 2 * r["mimic"] and r["other"] > 0:
                    twice += 1
            seeds = found[arm].values()
            print(
                f"| {name} | " + "/".join(fmt(mean(rates[g]), 3) for g in G)
                + f" | {twice}/{n} | {fmt(mean([window_mean(r, 'color_spread', a, b) for r in seeds]), 3)} | "
                + f"{fmt(mean([window_mean(r, 'color_toxicity_r2', a, b) for r in seeds]), 3)} | "
                + f"{fmt(mean([window_mean(r, 'toxic_nontoxic_mean_color_distance', a, b) for r in seeds]), 3)} |"
            )
        print()

    if pairs:
        print("### 学習あり − 学習なし（50000〜100000 Tick、8 seed の平均の差）")
        print("| 組 | 色の広がりの差 | 毒で説明できる割合の差 |")
        print("|---|---|---|")
        for la, nl in pairs:
            def avg(arm, key):
                return mean([window_mean(r, key, 50000, 100000) for r in found[arm].values()])
            ds = avg(la, "color_spread") - avg(nl, "color_spread")
            dr = avg(la, "color_toxicity_r2") - avg(nl, "color_toxicity_r2")
            print(f"| {names.get(la, la)} − {names.get(nl, nl)} | {ds:+.3f} | {dr:+.3f} |")


if __name__ == "__main__":
    main()
