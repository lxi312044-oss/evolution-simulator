"""Issue #92 stage 3: P50 (toxic plant bonus 0.5 from resistance 0.5) against the standard,
16 seeds x 200000 Ticks (readings fixed in Issue #92 before the runs).

Usage: python tools/analyze_issue92_s3.py RUN_ROOT CONTROL_DIR STAGE2_DIR

RUN_ROOT holds a/ (seeds 90001-90008) and b/ (seeds 90009-90016), each with STD1202 and
STD1202_TP50_TR50. CONTROL_DIR holds DE_H20_M15_K50_RK (base of the Issue #83 criteria).
STAGE2_DIR holds stage 2: the rows of seeds 90001-90008 up to 100000 Ticks must be identical.
- Criterion 1: the mean resistance (all animals, types 0 and 1) over 150000-200000 Ticks,
  over the 16 seeds, at least 0.05 above the standard's.
- Criterion 2: on the new seeds 90009-90016 (rows up to 100000 Ticks, the stage 2 ruler):
  at least as many Issue #83 criteria, the avoidance of defended prey at least 0.8 times early
  and late, Issue #83 criterion 5 met, hunters present at least 0.8 times as long late.
"""
import csv
import glob
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue89_s2 as a89  # noqa: E402
import analyze_issue85_s3 as s85  # noqa: E402
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402

S, P = "STD1202", "STD1202_TP50_TR50"
ARMS = [("S（今の標準）", S), ("P50（植物だけ・0.5）", P)]
CONTROL = "DE_H20_M15_K50_RK"
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
END = 200000
LONG = (150000, 200000)


def same_rows(a_path, b_path, upto):
    """Raw CSV rows of both files up to `upto` Ticks: header and every row identical."""
    with open(a_path, newline="") as fa, open(b_path, newline="") as fb:
        ra, rb = list(csv.reader(fa)), list(csv.reader(fb))
    ti = ra[0].index("tick")
    ka = [r for r in ra[1:] if int(r[ti]) <= upto]
    kb = [r for r in rb[1:] if int(r[ti]) <= upto]
    return ra[0] == rb[0] and ka == kb, len(ka)


def resist(rows, lo, hi):
    """(sum of resistance, animal-ticks) between Ticks lo and hi, from the cumulative sums."""
    a = next((r for r in rows if r["tick"] == lo), None) if lo else None
    b = next(r for r in rows if r["tick"] == hi)
    g = lambda r, k: (r.get(k) or 0) if r else 0  # noqa: E731
    ticks = sum(g(b, f"why_d{c}_{w}") - g(a, f"why_d{c}_{w}") for c in range(4) for w in WHY)
    total = sum(g(b, f"resist_d{c}_{p}") - g(a, f"resist_d{c}_{p}") for c in range(4) for p in ("t0", "t1"))
    return total, ticks


def mean_resistance(by_seed, lo, hi):
    pairs = [resist(rows, lo, hi) for rows in by_seed.values()]
    t = sum(p[1] for p in pairs)
    return sum(p[0] for p in pairs) / (2 * t) if t else None


def long_window(rows):
    """Readings over 150000-200000 Ticks."""
    w = [r for r in rows if LONG[0] <= r["tick"] <= LONG[1] and r["tick"] % 1000 == 0]
    hunters = [sum(r[f"herbivore_diet_hist{b}"] for b in range(3, 10)) for r in w]
    a = next(r for r in rows if r["tick"] == LONG[0])
    b = rows[-1]
    g = lambda r, k: r.get(k) or 0  # noqa: E731
    plant_toxic = g(b, "plant_tox_n_d0_toxic") - g(a, "plant_tox_n_d0_toxic")
    plant_all = plant_toxic + g(b, "plant_tox_n_d0_safe") - g(a, "plant_tox_n_d0_safe")
    bonus_e = sum(g(b, f"tox_bonus_e_d{c}") - g(a, f"tox_bonus_e_d{c}") for c in range(4))
    gained = sum(g(b, f"{k}_d{c}") - g(a, f"{k}_d{c}") for k in ("plant_e", "meat_e", "carcass_e") for c in range(4))
    return {
        "avoid": mean([r["mim_avoid_defended"] for r in w]),
        "avoid_other": mean([r["mim_avoid_other"] for r in w]),
        "p2": s85.a76.judge(s85.e1.summary(rows, *LONG), None)["P2"],
        "present": mean([1.0 if h > 0 else 0.0 for h in hunters]),
        "hunters": mean(hunters),
        "animals": mean([r["herbivores"] for r in w]),
        "plants": mean([r["plants"] for r in w]),
        "alive": rows[-1]["herbivores"] > 0,
        "plant_toxic": plant_toxic / plant_all if plant_all else None,
        "bonus_e": bonus_e / gained if gained else None,
    }


