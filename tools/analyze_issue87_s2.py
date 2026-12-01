"""Issue #87 stage 2: worlds with and without wrap (readings fixed in Issue #87, 2026-12-01).

Usage: python tools/analyze_issue87_s2.py NOWRAP_DIR WRAP_DIR

NOWRAP_DIR holds <arm>_<seed>.csv of the standard, U2 and U3 without wrap; WRAP_DIR the same
arms with `_WR`. Each world is shown without and with wrap.
- The Issue #83 criteria, P1/P2/M1 (early 10000..30000 and late 50000..100000) and cycles are
  read as in tools/analyze_issue85_s3.py, against the standard without wrap.
- Founder lineages: mean of `founder_lineages` over 50000..100000 (1000-Tick records).
- Edge band (120 from a wall, 22.6% of 2000 x 2000): density over the area share and kills per
  prey, edge band over interior (as tools/analyze_issue87_s0.py).
- Soil: N per land cell, edge-band cells over interior cells, averaged over the records.
- "Changed": a seed count differing by 3 or more of 8, or a mean ratio outside 0.8..1.25.
"""
import glob
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_s3 import seed_values  # noqa: E402

STD = "DE_H20_M15_K50_RK"
U2 = "DE_H20_M15_K75_RK_UN20_UC5_UO_UD10_UA10_KB60_KN_PT_PL_PS_PG400"
U3 = U2 + "_PR20_CP20_CS20"
WORLDS = [("今の標準", STD, True), ("U2", U2, False), ("U3", U3, False)]
BAND_SHARE = 1 - (2000 - 240) ** 2 / 2000**2
LOW, HIGH = 0.8, 1.25


def ratio(a, b):
    return a / b if a is not None and b else None


def edge_values(rows):
    sel = [r for r in rows if r["tick"] > 0]
    out = {}
    for what in ["plants", "prey", "predators"]:
        e = sum(r[f"wall_{what}_edge"] or 0 for r in sel)
        t = sum(r[f"wall_{what}_total"] or 0 for r in sel)
        out[what] = ratio(ratio(e, t), BAND_SHARE)
    last = rows[-1]
    pe = sum(r["wall_prey_edge"] or 0 for r in sel)
    pt = sum(r["wall_prey_total"] or 0 for r in sel)
    out["kills"] = ratio(ratio(last["wall_kills_edge"], pe), ratio(last["wall_kills_interior"], pt - pe))
    soil = [
        ratio(
            ratio(r["wall_soil_n_edge"], r["wall_cells_edge"]),
            ratio(r["wall_soil_n_interior"], r["wall_cells_interior"]),
        )
        for r in sel
    ]
    out["soil"] = mean(soil)
    late = [r for r in rows if 50000 <= r["tick"] <= 100000 and r["tick"] % 1000 == 0]
    out["lineages"] = mean([r["founder_lineages"] for r in late])
    out["animals_late"] = mean([r["herbivores"] for r in late])
    out["plants_late"] = mean([r["plants"] for r in late])
    out["seam_ok"] = all(v is not None and LOW <= v <= HIGH for v in (out["plants"], out["prey"], out["predators"]))
    return out


def timing(directory, arm):
    path = os.path.join(directory, arm + ".timing")
    if not os.path.exists(path):
        return None
    secs = [float(line.split(",")[2]) for line in open(path) if line.count(",") >= 2]
    return mean(secs)


def counts(vs, c_herb):
    k = {
        "survived": sum(v["survived"] for v in vs.values()),
        "old": sum(1 for v in vs.values() if v["old_share"] is not None and v["old_share"] >= 0.5),
        "ext": sum(v["extinctions"] for v in vs.values()),
        "pred": mean([v["predators"] for v in vs.values()]),
        "herb": mean([v["herbivores"] for v in vs.values()]),
        "herb_ext": sum(v["herb_extinct"] for v in vs.values()),
        "floor": sum(1 for v in vs.values() if v["herb_min"] >= 0.3 * c_herb),
        "pred_late": mean([v["pred_late"] for v in vs.values()]),
        "present_late": mean([v["present_late"] for v in vs.values()]),
    }
    for p in ("P1", "P2", "M1new"):
        k[p] = sum(1 for v in vs.values() if v["mim"][p])
        k[p + "_late"] = sum(1 for v in vs.values() if v["mim_late"][p])
    for key in ("lag_early", "lag_late"):
        k[key] = sum(1 for v in vs.values() if v[key] and v[key][0] >= 1 and v[key][1] >= 0.3)
    return k


