"""Issue #92 stage 2: the toxic food bonus (plants only, or plants and meat) against the standard
(readings fixed in Issue #92 before the runs).

Usage: python tools/analyze_issue92_s2.py RUN_DIR CONTROL_DIR STD_DIR

RUN_DIR holds the five arms (<arm>_<seed>.csv). CONTROL_DIR holds DE_H20_M15_K50_RK, the base of
the Issue #83 criteria (as in Issues #87 and #89-#91). STD_DIR holds the Issue #91 stage 3 arm
STD1201_FS_HF50_CR1500_CH140 (the same world as STD1202): the columns both have are compared
row by row with S (they must be identical).
- Fixed judgments (each arm against S): (1) the late mean resistance (all animals, types 0
  and 1) at least 0.05 above the standard's, (2) at least as many Issue #83 criteria, (3) the
  avoidance of defended prey at least 0.8 times both early and late, (4) Issue #83 criterion 5
  met, (5) hunters present at least 0.8 times as long late.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402
from analyze_issue87_s2 import counts  # noqa: E402
from analyze_issue89_s2 import compare, extra  # noqa: E402
from analyze_issue91_s0 import sums  # noqa: E402

ARMS = [
    ("S（今の標準）", "STD1202"),
    ("P25（植物だけ・0.25）", "STD1202_TP25_TR50"),
    ("P50（植物だけ・0.5）", "STD1202_TP50_TR50"),
    ("A25（植物と獲物・0.25）", "STD1202_TP25_TM25_TR50"),
    ("A50（植物と獲物・0.5）", "STD1202_TP50_TM50_TR50"),
]
CONTROL = "DE_H20_M15_K50_RK"
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
LATE = 50000


def window(rows, since=0):
    """Counter increases (whole run, or after `since`) for the new readings of one seed."""
    last = rows[-1]
    start = next((r for r in rows if r["tick"] == since), None) if since else None
    g = lambda k: (last.get(k) or 0) - ((start.get(k) or 0) if start else 0)  # noqa: E731
    out = {"ticks": [sum(g(f"why_d{c}_{w}") for w in WHY) for c in range(4)]}
    for key in ("resist", "plant_tox_n", "meat_tox_e"):
        parts = ("t0", "t1") if key == "resist" else ("toxic", "safe")
        out[key] = [[g(f"{key}_d{c}_{p}") for p in parts] for c in range(4)]
    for key in ("tox_bonus_n", "tox_bonus_e", "plant_e", "meat_e", "carcass_e"):
        out[key] = [g(f"{key}_d{c}") for c in range(4)]
    return out


def add(ws):
    """Sum per-seed windows."""
    t = {}
    for w in ws:
        for k, v in w.items():
            if k not in t:
                t[k] = v if not isinstance(v[0], list) else [list(x) for x in v]
                continue
            for c in range(4):
                if isinstance(v[c], list):
                    t[k][c] = [a + b for a, b in zip(t[k][c], v[c])]
                else:
                    t[k][c] += v[c]
    return t


def resistance(t, classes=range(4)):
    ticks = sum(t["ticks"][c] for c in classes)
    total = sum(sum(t["resist"][c]) for c in classes)
    return total / (2 * ticks) if ticks else None


def main():
    run_dir, control_dir, std_dir = sys.argv[1:4]
    found = runs(run_dir)
    print("## 完全一致の確認")
    n, cols, bad = compare(std_dir, run_dir, "STD1201_FS_HF50_CR1500_CH140", "STD1202")
    print(f"- STD1202 と #91 段階 3 の FHCA：{n} 実行・共通 {cols} 列、違い {bad}")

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
    whole = {arm: add([window(r) for r in found[arm].values()]) for _, arm in ARMS}
    late = {arm: add([window(r, LATE) for r in found[arm].values()]) for _, arm in ARMS}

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

    def toxic_share(found_arm, since):
        v = []
        for rows in found_arm.values():
            rs = [r for r in rows if r["tick"] >= since and r["herbivores"]]
            if rs:
                v.append(mean([(r.get("toxic_animals") or 0) / r["herbivores"] for r in rs]))
        return mean(v)

    print()
    print("### 耐性と、毒のある食べ物（8 seed の合計）")
    print("| 腕 | 100000 Tick まで | 平均耐性 全期間 / 後半（全動物） | 後半の平均耐性 0.3 未満 / 0.3 以上 | 植物から食べた N のうち毒あり（0.3 未満） 全期間 / 後半 | 獲物から得た E のうち毒入り（0.3 以上） | 上乗せで得た N / 植物と獲物から得た N の割合 | 上乗せで得た E / 得た E 全体 | 有毒な動物の割合 前半 / 後半 |")
    print("|---|---|---|---|---|---|---|---|---|")
    for name, arm in ARMS:
        w, l = whole[arm], late[arm]
        p_tox = lambda t: t["plant_tox_n"][0][0] / sum(t["plant_tox_n"][0]) if sum(t["plant_tox_n"][0]) else None  # noqa: E731
        m_tox_num = sum(w["meat_tox_e"][c][0] for c in (1, 2, 3))
        m_tox_den = sum(sum(w["meat_tox_e"][c]) for c in (1, 2, 3))
        bonus_n = sum(w["tox_bonus_n"])
        eaten_n = sum(sum(w["plant_tox_n"][c]) for c in range(4))
        bonus_e = sum(w["tox_bonus_e"])
        gained_e = sum(sum(w[k]) for k in ("plant_e", "meat_e", "carcass_e"))
        print(
            f"| {name} | {done[arm]}/{len(found[arm])} | {fmt(resistance(w), 3)} / {fmt(resistance(l), 3)} | "
            f"{fmt(resistance(l, (0,)), 3)} / {fmt(resistance(l, (1, 2, 3)), 3)} | "
            f"{fmt(p_tox(w), 3)} / {fmt(p_tox(l), 3)} | {fmt(m_tox_num / m_tox_den if m_tox_den else None, 3)} | "
            f"{bonus_n:,.0f} / {fmt(bonus_n / eaten_n if eaten_n else None, 3)} | "
            f"{bonus_e:,.0f} / {fmt(bonus_e / gained_e if gained_e else None, 3)} | "
            f"{fmt(toxic_share(found[arm], 10000), 3)} / {fmt(toxic_share(found[arm], LATE), 3)} |"
        )

    print()
    print("### 学習・#83 の条件・生態")
    print("| 腕 | 避ける割合 前半 / 後半 | 同 その他の無毒 | P2 前半 / 後半 | #83 の条件 | 1 / 2 / 3 / 4 / 5 / 6 | 狩る側 前半 / 後半 | 後半にいた時間 | 0 になった回数 | 後半の動物 / 植物 | r2（後半） |")
    print("|" + "---|" * 11)
    for name, arm in ARMS:
        e, k = list(ext[arm].values()), ks[arm]
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        c, tot = conditions(k)
        print(
            f"| {name} | {fmt(m('avoid_early'), 3)} / {fmt(m('avoid_late'), 3)} | "
            f"{fmt(m('avoid_other_early'), 3)} / {fmt(m('avoid_other_late'), 3)} | {k['P2']} / {k['P2_late']} | "
            f"{tot}/6 | {' / '.join('○' if x else '×' for x in c)} | {fmt(k['pred'], 1)} / {fmt(k['pred_late'], 1)} | "
            f"{fmt(k['present_late'])} | {k['ext']} | {fmt(m('animals_late'), 0)} / {fmt(m('plants_late'), 0)} | "
            f"{fmt(m('r2_late'), 3)} |"
        )

    print()
    print("### 判断の目安（Issue #92 で前もって決めたもの、S と比べる）")
    s = "STD1202"
    se, sk = list(ext[s].values()), ks[s]
    s_avoid = [mean([x["avoid_early"] for x in se]), mean([x["avoid_late"] for x in se])]
    s_res = resistance(late[s])
    _, s_total = conditions(sk)
    picks = []
    for name, arm in ARMS[1:]:
        e, k = list(ext[arm].values()), ks[arm]
        avoid = [mean([x["avoid_early"] for x in e]), mean([x["avoid_late"] for x in e])]
        ratio = [a / b if a is not None and b else None for a, b in zip(avoid, s_avoid)]
        c, tot = conditions(k)
        present = k["present_late"] / sk["present_late"] if sk["present_late"] else None
        res = resistance(late[arm])
        ok = [
            res is not None and s_res is not None and res - s_res >= 0.05,
            tot >= s_total,
            all(r is not None and r >= 0.8 for r in ratio),
            c[4],
            present is not None and present >= 0.8,
        ]
        print(
            f"- {name}：後半の平均耐性 {fmt(s_res, 3)}→{fmt(res, 3)} → {'○' if ok[0] else '×'}"
            f"／#83 の条件 {s_total}→{tot} → {'○' if ok[1] else '×'}"
            f"／避ける割合の比 前半 {fmt(ratio[0])}・後半 {fmt(ratio[1])} → {'○' if ok[2] else '×'}"
            f"／草食（条件 5） → {'○' if ok[3] else '×'}"
            f"／後半にいた時間の比 {fmt(present)} → {'○' if ok[4] else '×'}"
            f" → 推す {'はい' if all(ok) else 'いいえ'}（参考：P2 {sk['P2']}→{k['P2']}・{sk['P2_late']}→{k['P2_late']}）"
        )
        if all(ok):
            picks.append((tot, ratio[1] or 0, name))
    if picks:
        print(f"- 推せる腕のうち選ぶもの：{max(picks)[2]}")

    print()
    print("### 平均耐性の移り変わり（全動物、8 seed の合計から）")
    ticks = [10000, 20000, 30000, 50000, 70000, 100000]
    print("| 腕 | " + " | ".join(f"〜{t // 1000}k" for t in ticks) + " |")
    print("|---|" + "---:|" * len(ticks))
    for name, arm in ARMS:
        cells = []
        prev = 0
        for tk in ticks:
            ws = []
            for rows in found[arm].values():
                a = next(r for r in rows if r["tick"] == tk)
                b = next((r for r in rows if r["tick"] == prev), None) if prev else None
                tick_sum = sum((a.get(f"why_d{c}_{w}") or 0) - ((b.get(f"why_d{c}_{w}") or 0) if b else 0) for c in range(4) for w in WHY)
                res_sum = sum((a.get(f"resist_d{c}_{p}") or 0) - ((b.get(f"resist_d{c}_{p}") or 0) if b else 0) for c in range(4) for p in ("t0", "t1"))
                ws.append((tick_sum, res_sum))
            ts, rs = sum(x[0] for x in ws), sum(x[1] for x in ws)
            cells.append(fmt(rs / (2 * ts), 3) if ts else "—")
            prev = tk
        print(f"| {name} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