def main():
    root, control_dir, stage2_dir = sys.argv[1:4]
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    print("## 再現の確認（Seed 90001〜90008、100000 Tick まで）")
    for arm in (S, P):
        res = []
        for path in sorted(glob.glob(os.path.join(stage2_dir, f"{arm}_9000?.csv"))):
            ok, n = same_rows(path, os.path.join(root, "a", os.path.basename(path)), 100000)
            res.append((os.path.basename(path)[-9:-4], ok, n))
        print(f"- {arm}：{sum(ok for _, ok, _ in res)}/{len(res)} seed が一致（各 {res[0][2]} 行）"
              + ("" if all(ok for _, ok, _ in res) else f"。不一致：{[s for s, ok, _ in res if not ok]}"))

    all16 = {arm: {**a[arm], **b[arm]} for _, arm in ARMS}
    done = {arm: sum(1 for r in all16[arm].values() if r[-1]["tick"] >= END) for _, arm in ARMS}
    print()
    print("## 平均耐性（全動物、種類 0 と 1、16 seed の合計）")
    step = END // 8
    spans = [(i * step, (i + 1) * step) for i in range(8)]
    print(f"| 腕 | {END} Tick まで | " + " | ".join(f"{lo // 1000}〜{hi // 1000}k" for lo, hi in spans) + f" | {LONG[0] // 1000}〜{LONG[1] // 1000}k |")
    print("|---|---|" + "---:|" * (len(spans) + 1))
    for name, arm in ARMS:
        cells = [fmt(mean_resistance(all16[arm], lo, hi), 3) for lo, hi in spans]
        print(f"| {name} | {done[arm]}/{len(all16[arm])} | " + " | ".join(cells) + f" | {fmt(mean_resistance(all16[arm], *LONG), 3)} |")
    per = []
    for sd in sorted(all16[S]):
        rs = mean_resistance({sd: all16[S][sd]}, *LONG)
        rp = mean_resistance({sd: all16[P][sd]}, *LONG)
        per.append((sd, rs, rp))
    higher = sum(1 for _, rs, rp in per if rs is not None and rp is not None and rp > rs)
    print(f"\nseed ごと 150〜200k（S / P50）：" + "　".join(f"{sd}: {fmt(rs, 3)}/{fmt(rp, 3)}" for sd, rs, rp in per))
    print(f"P50 のほうが高い seed：{higher}/{len(per)}")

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

    def ruler(group):
        """The stage 2 ruler on rows up to 100000 Ticks."""
        out = {}
        for _, arm in ARMS:
            cut = {sd: [r for r in rows if r["tick"] <= 100000] for sd, rows in group[arm].items()}
            vals = {sd: seed_values(r, False) for sd, r in cut.items()}
            ext = [a89.extra(r) for r in cut.values()]
            k = counts(vals, c_herb)
            c, tot = conditions(k)
            out[arm] = {
                "c": c, "tot": tot, "k": k,
                "avoid": [mean([x["avoid_early"] for x in ext]), mean([x["avoid_late"] for x in ext])],
            }
        return out

    for title, group in (("新しい 8 seed（90009〜90016）", b), ("段階 2 の 8 seed（90001〜90008、再現）", a)):
        r = ruler(group)
        print()
        print(f"## {title}：0〜100000 Tick、段階 2 と同じ物差し")
        print("| 腕 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 避ける割合 前半 / 後半 | P2 前半 / 後半 | 狩る側がいた時間（後半） | 0 になった回数 |")
        print("|---|---|---|---|---|---|---|")
        for name, arm in ARMS:
            x = r[arm]
            print(f"| {name} | {x['tot']}/6 | {' / '.join('○' if y else '×' for y in x['c'])} | "
                  f"{fmt(x['avoid'][0], 3)} / {fmt(x['avoid'][1], 3)} | {x['k']['P2']} / {x['k']['P2_late']} | "
                  f"{fmt(x['k']['present_late'])} | {x['k']['ext']} |")
        if group is b:
            sx, px = r[S], r[P]
            ratio = [p / s if p is not None and s else None for p, s in zip(px["avoid"], sx["avoid"])]
            present = px["k"]["present_late"] / sx["k"]["present_late"] if sx["k"]["present_late"] else None
            crit2 = [px["tot"] >= sx["tot"], all(q is not None and q >= 0.8 for q in ratio), px["c"][4],
                     present is not None and present >= 0.8]
            rs, rp = mean_resistance(all16[S], *LONG), mean_resistance(all16[P], *LONG)
            crit1 = rs is not None and rp is not None and rp - rs >= 0.05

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
    print("## 判断の目安（Issue #92 段階 3 で前もって決めたもの）")
    print(f"- 1. 150〜200k の平均耐性：S {fmt(rs, 3)}、P50 {fmt(rp, 3)}（差 {fmt(rp - rs if rp is not None and rs is not None else None, 3)}）→ {'○' if crit1 else '×'}")
    print(f"- 2-1. 新しい 8 seed の #83 の条件：S {sx['tot']}、P50 {px['tot']} → {'○' if crit2[0] else '×'}")
    print(f"- 2-2. 避ける割合の比：前半 {fmt(ratio[0])}・後半 {fmt(ratio[1])} → {'○' if crit2[1] else '×'}")
    print(f"- 2-3. 草食（条件 5）→ {'○' if crit2[2] else '×'}")
    print(f"- 2-4. 狩る側が後半にいた時間の比：{fmt(present)} → {'○' if crit2[3] else '×'}")
    print(f"- 推す：{'はい' if crit1 and all(crit2) else 'いいえ'}")


if __name__ == "__main__":
    main()
