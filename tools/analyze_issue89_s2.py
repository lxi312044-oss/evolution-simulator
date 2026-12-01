"""Issue #89 stage 2: the standard with and without carcasses (readings fixed in Issue #89).

Usage: python tools/analyze_issue89_s2.py RUN_DIR CONTROL_DIR [STAGE0_DIR] [WRAP_S2_DIR]

RUN_DIR holds STD1201, STD1201_CR300 and STD1201_CR1500 (<arm>_<seed>.csv). CONTROL_DIR holds
the previous standard without wrap (DE_H20_M15_K50_RK), the base of the Issue #83 criteria as
in Issue #87. STAGE0_DIR (optional) holds STD1201 from the stage 0 build; WRAP_S2_DIR the U3_WR
arm of Issue #87 stage 2: the columns both have are compared row by row.
- Learning: hunters' avoidance of defended prey (`mim_avoid_defended`, mean of 1000-Tick
  records), P2, and the share of sightings of toxic prey whose color the hunter knows as
  harmful (`uni_harm_known_toxic` / `uni_seen_toxic`, increase over the window).
- Fixed judgments: learning easier when the avoidance (early or late) is at least 1.25 times
  the standard's; P2 better when it is at least 2 seeds more (early or late); an arm is
  recommended when learning is easier, it meets at least as many Issue #83 criteria as the
  standard, and hunters are present at least 0.8 times as long late.
"""
import csv
import glob
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402

ARMS = [("S（死骸なし）", "STD1201"), ("C300", "STD1201_CR300"), ("C1500", "STD1201_CR1500")]
CONTROL = "DE_H20_M15_K50_RK"
U3W = "DE_H20_M15_K75_RK_UN20_UC5_UO_UD10_UA10_KB60_KN_PT_PL_PS_PG400_PR20_CP20_CS20_WR"
EARLY, LATE = (10000, 30000), (50000, 100000)


def window(rows, span):
    return [r for r in rows if span[0] <= r["tick"] <= span[1] and r["tick"] % 1000 == 0]


def growth(rows, span, num, den):
    """Increase of cumulative `num` over that of `den` within the window."""
    w = [r for r in rows if span[0] <= r["tick"] <= span[1]]
    if len(w) < 2:
        return None
    d = (w[-1][den] or 0) - (w[0][den] or 0)
    return ((w[-1][num] or 0) - (w[0][num] or 0)) / d if d > 0 else None


def extra(rows):
    out = {}
    for name, span in (("early", EARLY), ("late", LATE)):
        w = window(rows, span)
        out[f"avoid_{name}"] = mean([r["mim_avoid_defended"] for r in w])
        out[f"avoid_other_{name}"] = mean([r["mim_avoid_other"] for r in w])
        out[f"harm_{name}"] = growth(rows, span, "uni_harm_known_toxic", "uni_seen_toxic")
        out[f"r2_{name}"] = mean([r["color_toxicity_r2"] for r in w])
        out[f"mimic_{name}"] = mean([r["mim_mimic_share"] for r in w])
        out[f"carcasses_{name}"] = mean([r.get("carcass_count") for r in w])
    late = window(rows, LATE)
    out["animals_late"] = mean([r["herbivores"] for r in late])
    out["plants_late"] = mean([r["plants"] for r in late])
    out["lineages_late"] = mean([r["founder_lineages"] for r in late])
    last = rows[-1]
    g = lambda k: last.get(k) or 0  # noqa: E731
    deaths = [g(f"death_{c}_toxic") + g(f"death_{c}_nontoxic") for c in ("predation", "age", "other")]
    total = sum(deaths)
    out["death_share"] = [d / total if total else None for d in deaths]
    out["made"] = g("carcass_made_toxic") + g("carcass_made_nontoxic")
    out["meals"] = [g("carcass_meals_toxic"), g("carcass_meals_nontoxic")]
    out["refused"] = [g("carcass_refused_toxic"), g("carcass_refused_nontoxic")]
    out["eaten_e"] = g("carcass_eaten_e")
    out["meat_e"] = g("uni_meat_energy")
    out["dose"] = g("carcass_dose")
    out["bite_dose"] = g("uni_toxin_dose")
    return out


