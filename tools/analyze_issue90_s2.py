"""Issue #90 stage 2: the standard against hunt-first from diet 0.5 and 0.7 (readings fixed in
Issue #90 before the runs).

Usage: python tools/analyze_issue90_s2.py RUN_DIR CONTROL_DIR STAGE0_DIR

RUN_DIR holds STD1201, STD1201_HF50 and STD1201_HF70 (<arm>_<seed>.csv). CONTROL_DIR holds the
previous standard without wrap (DE_H20_M15_K50_RK), the base of the Issue #83 criteria as in
Issues #87 and #89. STAGE0_DIR holds STD1201 from the stage 0 build: the columns both have are
compared row by row (they must be identical).
- Meat share: energy kept from live prey over that from plants and prey, for diet 0.5 and
  above (classes 2 and 3) and for 0.7 and above, summed over the 8 seeds.
- Fixed judgments: an arm is recommended when (1) the meat share of 0.5 and above (whole run)
  is at least 1.25 times the standard's, (2) it meets at least as many Issue #83 criteria,
  (3) hunters are present at least 0.8 times as long late, and (4) the avoidance of defended
  prey is at least 0.8 times the standard's both early and late.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402
from analyze_issue89_s2 import compare, extra  # noqa: E402

ARMS = [("S（今の標準）", "STD1201"), ("H50", "STD1201_HF50"), ("H70", "STD1201_HF70")]
CONTROL = "DE_H20_M15_K50_RK"
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
LATE = 50000


def at(rows, tick):
    return next((r for r in rows if r["tick"] == tick), None)


def diet(rows, since=0):
    """Sums over the window (whole run, or after `since`) by diet class."""
    last, start = rows[-1], at(rows, since) if since else None
    g = lambda k: (last.get(k) or 0) - ((start.get(k) or 0) if start else 0)  # noqa: E731
    out = {}
    for c in range(4):
        out[f"plant_e{c}"] = g(f"plant_e_d{c}")
        out[f"meat_e{c}"] = g(f"meat_e_d{c}")
        out[f"ticks{c}"] = sum(g(f"why_d{c}_{w}") for w in WHY)
        out[f"to_plant{c}"] = sum(g(f"why_plant_d{c}_{w}") for w in WHY)
        for w in WHY:
            out[f"{w}{c}"] = g(f"why_d{c}_{w}")
    return out


def total(per_seed, key, classes):
    return sum(v[f"{key}{c}"] for v in per_seed for c in classes)


def share(per_seed, classes):
    meat = total(per_seed, "meat_e", classes)
    all_e = meat + total(per_seed, "plant_e", classes)
    return meat / all_e if all_e > 0 else None


def main():
    run_dir, control_dir, stage0_dir = sys.argv[1:4]
    found = runs(run_dir)
    print("## 完全一致の確認")
    n, cols, bad = compare(stage0_dir, run_dir, "STD1201", "STD1201")
    print(f"- S（段階 0 のビルド）と S（段階 1 のビルド）：{n} 実行・共通 {cols} 列、違い {bad}")

    control = runs(control_dir)[CONTROL]
    cv = {sd: seed_values(r, True) for sd, r in control.items()}
    c_herb = mean([v["herbivores"] for v in cv.values()])
    c_pred = mean([v["predators"] for v in cv.values()])
    ck = counts(cv, c_herb)
    nseed = len(cv)
    need = math.ceil(nseed * 5 / 8)
    vals = {arm: {sd: seed_values(r, False) for sd, r in found[arm].items()} for _, arm in ARMS}
    ext = {arm: {sd: extra(r) for sd, r in found[arm].items()} for _, arm in ARMS}
    ks = {arm: counts(vals[arm], c_herb) for _, arm in ARMS}
    done = {arm: sum(1 for r in found[arm].values() if r[-1]["tick"] >= 100000) for _, arm in ARMS}
    whole = {arm: [diet(r) for r in found[arm].values()] for _, arm in ARMS}
    late = {arm: [diet(r, LATE) for r in found[arm].values()] for _, arm in ARMS}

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
    print("### 食性の高い動物の食べ方（8 seed の合計）")
    print("| 腕 | 100000 Tick まで | 肉の割合 0.5 以上 全期間 / 後半 | 肉の割合 0.7 以上 全期間 / 後半 | 植物へ向かった 0.5 以上 全期間 / 後半 | 0.5〜0.7 の動物の Tick 全期間 / 後半 | 0.7 以上の動物の Tick 全期間 / 後半 |")
    print("|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        w, l = whole[arm], late[arm]
        plant = lambda v: total(v, "to_plant", (2, 3)) / max(total(v, "ticks", (2, 3)), 1)  # noqa: E731
        print(
            f"| {name} | {done[arm]}/{len(found[arm])} | {fmt(share(w, (2, 3)), 3)} / {fmt(share(l, (2, 3)), 3)} | "
            f"{fmt(share(w, (3,)), 3)} / {fmt(share(l, (3,)), 3)} | {fmt(plant(w), 3)} / {fmt(plant(l), 3)} | "
            f"{total(w, 'ticks', (2,)):,.0f} / {total(l, 'ticks', (2,)):,.0f} | "
            f"{total(w, 'ticks', (3,)):,.0f} / {total(l, 'ticks', (3,)):,.0f} |"
        )
    print()
    print("### 0.5 以上の動物の Tick の内訳（全期間、8 seed の合計）")
    print("| 腕 | 満腹 | 逃げ | 狩った | 獲物が見えない | 色ですべて避けた | 草が得 | 植物へ向かった |")
    print("|---|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        w = whole[arm]
        n = max(total(w, "ticks", (2, 3)), 1)
        cells = [fmt(total(w, k, (2, 3)) / n, 3) for k in ("full", "flee", "hunt", "noprey", "refused", "graze")]
        print(f"| {name} | " + " | ".join(cells) + f" | {fmt(total(w, 'to_plant', (2, 3)) / n, 3)} |")

    print()
    print("### 学習と擬態の指標")
    print("| 腕 | 避ける割合 前半 / 後半（守られた） | 同 その他の無毒 | 害を知っている割合 前半 / 後半 | P1 / P2 / M1 前半 | P1 / P2 / M1 後半 |")
    print("|---|---|---|---|---|---|")
    for name, arm in ARMS:
        e, k = ext[arm].values(), ks[arm]
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        print(
            f"| {name} | {fmt(m('avoid_early'), 3)} / {fmt(m('avoid_late'), 3)} | "
            f"{fmt(m('avoid_other_early'), 3)} / {fmt(m('avoid_other_late'), 3)} | "
            f"{fmt(m('harm_early'), 3)} / {fmt(m('harm_late'), 3)} | "
            f"{k['P1']} / {k['P2']} / {k['M1new']} | {k['P1_late']} / {k['P2_late']} / {k['M1new_late']} |"
        )
    print()
    print("### 狩る側・#83 の条件・生態")
    print("| 腕 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 狩る側 前半 / 後半 | 後半にいた時間 | 0 になった回数 | 周期 前半 / 後半 | 後半の動物 | 後半の植物 | 系統（後半） | 色と毒（後半 r2） | 死に方 捕食 / 寿命 / そのほか |")
    print("|" + "---|" * 12)
    for name, arm in ARMS:
        k, e = ks[arm], list(ext[arm].values())
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        c, tot = conditions(k)
        marks = " / ".join("○" if x else "×" for x in c)
        deaths = [mean([x["death_share"][i] for x in e]) for i in range(3)]
        print(
            f"| {name} | {tot}/6 | {marks} | {fmt(k['pred'], 1)} / {fmt(k['pred_late'], 1)} | {fmt(k['present_late'])} | "
            f"{k['ext']} | {k['lag_early']}/{nseed} / {k['lag_late']}/{nseed} | {fmt(m('animals_late'), 0)} | "
            f"{fmt(m('plants_late'), 0)} | {fmt(m('lineages_late'), 1)} | {fmt(m('r2_late'), 3)} | "
            f"{' / '.join(fmt(d, 2) for d in deaths)} |"
        )

    print()
    print("### 判断の目安（Issue #90 で前もって決めたもの）")
    s = ARMS[0][1]
    se, sk = list(ext[s].values()), ks[s]
    s_avoid = [mean([x["avoid_early"] for x in se]), mean([x["avoid_late"] for x in se])]
    s_share = share(whole[s], (2, 3))
    _, s_total = conditions(sk)
    picks = []
    for name, arm in ARMS[1:]:
        e, k = list(ext[arm].values()), ks[arm]
        avoid = [mean([x["avoid_early"] for x in e]), mean([x["avoid_late"] for x in e])]
        ratio = [a / b if a is not None and b else None for a, b in zip(avoid, s_avoid)]
        meat = share(whole[arm], (2, 3))
        meat_ratio = meat / s_share if meat is not None and s_share else None
        _, tot = conditions(k)
        present = k["present_late"] / sk["present_late"] if sk["present_late"] else None
        ok = [
            meat_ratio is not None and meat_ratio >= 1.25,
            tot >= s_total,
            present is not None and present >= 0.8,
            all(r is not None and r >= 0.8 for r in ratio),
        ]
        learn = any(r is not None and r >= 1.25 for r in ratio)
        p2 = k["P2"] - sk["P2"] >= 2 or k["P2_late"] - sk["P2_late"] >= 2
        print(
            f"- {name}：肉の割合の比 {fmt(meat_ratio)} → {'○' if ok[0] else '×'}"
            f"／#83 の条件 {s_total}→{tot} → {'○' if ok[1] else '×'}"
            f"／後半にいた時間の比 {fmt(present)} → {'○' if ok[2] else '×'}"
            f"／避ける割合の比 前半 {fmt(ratio[0])}・後半 {fmt(ratio[1])} → {'○' if ok[3] else '×'}"
            f" → 推す {'はい' if all(ok) else 'いいえ'}"
            f"（参考：学習しやすくなった {'はい' if learn else 'いいえ'}、P2 {sk['P2']}→{k['P2']}・"
            f"{sk['P2_late']}→{k['P2_late']} → 良くなった {'はい' if p2 else 'いいえ'}）"
        )
        if all(ok):
            picks.append((tot, ratio[1] or 0, name))
    if picks:
        print(f"- 推せる腕のうち選ぶもの：{max(picks)[2]}")

    print()
    print("### 食性の高い動物の数の移り変わり（8 seed の平均、その Tick の数）")
    ticks = [5000, 10000, 20000, 30000, 40000, 50000, 70000, 100000]
    print("| 腕 | 食性 | " + " | ".join(f"{t // 1000}k" for t in ticks) + " |")
    print("|---|---|" + "---:|" * len(ticks))
    for name, arm in ARMS:
        for label, low in (("0.3 以上", 3), ("0.5 以上", 5), ("0.7 以上", 7), ("全部", 0)):
            cells = []
            for t in ticks:
                v = [sum(at(r, t)[f"herbivore_diet_hist{b}"] for b in range(low, 10)) for r in found[arm].values()]
                cells.append(fmt(mean(v), 1))
            print(f"| {name} | {label} | " + " | ".join(cells) + " |")

    print()
    print("### seed ごと（避ける割合 後半・後半 P2・後半の狩る側・0.5 以上の肉の割合 全期間）")
    for name, arm in ARMS:
        cells = []
        for sd in sorted(vals[arm]):
            v, e = vals[arm][sd], ext[arm][sd]
            d = diet(found[arm][sd])
            meat = share([d], (2, 3))
            cells.append(
                f"{sd}: {fmt(e['avoid_late'], 2)}・{'P2' if v['mim_late']['P2'] else '-'}・"
                f"{fmt(v['pred_late'], 0)}・{fmt(meat, 2)}"
            )
        print(f"- {name}：" + "　".join(cells))


if __name__ == "__main__":
    main()