def main():
    nowrap_dir, wrap_dir = sys.argv[1], sys.argv[2]
    nowrap, wrap = runs(nowrap_dir), runs(wrap_dir)
    rows = {}
    for name, arm, two in WORLDS:
        rows[(name, False)] = (nowrap[arm], two, timing(nowrap_dir, arm))
        rows[(name, True)] = (wrap[arm + "_WR"], two, timing(wrap_dir, arm + "_WR"))
    vals = {key: {sd: seed_values(r, two) for sd, r in data.items()} for key, (data, two, _) in rows.items()}
    edges = {key: {sd: edge_values(r) for sd, r in data.items()} for key, (data, _, _) in rows.items()}
    cv = vals[("今の標準", False)]
    n = len(cv)
    need = math.ceil(n * 5 / 8)
    c_pred = mean([v["predators"] for v in cv.values()])
    c_herb = mean([v["herbivores"] for v in cv.values()])
    ck = counts(cv, c_herb)
    ks = {key: counts(v, c_herb) for key, v in vals.items()}
    label = {False: "つながない", True: "つなぐ"}

    print("### 技術の条件")
    for (name, w), (data, _, _) in rows.items():
        if not w:
            continue
        ok = sum(e["seam_ok"] for e in edges[(name, w)].values())
        done = sum(1 for r in data.values() if r[-1]["tick"] >= 100000)
        print(f"- {name}・つなぐ：100000 Tick まで動いた {done}/{len(data)}、端の帯の密度の比が 3 つとも 0.8〜1.25 {ok}/{len(data)}")
    print()
    print("### #83 の 6 つの条件（基準：つながない今の標準）")
    print("| 世界 | 1 絶滅期を越えた | 2 前からの系統 | 3 0 になった回数 | 4 捕食者の数 | 5 動物・絶滅・最小 | 6 P1 / P2 / M1 | 満たした数 |")
    print("|" + "---|" * 8)
    for (name, w), k in ks.items():
        is_c = (name, w) == ("今の標準", False)
        c1 = k["survived"] >= need
        c2 = k["old"] >= need
        c3 = k["ext"] < ck["ext"]
        c4 = k["pred"] >= c_pred
        c5 = k["herb_ext"] == 0 and k["herb"] >= 0.7 * c_herb and k["floor"] > ck["floor"] - 2
        c6 = all(k[p] > ck[p] - 2 for p in ("P1", "P2", "M1new"))
        mark = (lambda f: "") if is_c else (lambda f: " " + fmt(f))
        two = rows[(name, w)][1]
        old = "—" if two else f"{k['old']}/{n}{mark(c2)}"
        total = "—" if is_c else f"{sum([c1, c2, c3, c4, c5, c6]) - (0 if not two else int(c2))}/{5 if two else 6}"
        print(
            f"| {name}・{label[w]} | {k['survived']}/{n}{mark(c1)} | {old} | {k['ext']}{mark(c3)} | "
            f"{fmt(k['pred'], 1)}{mark(c4)} | {fmt(k['herb'], 0)}・{k['herb_ext']}/{n}・{k['floor']}/{n}{mark(c5)} | "
            f"{k['P1']} / {k['P2']} / {k['M1new']}{mark(c6)} | {total} |"
        )
    print()
    print("### 後半・周期・系統・端・土・時間")
    print("| 世界 | 後半の捕食者 | 後半にいた時間 | 後半 P1 / P2 / M1 | 周期 前半 / 後半 | 後半の動物 | 後半の植物 | 系統（後半） | 端の密度 植物／獲物／捕食者 | 捕食で死ぬ 端÷内 | 土 端÷内 | 時間（秒） |")
    print("|" + "---|" * 12)
    for (name, w), k in ks.items():
        e = edges[(name, w)].values()
        m = lambda key: mean([x[key] for x in e])  # noqa: E731
        print(
            f"| {name}・{label[w]} | {fmt(k['pred_late'], 1)} | {fmt(k['present_late'])} | "
            f"{k['P1_late']} / {k['P2_late']} / {k['M1new_late']} | {k['lag_early']}/{n} / {k['lag_late']}/{n} | "
            f"{fmt(m('animals_late'), 0)} | {fmt(m('plants_late'), 0)} | {fmt(m('lineages'), 1)} | "
            f"{fmt(m('plants'))}／{fmt(m('prey'))}／{fmt(m('predators'))} | {fmt(m('kills'))} | {fmt(m('soil'))} | "
            f"{fmt(rows[(name, w)][2], 0)} |"
        )
    print()
    print("### つなぐと変わったもの（目安：seed の数の差 3 以上、平均の比 0.8 未満か 1.25 超）")
    for name, _, two in WORLDS:
        a, b = ks[(name, False)], ks[(name, True)]
        ea, eb = edges[(name, False)].values(), edges[(name, True)].values()
        changed = []
        for key, text in [
            ("survived", "絶滅期を越えた seed"),
            ("old", "前からの系統"),
            ("P1", "P1 前半"),
            ("P2", "P2 前半"),
            ("M1new", "M1 前半"),
            ("P1_late", "P1 後半"),
            ("P2_late", "P2 後半"),
            ("M1new_late", "M1 後半"),
            ("lag_early", "周期 前半"),
            ("lag_late", "周期 後半"),
            ("herb_ext", "動物が絶滅した seed"),
        ]:
            if two and key == "old":
                continue
            if abs(b[key] - a[key]) >= 3:
                changed.append(f"{text} {a[key]}→{b[key]}")
        for key, text in [("pred", "捕食者の数 前半"), ("herb", "動物の数 前半"), ("pred_late", "捕食者の数 後半"), ("present_late", "後半にいた時間")]:
            r = ratio(b[key], a[key])
            if r is not None and not LOW <= r <= HIGH:
                changed.append(f"{text} {fmt(a[key], 2)}→{fmt(b[key], 2)}（×{fmt(r)}）")
        for key, text in [("animals_late", "動物の数 後半"), ("plants_late", "植物の数 後半"), ("lineages", "系統")]:
            x, y = mean([v[key] for v in ea]), mean([v[key] for v in eb])
            r = ratio(y, x)
            if r is not None and not LOW <= r <= HIGH:
                changed.append(f"{text} {fmt(x, 1)}→{fmt(y, 1)}（×{fmt(r)}）")
        print(f"- {name}：" + ("、".join(changed) if changed else "目安を超えた変化なし"))
    print()
    print("### seed ごと（後半の捕食者の数・後半 P2・後半の動物の数）")
    for name, _, _ in WORLDS:
        for w in (False, True):
            cells = []
            for sd in sorted(vals[(name, w)]):
                v, e = vals[(name, w)][sd], edges[(name, w)][sd]
                cells.append(f"{sd}: {fmt(v['pred_late'], 0)}・{'P2' if v['mim_late']['P2'] else '-'}・{fmt(e['animals_late'], 0)}")
            print(f"- {name}・{label[w]}：" + "　".join(cells))


if __name__ == "__main__":
    main()