def compare(a_dir, b_dir, a_arm, b_arm):
    """Row-by-row identity over the shared columns."""
    n, bad, cols = 0, [], 0
    for path in sorted(glob.glob(os.path.join(a_dir, f"{a_arm}_9*.csv"))):
        seed = path.rsplit("_", 1)[1]
        other = os.path.join(b_dir, f"{b_arm}_{seed}")
        if not os.path.exists(other):
            bad.append((seed, "missing"))
            continue
        a = list(csv.DictReader(open(path)))
        b = list(csv.DictReader(open(other)))
        shared = [k for k in a[0] if k in b[0] and k != "arm"]
        cols = len(shared)
        if len(a) != len(b) or any(any(x[k] != y[k] for k in shared) for x, y in zip(a, b)):
            bad.append((seed, "differs"))
        n += 1
    return n, cols, bad


def main():
    run_dir, control_dir = sys.argv[1], sys.argv[2]
    found = runs(run_dir)
    if len(sys.argv) > 3:
        n, cols, bad = compare(sys.argv[3], run_dir, "STD1201", "STD1201")
        print(f"- S（段階 0 のビルド）と S（段階 1 のビルド）：{n} 実行・共通 {cols} 列、違い {bad}")
    if len(sys.argv) > 4:
        n, cols, bad = compare(run_dir, sys.argv[4], "STD1201", U3W)
        print(f"- S と #87 段階 2 の U3_WR：{n} 実行・共通 {cols} 列、違い {bad}")
    control = runs(control_dir)[CONTROL]
    cv = {sd: seed_values(r, True) for sd, r in control.items()}
    c_herb = mean([v["herbivores"] for v in cv.values()])
    c_pred = mean([v["predators"] for v in cv.values()])
    ck = counts(cv, c_herb)
    n = len(cv)
    need = math.ceil(n * 5 / 8)
    vals = {arm: {sd: seed_values(r, False) for sd, r in found[arm].items()} for _, arm in ARMS}
    ext = {arm: {sd: extra(r) for sd, r in found[arm].items()} for _, arm in ARMS}
    ks = {arm: counts(vals[arm], c_herb) for _, arm in ARMS}
    done = {arm: sum(1 for r in found[arm].values() if r[-1]["tick"] >= 100000) for _, arm in ARMS}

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

    print()
    print("### 学習と擬態の指標")
    print("| 腕 | 100000 Tick まで | 避ける割合 前半 / 後半（守られた） | 同 その他の無毒 | 害を知っている割合 前半 / 後半 | P1 / P2 / M1 前半 | P1 / P2 / M1 後半 |")
    print("|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        e, k = ext[arm].values(), ks[arm]
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        print(
            f"| {name} | {done[arm]}/{len(found[arm])} | {fmt(m('avoid_early'), 3)} / {fmt(m('avoid_late'), 3)} | "
            f"{fmt(m('avoid_other_early'), 3)} / {fmt(m('avoid_other_late'), 3)} | "
            f"{fmt(m('harm_early'), 3)} / {fmt(m('harm_late'), 3)} | "
            f"{k['P1']} / {k['P2']} / {k['M1new']} | {k['P1_late']} / {k['P2_late']} / {k['M1new_late']} |"
        )
    print()
    print("### 狩る側・#83 の条件・生態")
    print("| 腕 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 狩る側 前半 / 後半 | 後半にいた時間 | 0 になった回数 | 周期 前半 / 後半 | 後半の動物 | 後半の植物 | 系統（後半） | 色と毒（後半 r2） | 擬態型の割合（後半） |")
    print("|" + "---|" * 12)
    for name, arm in ARMS:
        k, e = ks[arm], ext[arm].values()
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        c, total = conditions(k)
        marks = " / ".join("○" if x else "×" for x in c)
        print(
            f"| {name} | {total}/6 | {marks} | {fmt(k['pred'], 1)} / {fmt(k['pred_late'], 1)} | {fmt(k['present_late'])} | "
            f"{k['ext']} | {k['lag_early']}/{n} / {k['lag_late']}/{n} | {fmt(m('animals_late'), 0)} | {fmt(m('plants_late'), 0)} | "
            f"{fmt(m('lineages_late'), 1)} | {fmt(m('r2_late'), 3)} | {fmt(m('mimic_late'), 2)} |"
        )
    print()
    print("### 死骸と死に方（8 seed の平均、最後の Tick の累計）")
    print("| 腕 | 死に方 捕食 / 寿命 / そのほか | できた死骸 | 残っている死骸 後半 | 死骸の食事 毒あり / なし | 記憶で避けた 毒あり / なし | 死骸から得た E ÷ 肉全体の E | 死骸からの毒 ÷ 毒全体 |")
    print("|---|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        e = list(ext[arm].values())
        share = [mean([x["death_share"][i] for x in e]) for i in range(3)]
        meals = [mean([x["meals"][i] for x in e]) for i in range(2)]
        refused = [mean([x["refused"][i] for x in e]) for i in range(2)]
        eaten = mean([x["eaten_e"] for x in e])
        meat = mean([x["meat_e"] + x["eaten_e"] for x in e])
        dose = mean([x["dose"] for x in e])
        alldose = mean([x["dose"] + x["bite_dose"] for x in e])
        print(
            f"| {name} | {' / '.join(fmt(s, 2) for s in share)} | {fmt(mean([x['made'] for x in e]), 0)} | "
            f"{fmt(mean([x['carcasses_late'] for x in e]), 0)} | {fmt(meals[0], 0)} / {fmt(meals[1], 0)} | "
            f"{fmt(refused[0], 0)} / {fmt(refused[1], 0)} | {fmt(eaten / meat if meat else None)} | "
            f"{fmt(dose / alldose if alldose else None)} |"
        )
    print()
    print("### 判断の目安（Issue #89 で前もって決めたもの）")
    s = ARMS[0][1]
    se, sk = ext[s].values(), ks[s]
    s_avoid = [mean([x["avoid_early"] for x in se]), mean([x["avoid_late"] for x in se])]
    _, s_total = conditions(sk)
    for name, arm in ARMS[1:]:
        e, k = ext[arm].values(), ks[arm]
        avoid = [mean([x["avoid_early"] for x in e]), mean([x["avoid_late"] for x in e])]
        ratio = [a / b if a is not None and b else None for a, b in zip(avoid, s_avoid)]
        learn = any(r is not None and r >= 1.25 for r in ratio)
        p2 = k["P2"] - sk["P2"] >= 2 or k["P2_late"] - sk["P2_late"] >= 2
        _, total = conditions(k)
        present = k["present_late"] / sk["present_late"] if sk["present_late"] else None
        rec = learn and total >= s_total and present is not None and present >= 0.8
        print(
            f"- {name}：避ける割合の比 前半 {fmt(ratio[0])}・後半 {fmt(ratio[1])} → 学習しやすくなった {'はい' if learn else 'いいえ'}"
            f"／P2 {sk['P2']}→{k['P2']}・{sk['P2_late']}→{k['P2_late']} → 良くなった {'はい' if p2 else 'いいえ'}"
            f"／#83 の条件 {s_total}→{total}／後半にいた時間の比 {fmt(present)} → 推す {'はい' if rec else 'いいえ'}"
        )
    print()
    print("### seed ごと（避ける割合 後半・後半 P2・後半の狩る側）")
    for name, arm in ARMS:
        cells = []
        for sd in sorted(vals[arm]):
            v, e = vals[arm][sd], ext[arm][sd]
            cells.append(f"{sd}: {fmt(e['avoid_late'], 2)}・{'P2' if v['mim_late']['P2'] else '-'}・{fmt(v['pred_late'], 0)}")
        print(f"- {name}：" + "　".join(cells))


if __name__ == "__main__":
    main()
