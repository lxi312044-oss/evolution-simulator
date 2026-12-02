"""Issue #91 stage 3: hunters move faster while chasing (CH140), alone and with fear-only-stronger
(and hunt-first with carcasses), against the standard (readings fixed in Issue #91 before the
runs).

Usage: python tools/analyze_issue91_s3.py RUN_DIR CONTROL_DIR STAGE2_DIR

RUN_DIR holds the six arms (<arm>_<seed>.csv). CONTROL_DIR holds DE_H20_M15_K50_RK, the base of
the Issue #83 criteria (as in Issues #87, #89 and #90). STAGE2_DIR holds S, F and FHC from
Issue #91 stage 2: the columns both have are compared row by row (they must be identical).
- Fixed judgments for A, FA and FHCA (against S): (1) hunters present at least 1.25 times as
  long late, (2) at least as many Issue #83 criteria, (3) the avoidance of defended prey at
  least 0.8 times both early and late, (4) Issue #83 criterion 5 met, (5) FHCA only: the meat
  share of diet 0.5 and above (whole run) at least 1.25 times the standard's.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402
from analyze_issue89_s2 import compare, extra  # noqa: E402
from analyze_issue90_s3 import diet, share, total  # noqa: E402
from analyze_issue91_s0 import sums  # noqa: E402

ARMS = [
    ("S（今の標準）", "STD1201"),
    ("A（追跡中は速く）", "STD1201_CH140"),
    ("F（強い相手だけ怖がる）", "STD1201_FS"),
    ("FA（F＋A）", "STD1201_FS_CH140"),
    ("FHC（F＋H50＋死骸）", "STD1201_FS_HF50_CR1500"),
    ("FHCA（FHC＋A）", "STD1201_FS_HF50_CR1500_CH140"),
]
JUDGED = {"STD1201_CH140", "STD1201_FS_CH140", "STD1201_FS_HF50_CR1500_CH140"}
MEAT_RULE = {"STD1201_FS_HF50_CR1500_CH140"}
CONTROL = "DE_H20_M15_K50_RK"
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
LATE = 50000


def main():
    run_dir, control_dir, stage2_dir = sys.argv[1:4]
    found = runs(run_dir)
    print("## 完全一致の確認")
    for arm in ("STD1201", "STD1201_FS", "STD1201_FS_HF50_CR1500"):
        n, cols, bad = compare(stage2_dir, run_dir, arm, arm)
        print(f"- {arm} と段階 2：{n} 実行・共通 {cols} 列、違い {bad}")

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
    s_all = {arm: sums(found[arm]) for _, arm in ARMS}
    s_late = {arm: sums(found[arm], LATE) for _, arm in ARMS}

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

    def hunters(t, key, classes=(1, 2, 3)):
        return sum(t.get(f"{key}_d{c}", 0) for c in classes)

    print()
    print("### 狩る側（0.3 以上）の時間の使い方と狩り（8 seed の合計、全期間 / 後半）")
    print("| 腕 | 100000 Tick まで | 逃げた Tick の割合 | うち自分より低い相手から | 狩りの成功率 | 追いつける見込みがあった追跡 | 見失って終わった追跡 | 追跡中に逃げた Tick（追い始め 1 回あたり） |")
    print("|---|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        cells = []
        for t in (s_all[arm], s_late[arm]):
            ticks = sum(t.get(f"why_d{c}_{w}", 0) for c in (1, 2, 3) for w in WHY)
            flee = sum(t.get(f"why_d{c}_flee", 0) for c in (1, 2, 3))
            weaker = sum(t.get(f"flee_d{c}_weaker", 0) for c in (1, 2, 3))
            chase, kill = hunters(t, "chase"), hunters(t, "kill")
            catch = hunters(t, "chase_catch")
            lost = sum(t.get(f"chase_end_d{c}_lost", 0) for c in (1, 2, 3))
            fled = hunters(t, "chase_fled")
            cells.append(
                (
                    fmt(flee / ticks, 3) if ticks else "—",
                    fmt(weaker / flee, 3) if flee else "—",
                    fmt(kill / chase, 3) if chase else "—",
                    fmt(catch / chase, 3) if chase else "—",
                    fmt(lost / chase, 3) if chase else "—",
                    fmt(fled / chase, 2) if chase else "—",
                )
            )
        row = " | ".join(f"{a} / {b}" for a, b in zip(*cells))
        print(f"| {name} | {done[arm]}/{len(found[arm])} | {row} |")

    print()
    print("### 狩る側（0.3 以上）の死に方と産んだ数（全期間）")
    print("| 腕 | 死に方 捕食 / 寿命 / 飢え・毒 | 1000 Tick あたり産んだ数（0.3〜0.5 / 0.5 以上） | 1 Tick あたりの食べ物（0.3〜0.5 / 0.5 以上） | 0.5 以上の肉の割合 全期間 |")
    print("|---|---|---|---|---|")
    for name, arm in ARMS:
        t = s_all[arm]
        deaths = [sum(t.get(f"death_d{c}_{k}", 0) for c in (1, 2, 3)) for k in ("pred", "age", "other")]
        dt = sum(deaths)
        ticks = [sum(t.get(f"why_d{c}_{w}", 0) for w in WHY) for c in range(4)]
        births = [sum(t.get(f"birth_d{p}_to_d{c}", 0) for c in range(4)) for p in range(4)]
        food = [sum(t.get(f"{k}_d{c}", 0) for k in ("plant_e", "meat_e", "carcass_e")) for c in range(4)]
        b1 = 1000 * births[1] / ticks[1] if ticks[1] else None
        b2 = 1000 * (births[2] + births[3]) / (ticks[2] + ticks[3]) if ticks[2] + ticks[3] else None
        f1 = food[1] / ticks[1] if ticks[1] else None
        f2 = (food[2] + food[3]) / (ticks[2] + ticks[3]) if ticks[2] + ticks[3] else None
        print(
            f"| {name} | {' / '.join(fmt(d / dt, 2) if dt else '—' for d in deaths)} | {fmt(b1, 2)} / {fmt(b2, 2)} | "
            f"{fmt(f1, 3)} / {fmt(f2, 3)} | {fmt(share(whole[arm], (2, 3)), 3)} |"
        )

    print()
    print("### 誰が誰を殺したか（全期間、8 seed の合計）")
    print("| 腕 | 殺した数 | 殺された側が 0.3 以上（狩る側どうし） | 0.3 以上の狩る側が殺された数 | うち自分より食性の低い相手に | 0.3 以上が殺した獲物のうち 0.3 未満 |")
    print("|---|---:|---:|---:|---:|---:|")
    for name, arm in ARMS:
        t = s_all[arm]
        km = [[t.get(f"kill_d{a}_to_d{b}", 0) for b in range(4)] for a in range(4)]
        kills = sum(map(sum, km))
        hunter_victims = sum(km[a][b] for a in range(4) for b in (1, 2, 3))
        by_lower = sum(km[a][b] for b in (1, 2, 3) for a in range(b))
        by_hunters = sum(km[a][b] for a in (1, 2, 3) for b in range(4))
        herb_by_hunters = sum(km[a][0] for a in (1, 2, 3))
        print(
            f"| {name} | {kills:,.0f} | {fmt(hunter_victims / kills, 3) if kills else '—'} | {hunter_victims:,.0f} | "
            f"{fmt(by_lower / hunter_victims, 3) if hunter_victims else '—'} | "
            f"{fmt(herb_by_hunters / by_hunters, 3) if by_hunters else '—'} |"
        )

    print()
    print("### 学習・#83 の条件・生態")
    print("| 腕 | 避ける割合 前半 / 後半 | 同 その他の無毒 | P2 前半 / 後半 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 狩る側 前半 / 後半 | 後半にいた時間 | 0 になった回数 | 後半の動物 / 植物 | 系統（後半） | r2（後半） |")
    print("|" + "---|" * 12)
    for name, arm in ARMS:
        e, k = list(ext[arm].values()), ks[arm]
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        c, tot = conditions(k)
        print(
            f"| {name} | {fmt(m('avoid_early'), 3)} / {fmt(m('avoid_late'), 3)} | "
            f"{fmt(m('avoid_other_early'), 3)} / {fmt(m('avoid_other_late'), 3)} | {k['P2']} / {k['P2_late']} | "
            f"{tot}/6 | {' / '.join('○' if x else '×' for x in c)} | {fmt(k['pred'], 1)} / {fmt(k['pred_late'], 1)} | "
            f"{fmt(k['present_late'])} | {k['ext']} | {fmt(m('animals_late'), 0)} / {fmt(m('plants_late'), 0)} | "
            f"{fmt(m('lineages_late'), 1)} | {fmt(m('r2_late'), 3)} |"
        )

    print()
    print("### 狩る側（0.3 以上）の数の移り変わり（8 seed の平均）")
    ticks = [10000, 20000, 30000, 40000, 50000, 70000, 100000]
    print("| 腕 | " + " | ".join(f"{t // 1000}k" for t in ticks) + " |")
    print("|---|" + "---:|" * len(ticks))
    for name, arm in ARMS:
        cells = []
        for tk in ticks:
            v = [
                sum(next(r for r in rows if r["tick"] == tk)[f"herbivore_diet_hist{b}"] for b in range(3, 10))
                for rows in found[arm].values()
            ]
            cells.append(fmt(mean(v), 1))
        print(f"| {name} | " + " | ".join(cells) + " |")

    print()
    print("### 判断の目安（Issue #91 段階 3 で前もって決めたもの、S と比べる）")
    s = "STD1201"
    se, sk = list(ext[s].values()), ks[s]
    s_avoid = [mean([x["avoid_early"] for x in se]), mean([x["avoid_late"] for x in se])]
    s_share = share(whole[s], (2, 3))
    _, s_total = conditions(sk)
    picks = []
    for name, arm in ARMS:
        if arm == s:
            continue
        e, k = list(ext[arm].values()), ks[arm]
        avoid = [mean([x["avoid_early"] for x in e]), mean([x["avoid_late"] for x in e])]
        ratio = [a / b if a is not None and b else None for a, b in zip(avoid, s_avoid)]
        c, tot = conditions(k)
        present = k["present_late"] / sk["present_late"] if sk["present_late"] else None
        meat = share(whole[arm], (2, 3))
        meat_ratio = meat / s_share if meat is not None and s_share else None
        ok = [
            present is not None and present >= 1.25,
            tot >= s_total,
            all(r is not None and r >= 0.8 for r in ratio),
            c[4],
        ]
        if arm in MEAT_RULE:
            ok.append(meat_ratio is not None and meat_ratio >= 1.25)
        learn = any(r is not None and r >= 1.25 for r in ratio)
        tag = "" if arm in JUDGED else "（参考）"
        print(
            f"- {name}{tag}：後半にいた時間の比 {fmt(present)} → {'○' if ok[0] else '×'}"
            f"／#83 の条件 {s_total}→{tot} → {'○' if ok[1] else '×'}"
            f"／避ける割合の比 前半 {fmt(ratio[0])}・後半 {fmt(ratio[1])} → {'○' if ok[2] else '×'}"
            f"／草食（条件 5） → {'○' if ok[3] else '×'}"
            + (f"／肉の割合の比 {fmt(meat_ratio)} → {'○' if ok[4] else '×'}" if arm in MEAT_RULE else "")
            + (f" → 推す {'はい' if all(ok) else 'いいえ'}" if arm in JUDGED else "")
            + f"（参考：学習しやすくなった {'はい' if learn else 'いいえ'}、P2 {sk['P2']}→{k['P2']}・{sk['P2_late']}→{k['P2_late']}）"
        )
        if arm in JUDGED and all(ok):
            picks.append((tot, ratio[1] or 0, name))
    if picks:
        print(f"- 推せる腕のうち選ぶもの：{max(picks)[2]}")

    print()
    print("### seed ごと（後半の狩る側・後半の避ける割合・後半 P2）")
    for name, arm in ARMS:
        cells = []
        for sd in sorted(vals[arm]):
            v, e = vals[arm][sd], ext[arm][sd]
            cells.append(f"{sd}: {fmt(v['pred_late'], 0)}・{fmt(e['avoid_late'], 2)}・{'P2' if v['mim_late']['P2'] else '-'}")
        print(f"- {name}：" + "　".join(cells))


if __name__ == "__main__":
    main()
