"""Issue #85 E1: the Issue #76 mimicry criteria (P1-P3, M1, M1 revised, M2) read from the
diet_goal mim_* columns, whose predators are carnivores (two-body world) or hunters at diet
value 0.3 or above (one-body world). Readings fixed in Issue #85 on 2026-12-01. Usage:
python tools/analyze_issue85_e1.py DIR NAME=ARM[:NL_ARM] ...
The definitions follow tools/analyze_issue76.py (judge and the revised M1 are imported from it);
only the window is a parameter: 10000..30000 (Issue #76) and 50000..100000.
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue76 as a76  # noqa: E402
from analyze_issue78 import runs  # noqa: E402

G = a76.G
WINDOWS = [(10000, 30000), (50000, 100000)]


def at(rows, tick):
    best = None
    for r in rows:
        if r["tick"] <= tick:
            best = r
    return best


def interval(rows, key, a, b):
    ra, rb = at(rows, a), at(rows, b)
    if ra is None or rb is None or ra.get(key) is None or rb.get(key) is None:
        return None
    return rb[key] - ra[key]


def summary(rows, w0, w1):
    wm = (w0 + w1) // 2
    w = [r for r in rows if w0 <= r["tick"] <= w1 and r["tick"] % 1000 == 0]
    s = {"ticks": rows[-1]["tick"]}
    s["herb_extinct"] = any(r["herbivores"] == 0 for r in rows)
    s["carn_present"] = a76.mean([1.0 if r["mim_predators"] > 0 else 0.0 for r in w])
    s["defended_share"] = a76.mean(
        [r["mim_n_defended"] / r["herbivores"] if r["herbivores"] else None for r in w]
    )
    for g in G:
        s[f"avoid_{g}"] = a76.mean([r[f"mim_avoid_{g}"] for r in w])
        att = interval(rows, f"mim_attacks_{g}", w0, w1)
        exp = interval(rows, f"mim_exposure_{g}", w0, w1)
        s[f"rate_{g}"] = att * 1000 / exp if att is not None and exp else None
        n = interval(rows, f"mim_choice_first_{g}", w0, w1) or 0
        k = interval(rows, f"mim_choice_skipped_{g}", w0, w1) or 0
        s[f"choice_n_{g}"] = n
        s[f"skip_{g}"] = k / n if n else None
    for half, (a, b) in {"h1": (w0, wm), "h2": (wm, w1)}.items():
        hw = [r for r in rows if a <= r["tick"] <= b and r["tick"] % 1000 == 0]
        s[f"mimic_share_{half}"] = a76.mean([r["mim_mimic_share"] for r in hw])
        s[f"distance_{half}"] = a76.mean([r["mim_mean_distance"] for r in hw])
    s["predators"] = a76.mean([r["mim_predators"] for r in w])
    return s


def fmt(x, nd=2):
    return a76.fmt(x, nd)


def main():
    directory = sys.argv[1]
    found = runs(directory)
    specs = []
    for a in sys.argv[2:]:
        name, rest = a.split("=", 1)
        arm, _, nl = rest.partition(":")
        specs.append((name, arm, nl or None))
    for w0, w1 in WINDOWS:
        print(f"### {w0}〜{w1} Tick（#76 と同じ定義、8 seed）")
        print("| 条件 | 捕食者がいた割合 | 捕食者の数 | 草食の絶滅 | 守られた割合 | 避けられる割合 守られた/擬態/その他 | 攻撃率 守られた/擬態/その他 | P1 | P2 | P3 | M1（新） | M1（旧） | M2 |")
        print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
        for name, arm, nl_arm in specs:
            seeds = sorted(found[arm])
            ss = {sd: summary(found[arm][sd], w0, w1) for sd in seeds}
            flags = []
            for sd in seeds:
                nl = summary(found[nl_arm][sd], w0, w1) if nl_arm and sd in found.get(nl_arm, {}) else None
                flags.append(a76.judge(ss[sd], nl))
            n = len(seeds)
            cnt = lambda k: sum(f[k] for f in flags)  # noqa: E731
            extinct = sum(ss[sd]["herb_extinct"] for sd in seeds)
            cp = a76.mean([ss[sd]["carn_present"] for sd in seeds])
            p3 = extinct <= n // 4 and cp is not None and cp >= 0.7
            avg = lambda k: a76.mean([ss[sd][k] for sd in seeds])  # noqa: E731
            print(
                f"| {name} | {fmt(cp)} | {fmt(avg('predators'), 1)} | {extinct} | {fmt(avg('defended_share'))} | "
                + "/".join(fmt(avg(f"avoid_{g}")) for g in G)
                + " | "
                + "/".join(fmt(avg(f"rate_{g}")) for g in G)
                + f" | {cnt('P1')}/{n} | {cnt('P2')}/{n} | {fmt(p3)} | {cnt('M1new')}/{n} | "
                + (f"{cnt('M1')}/{n}" if nl_arm else f"({cnt('M1')}/{n})")
                + " | "
                + (f"{cnt('M2')}/{n}" if nl_arm else f"({cnt('M2')}/{n})")
                + " |"
            )
        print()
    print("### 選べる場面（50000〜100000 Tick、8 seed の合計）")
    print("| 条件 | 場面の数 守られた/擬態/その他 | 色で飛ばした割合 守られた/擬態/その他 |")
    print("|---|---|---|")
    for name, arm, _ in specs:
        tot_n = {g: 0 for g in G}
        tot_k = {g: 0 for g in G}
        for rows in found[arm].values():
            for g in G:
                tot_n[g] += interval(rows, f"mim_choice_first_{g}", 50000, 100000) or 0
                tot_k[g] += interval(rows, f"mim_choice_skipped_{g}", 50000, 100000) or 0
        print(
            f"| {name} | " + "/".join(f"{tot_n[g]:.0f}" for g in G) + " | "
            + "/".join(fmt(tot_k[g] / tot_n[g] if tot_n[g] else None, 3) for g in G) + " |"
        )


if __name__ == "__main__":
    main()
