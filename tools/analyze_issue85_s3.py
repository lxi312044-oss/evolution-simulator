"""Issue #85 stage 3: the one-body candidates against the current standard (readings fixed in
Issue #85, 2026-12-01). Usage:
python tools/analyze_issue85_s3.py DIR CONTROL NAME=ARM ...
CONTROL is the two-body standard (predators = carnivores); the others are one-body worlds
(predators = hunters, diet value 0.3 or above). The Issue #83 criteria are read as in
tools/analyze_issue83_fix.py with predators in place of carnivores; criterion 2 uses hunter
lineages (the control's value is the one recorded in Issue #83). Criterion 6 uses the Issue #76
ruler from the mim_* columns (tools/analyze_issue85_e1.py) in 10000..30000.
Item 4: best-lag correlation of prey and predator counts (500-Tick records, lag 0..20); a
cycle when the best lag is at least 1 record and the correlation at least 0.3.
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue76 as a76  # noqa: E402
import analyze_issue85_e1 as e1  # noqa: E402
from analyze_issue78 import fmt, mean, runs  # noqa: E402
from analyze_issue85_1b import best_lag  # noqa: E402

W0, W1 = 10000, 30000
CONTROL_OLD_LINEAGE = "1/8（#83 の記録）"


def crash(rows):
    peak = max(r["herbivores"] for r in rows if r["tick"] <= 6000)
    low = [r["tick"] for r in rows if 3000 <= r["tick"] <= 12000 and r["herbivores"] < 0.1 * peak]
    return (low[0], low[-1]) if low else None


def levels(r):
    prey = sum(r[f"herbivore_diet_hist{b}"] or 0 for b in range(0, 3))
    hunters = sum(r[f"herbivore_diet_hist{b}"] or 0 for b in range(3, 10))
    return prey, hunters


def seed_values(rows, two_body):
    pred = (lambda r: r["carnivores"]) if two_body else (lambda r: r["mim_predators"])
    out = {}
    c = crash(rows)
    out["crash"] = c
    start, end = c if c else (3000, 12000)
    after = end + 1000
    span = [r for r in rows if start <= r["tick"] <= after]
    out["survived"] = bool(span) and min(pred(r) for r in span) > 0
    row = next((r for r in rows if r["tick"] == after), None)
    out["old_share"] = None
    if not two_body and row is not None and pred(row) > 0 and "hunter_lineage_k0" in row:
        cut = int(start // 1000)
        total = sum(row[f"hunter_lineage_k{b}"] for b in range(31))
        if total > 0:
            out["old_share"] = sum(row[f"hunter_lineage_k{b}"] for b in range(cut)) / total
    w = [pred(r) for r in rows if W0 <= r["tick"] <= W1]
    out["extinctions"] = sum(1 for a, b in zip(w, w[1:]) if a > 0 and b == 0)
    pts = [r for r in rows if W0 <= r["tick"] <= W1 and r["tick"] % 1000 == 0]
    out["predators"] = mean([pred(r) for r in pts])
    out["herbivores"] = mean([r["herbivores"] for r in pts])
    out["herb_extinct"] = any(r["herbivores"] == 0 for r in rows)
    out["herb_min"] = min(r["herbivores"] for r in rows if W0 <= r["tick"] <= W1)
    out["complete"] = rows[-1]["tick"] >= W1
    out["mim"] = a76.judge(e1.summary(rows, W0, W1), None)
    out["mim_late"] = a76.judge(e1.summary(rows, 50000, 100000), None)
    late = [r for r in rows if 50000 <= r["tick"] <= 100000 and r["tick"] % 1000 == 0]
    out["pred_late"] = mean([pred(r) for r in late])
    out["present_late"] = mean([1.0 if pred(r) > 0 else 0.0 for r in late])
    for name, (a, b) in {"early": (W0, W1), "late": (50000, 100000)}.items():
        ws = [r for r in rows if a <= r["tick"] <= b]
        if two_body:
            prey = [r["herbivores"] for r in ws]
            hunt = [r["carnivores"] for r in ws]
        else:
            prey = [levels(r)[0] for r in ws]
            hunt = [levels(r)[1] for r in ws]
        out[f"lag_{name}"] = best_lag(prey, hunt)
    return out


def main():
    directory, control = sys.argv[1], sys.argv[2]
    found = runs(directory)
    arms = [("今の標準", control)] + [tuple(a.split("=", 1)) for a in sys.argv[3:]]
    vals = {arm: {sd: seed_values(rows, arm == control) for sd, rows in found[arm].items()} for _, arm in arms}
    cv = vals[control]
    n = len(cv)
    need = math.ceil(n * 5 / 8)
    c_pred = mean([v["predators"] for v in cv.values()])
    c_herb = mean([v["herbivores"] for v in cv.values()])

    def counts(vs):
        k = {
            "survived": sum(v["survived"] for v in vs.values()),
            "old": sum(1 for v in vs.values() if v["old_share"] is not None and v["old_share"] >= 0.5),
            "ext": sum(v["extinctions"] for v in vs.values()),
            "pred": mean([v["predators"] for v in vs.values()]),
            "herb": mean([v["herbivores"] for v in vs.values()]),
            "herb_ext": sum(v["herb_extinct"] for v in vs.values()),
            "floor": sum(1 for v in vs.values() if v["herb_min"] >= 0.3 * c_herb),
        }
        for p in ("P1", "P2", "M1new"):
            k[p] = sum(1 for v in vs.values() if v["mim"][p])
            k[p + "_late"] = sum(1 for v in vs.values() if v["mim_late"][p])
        return k

    ck = counts(cv)
    print("### #83 の 6 つの条件（読み替え、10000〜30000 Tick と最初の絶滅期）")
    print("| 条件 | 1 捕食者が絶滅期を越えた seed | 2 前からの系統が半分以上 | 3 捕食者が 0 になった回数 | 4 捕食者の数 | 5 動物の数・絶滅・最小 | 6 P1 / P2 / M1（新） | 満たした数 |")
    print("|" + "---|" * 8)
    for name, arm in arms:
        k = counts(vals[arm])
        is_c = arm == control
        c1 = k["survived"] >= need
        c2 = k["old"] >= need
        c3 = k["ext"] < ck["ext"]
        c4 = k["pred"] >= c_pred
        c5 = k["herb_ext"] == 0 and k["herb"] >= 0.7 * c_herb and k["floor"] > ck["floor"] - 2
        c6 = all(k[p] > ck[p] - 2 for p in ("P1", "P2", "M1new"))
        mark = (lambda f: "") if is_c else (lambda f: " " + fmt(f))
        old = CONTROL_OLD_LINEAGE if is_c else f"{k['old']}/{n}{mark(c2)}"
        total = "—" if is_c else f"{sum([c1, c2, c3, c4, c5, c6])}/6"
        print(
            f"| {name} | {k['survived']}/{n}{mark(c1)} | {old} | {k['ext']}{mark(c3)} | "
            f"{fmt(k['pred'], 1)}{mark(c4)} | {fmt(k['herb'], 0)}・{k['herb_ext']}/{n}・{k['floor']}/{n}{mark(c5)} | "
            f"{k['P1']} / {k['P2']} / {k['M1new']}{mark(c6)} | {total} |"
        )
    print()
    print("### 後半（50000〜100000 Tick）と項目 4（周期）")
    print("| 条件 | 捕食者の数 | 捕食者がいた時間 | P1 / P2 / M1（新） | 周期あり 10000〜30000 | 周期あり 50000〜100000 | 遅れ（記録の数）・相関 50000〜100000 |")
    print("|---|---|---|---|---|---|---|")
    for name, arm in arms:
        vs = vals[arm]
        k = counts(vs)

        def cyc(key):
            return sum(1 for v in vs.values() if v[key] and v[key][0] >= 1 and v[key][1] >= 0.3)

        lags = [v["lag_late"] for v in vs.values() if v["lag_late"]]
        lag_txt = f"{fmt(mean([x[0] for x in lags]), 1)}・{fmt(mean([x[1] for x in lags]))}" if lags else "—"
        print(
            f"| {name} | {fmt(mean([v['pred_late'] for v in vs.values()]), 1)} | "
            f"{fmt(mean([v['present_late'] for v in vs.values()]))} | "
            f"{k['P1_late']} / {k['P2_late']} / {k['M1new_late']} | {cyc('lag_early')}/{n} | {cyc('lag_late')}/{n} | {lag_txt} |"
        )
    print()
    print("### seed ごとの最初の絶滅期（開始〜終わり、捕食者の最小、前からの系統の割合）")
    print("| 条件 | " + " | ".join(str(sd) for sd in sorted(cv)) + " |")
    print("|" + "---|" * (n + 1))
    for name, arm in arms:
        cells = []
        for sd, v in sorted(vals[arm].items()):
            rows = found[arm][sd]
            start, end = v["crash"] if v["crash"] else (3000, 12000)
            key = "carnivores" if arm == control else "mim_predators"
            mn = min(r[key] for r in rows if start <= r["tick"] <= end + 1000)
            cells.append(f"{int(start)}–{int(end)} 最小 {int(mn)} 系統 {fmt(v['old_share'])}")
        print(f"| {name} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
