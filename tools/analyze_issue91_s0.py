"""Issue #91 stage 0: why hunters do not last (readings fixed in Issue #91 before the runs).

Usage: python tools/analyze_issue91_s0.py RUN_DIR STAGE3_DIR

RUN_DIR holds STD1201, STD1201_HF50 and STD1201_HF50_CR1500 (<arm>_<seed>.csv) from the
stage 0 build; STAGE3_DIR the same arms from Issue #90 stage 3 (run 46807932662). The columns
both have are compared row by row (they must be identical). Then, per arm, counters are
summed over the 8 seeds, for the whole run and for the late window (50000-100000 Tick), by
diet class (below 0.3, 0.3-0.5, 0.5-0.7, 0.7 and above).
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from analyze_issue78 import fmt, runs  # noqa: E402
from analyze_issue89_s2 import compare  # noqa: E402

ARMS = [("S（今の標準）", "STD1201"), ("H50", "STD1201_HF50"), ("HC（H50＋死骸）", "STD1201_HF50_CR1500")]
CLASSES = ["0.3未満", "0.3〜0.5", "0.5〜0.7", "0.7以上"]
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
LATE = 50000


def sums(rows_by_seed, since=0):
    """Counter increases summed over seeds (whole run, or after `since`)."""
    t = {}
    for rows in rows_by_seed.values():
        last = rows[-1]
        start = next((r for r in rows if r["tick"] == since), None) if since else None
        for k, v in last.items():
            if isinstance(v, (int, float)) and k.startswith(
                ("why_", "flee_", "chase_", "kill_", "death_d", "birth_d", "plant_e_", "meat_e_", "carcass_e_")
            ):
                t[k] = t.get(k, 0.0) + v - ((start.get(k) or 0) if start else 0)
    return t


def pct(a, b):
    return f"{100 * a / b:.1f}%" if b > 0 else "—"


def report(t, title):
    ticks = [sum(t.get(f"why_d{c}_{w}", 0) for w in WHY) for c in range(4)]
    print(f"\n### {title}")
    print("| 項目 | " + " | ".join(CLASSES) + " |")
    print("|---|" + "---:|" * 4)
    print("| 動物の Tick | " + " | ".join(f"{x:,.0f}" for x in ticks) + " |")
    flee = [t.get(f"why_d{c}_flee", 0) for c in range(4)]
    print("| 逃げた・立ち向かった Tick（全 Tick に対して） | " + " | ".join(pct(flee[c], ticks[c]) for c in range(4)) + " |")
    for key, name in (("weaker", "　相手が自分より食性が低い"), ("stronger", "　相手が自分以上"), ("memory", "　相手なし（覚えた危険）")):
        print(f"| {name}（逃げた Tick に対して） | " + " | ".join(pct(t.get(f"flee_d{c}_{key}", 0), flee[c]) for c in range(4)) + " |")
    print("| 　相手が自分を追っていた（逃げた Tick に対して） | " + " | ".join(pct(t.get(f"flee_targeted_d{c}", 0), flee[c]) for c in range(4)) + " |")
    chase = [t.get(f"chase_d{c}", 0) for c in range(4)]
    kill = [t.get(f"kill_d{c}", 0) for c in range(4)]
    print("| 追い始めた回数 | " + " | ".join(f"{x:,.0f}" for x in chase) + " |")
    print("| 殺した回数 | " + " | ".join(f"{x:,.0f}" for x in kill) + " |")
    print("| 狩りの成功率（殺した ÷ 追い始めた） | " + " | ".join(pct(kill[c], chase[c]) for c in range(4)) + " |")
    print("| 1000 Tick あたり殺した回数 | " + " | ".join(fmt(1000 * kill[c] / ticks[c], 2) if ticks[c] else "—" for c in range(4)) + " |")
    food = [
        sum(t.get(f"{k}_d{c}", 0) for k in ("plant_e", "meat_e", "carcass_e")) for c in range(4)
    ]
    print("| 1 Tick あたりの食べ物のエネルギー（植物＋肉＋死骸） | " + " | ".join(fmt(food[c] / ticks[c], 3) if ticks[c] else "—" for c in range(4)) + " |")
    deaths = [[t.get(f"death_d{c}_{k}", 0) for k in ("pred", "age", "other")] for c in range(4)]
    tot = [sum(d) for d in deaths]
    print("| 死んだ数 | " + " | ".join(f"{x:,.0f}" for x in tot) + " |")
    for i, name in enumerate(["　捕食", "　寿命", "　そのほか（飢え・毒）"]):
        print(f"| {name} | " + " | ".join(pct(deaths[c][i], tot[c]) for c in range(4)) + " |")
    births = [[t.get(f"birth_d{p}_to_d{c}", 0) for c in range(4)] for p in range(4)]
    out = [sum(b) for b in births]
    print("| 親として産んだ数 | " + " | ".join(f"{x:,.0f}" for x in out) + " |")
    print("| 1000 Tick あたり産んだ数 | " + " | ".join(fmt(1000 * out[c] / ticks[c], 2) if ticks[c] else "—" for c in range(4)) + " |")
    print("| 子が親と同じ区分 | " + " | ".join(pct(births[c][c], out[c]) for c in range(4)) + " |")
    print("| 子が親より低い区分 | " + " | ".join(pct(sum(births[c][:c]), out[c]) for c in range(4)) + " |")
    print("| 子が親より高い区分 | " + " | ".join(pct(sum(births[c][c + 1:]), out[c]) for c in range(4)) + " |")
    hi_from_hi = sum(births[p][c] for p in (2, 3) for c in (2, 3))
    hi_parents = sum(out[p] for p in (2, 3))
    print(f"\n0.5 以上の親の子のうち 0.5 以上：{pct(hi_from_hi, hi_parents)}（{hi_from_hi:,.0f} / {hi_parents:,.0f}）")
    up = sum(births[p][c] for p in (0, 1) for c in (2, 3))
    print(f"0.5 未満の親から生まれた 0.5 以上の子：{up:,.0f}")


def main():
    run_dir, stage3_dir = sys.argv[1:3]
    found = runs(run_dir)
    print("## 完全一致の確認")
    for _, arm in ARMS:
        n, cols, bad = compare(stage3_dir, run_dir, arm, arm)
        print(f"- {arm}：{n} 実行・共通 {cols} 列、違い {bad}")
    for name, arm in ARMS:
        report(sums(found[arm]), f"{name}：全期間（8 seed の合計）")
        report(sums(found[arm], LATE), f"{name}：後半 50000〜100000 Tick（8 seed の合計）")


if __name__ == "__main__":
    main()
