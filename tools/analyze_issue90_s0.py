"""Issue #90 stage 0: why animals hunt or not, by diet class (readings fixed in Issue #90).

Usage: python tools/analyze_issue90_s0.py RUN_DIR BASE_DIR

RUN_DIR holds STD1201 and STD1201_CR1500 (<arm>_<seed>.csv) from the stage 0 build; BASE_DIR
the same arms from Issue #89 (run 46651774425, build s1). The columns both have are compared
row by row (they must be identical). Then, per arm, the reasons are summed over the 8 seeds
for the whole run and for the late window (50000-100000 Tick), by diet class.
"""
import csv
import glob
import os
import sys

ARMS = [("S（死骸なし）", "STD1201"), ("C1500", "STD1201_CR1500")]
CLASSES = ["0.3未満", "0.3〜0.5", "0.5〜0.7", "0.7以上"]
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
WHY_JA = {
    "full": "満腹",
    "flee": "逃げ・立ち向かい",
    "carcass": "死骸へ",
    "hunt": "狩った",
    "noprey": "獲物が見えない",
    "refused": "色ですべて避けた",
    "graze": "草のほうが得",
    "draw": "抽選で狩らない",
}
BINS = ["lo", "mid", "hi"]
LATE = 50000


def read(path):
    with open(path, newline="") as f:
        r = csv.reader(f)
        header = next(r)
        return header, [row for row in r]


def identical(run_dir, base_dir, arm):
    """Rows of the columns both files have, compared as text for every seed."""
    out = []
    for path in sorted(glob.glob(os.path.join(base_dir, f"{arm}_9000?.csv"))):
        name = os.path.basename(path)
        hb, rb = read(path)
        hn, rn = read(os.path.join(run_dir, name))
        n = len(hb)
        same = hn[:n] == hb and len(rn) == len(rb) and all(a[:n] == b for a, b in zip(rn, rb))
        out.append((name, n, len(hn), len(rn), same))
    return out


def totals(run_dir, arm, since=0):
    """Sum over seeds of the increase of each counter after `since` (0 = whole run)."""
    t = {}
    for path in sorted(glob.glob(os.path.join(run_dir, f"{arm}_9000?.csv"))):
        with open(path, newline="") as f:
            rows = list(csv.DictReader(f))
        last = rows[-1]
        start = next((r for r in rows if int(r["tick"]) == since), None) if since else None
        for k in last:
            if k.startswith(("why_", "plant_reserve_")):
                v = float(last[k]) - (float(start[k]) if start else 0.0)
                t[k] = t.get(k, 0.0) + v
    return t


def per_seed(run_dir, arm):
    """Per seed, whole run: animal-ticks at 0.7 and above, and their reasons."""
    out = []
    for path in sorted(glob.glob(os.path.join(run_dir, f"{arm}_9000?.csv"))):
        with open(path, newline="") as f:
            last = list(csv.DictReader(f))[-1]
        seed = os.path.basename(path)[-9:-4]
        n = sum(float(last[f"why_d3_{w}"]) for w in WHY)
        plant = sum(float(last[f"why_plant_d3_{w}"]) for w in WHY)
        out.append((seed, n, {w: float(last[f"why_d3_{w}"]) for w in WHY}, plant))
    return out


def pct(a, b):
    return f"{100 * a / b:.1f}%" if b > 0 else "—"


def report(t, title):
    print(f"\n### {title}")
    print("| 理由 | " + " | ".join(CLASSES) + " |")
    print("|---|" + "---:|" * len(CLASSES))
    n = [sum(t[f"why_d{c}_{w}"] for w in WHY) for c in range(4)]
    print("| 動物の Tick（合計） | " + " | ".join(f"{x:,.0f}" for x in n) + " |")
    for w in WHY:
        cells = [pct(t[f"why_d{c}_{w}"], n[c]) for c in range(4)]
        print(f"| {WHY_JA[w]} | " + " | ".join(cells) + " |")
    plant = [sum(t[f"why_plant_d{c}_{w}"] for w in WHY) for c in range(4)]
    print("| **植物へ向かった** | " + " | ".join(pct(plant[c], n[c]) for c in range(4)) + " |")
    print("\n植物へ向かった Tick の内訳（理由別、植物へ向かった Tick に対する割合）")
    print("| 理由 | " + " | ".join(CLASSES) + " |")
    print("|---|" + "---:|" * len(CLASSES))
    for w in WHY:
        if any(t[f"why_plant_d{c}_{w}"] > 0 for c in range(4)):
            cells = [pct(t[f"why_plant_d{c}_{w}"], plant[c]) for c in range(4)]
            print(f"| {WHY_JA[w]} | " + " | ".join(cells) + " |")
    print("\n植物へ向かった Tick の蓄えの割合")
    print("| 蓄え | " + " | ".join(CLASSES) + " |")
    print("|---|" + "---:|" * len(CLASSES))
    for b, name in zip(BINS, ["0.3 未満", "0.3〜0.6", "0.6 以上"]):
        cells = [pct(t[f"plant_reserve_d{c}_{b}"], plant[c]) for c in range(4)]
        print(f"| {name} | " + " | ".join(cells) + " |")
    hi = sum(t[f"plant_reserve_d{c}_{b}"] for c in (2, 3) for b in ("mid", "hi"))
    all_ = sum(plant[c] for c in (2, 3))
    print(f"\n0.5 以上が植物へ向かった Tick のうち、蓄えが 0.3 以上：{pct(hi, all_)}"
          f"（{hi:,.0f} / {all_:,.0f}）")


def main():
    run_dir, base_dir = sys.argv[1], sys.argv[2]
    print("## 完全一致の確認（今ある列）")
    for label, arm in ARMS:
        for name, n, n_new, rows, same in identical(run_dir, base_dir, arm):
            print(f"- {name}: 列 {n} / {n_new}、行 {rows}、{'一致' if same else '**不一致**'}")
    for label, arm in ARMS:
        report(totals(run_dir, arm), f"{label}：全期間（8 seed の合計）")
        report(totals(run_dir, arm, LATE), f"{label}：後半 50000〜100000 Tick（8 seed の合計）")
        print(f"\n#### {label}：0.7 以上の seed ごと（全期間）")
        print("| seed | 動物の Tick | 狩った | 獲物が見えない | 色ですべて避けた | 草が得 | 逃げ | 満腹 | 死骸 | 植物へ |")
        print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for seed, n, r, plant in per_seed(run_dir, arm):
            if n == 0:
                print(f"| {seed} | 0 | | | | | | | | |")
                continue
            cells = [pct(r[w], n) for w in ("hunt", "noprey", "refused", "graze", "flee", "full", "carcass")]
            print(f"| {seed} | {n:,.0f} | " + " | ".join(cells) + f" | {pct(plant, n)} |")


if __name__ == "__main__":
    main()
