"""Issue #83: judge the A+C / B+C runs by the six criteria fixed in Issue #83 (2026-11-30).

Usage: python tools/analyze_issue83_fix.py RUN_DIR CONTROL NAME=SPEC [NAME=SPEC ...]
SPEC is DIET_DIR/DIET_ARM,MIMICRY_DIR/MIMICRY_ARM (directories under RUN_DIR), e.g.
  python tools/analyze_issue83_fix.py carn-fix-acbc/run-1 ac/DE_H20_M15_K50_RK,acm/CUR \
      "A1=ac/DE_H20_M15_K50_RK_FG10,acm/CUR_FG10"
First crash: from the first to the last record in 3000..12000 with herbivores below 0.1 x the
seed's maximum herbivores up to Tick 6000.
  1. carnivores never 0 from the crash start to 1000 Ticks after its end, in >= 5/8 seeds
  2. 1000 Ticks after the crash end, >= 0.5 of the living carnivores belong to lineages
     founded before the crash start (rounded down to 1000), in >= 5/8 seeds
  3. carnivore extinctions (>0 -> 0 between 500-Tick records) in 10000..30000, summed over
     seeds, fewer than the control
  4. mean carnivores (10000..30000, 1000-Tick points) at least the control's
  5. no herbivore extinction, mean herbivores >= 0.7 x the control, and the number of seeds
     whose minimum herbivores (10000..30000) is >= 0.3 x the control's mean is not 2 or more
     below the control's
  6. P1, P2 and revised M1 seed counts (tools/analyze_issue76.py) each not 2 or more below
     the control's
"""
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze_issue76 as m76  # noqa: E402
import analyze_issue78 as d78  # noqa: E402
from analyze_issue83_diag import div, pooled  # noqa: E402

W0, W1 = 10000, 30000


def crash(rows):
    peak = max(r["herbivores"] for r in rows if r["tick"] <= 6000)
    low = [r["tick"] for r in rows if 3000 <= r["tick"] <= 12000 and r["herbivores"] < 0.1 * peak]
    return (low[0], low[-1]) if low else None


def seed_values(rows, mrows):
    out = {}
    c = crash(rows)
    out["crash"] = c
    if c is None:
        start, end = 3000, 12000
    else:
        start, end = c
    after = end + 1000
    span = [r for r in rows if start <= r["tick"] <= after]
    out["survived"] = bool(span) and min(r["carnivores"] for r in span) > 0
    row = next((r for r in rows if r["tick"] == after), None)
    if row is not None and row["carnivores"] > 0:
        cut = int(start // 1000)
        before = sum(row[f"lineage_founded_k{b}"] for b in range(cut))
        out["old_share"] = before / row["carnivores"]
    else:
        out["old_share"] = None
    w = [r["carnivores"] for r in rows if W0 <= r["tick"] <= W1]
    out["extinctions"] = sum(1 for a, b in zip(w, w[1:]) if a > 0 and b == 0)
    s = d78.summary(rows)
    out["carnivores"] = s["carnivores"]
    out["herbivores"] = s["herbivores"]
    out["herb_extinct"] = s["extinct"]
    out["herb_min"] = min(r["herbivores"] for r in rows if W0 <= r["tick"] <= W1)
    out["complete"] = rows[-1]["tick"] >= W1
    if mrows is not None:
        ms = m76.summary(mrows)
        out["mimicry"] = m76.judge(ms)
        out["avoid"] = (ms["avoid_defended"], ms["avoid_mimic"], ms["avoid_other"])
    else:
        out["mimicry"] = None
        out["avoid"] = (None, None, None)
    return out


def load(run_dir, spec):
    diet, mim = spec.split(",")
    db, da = diet.rsplit("/", 1)
    mb, ma = mim.rsplit("/", 1)
    dfound = d78.runs(os.path.join(run_dir, db))
    mfound = m76.runs(os.path.join(run_dir, mb))
    seeds = sorted(dfound[da])
    vals = {sd: seed_values(dfound[da][sd], mfound.get(ma, {}).get(sd)) for sd in seeds}
    return dfound, da, vals


def fmt(x, nd=2):
    return d78.fmt(x, nd)


def main():
    run_dir, control = sys.argv[1], sys.argv[2]
    specs = [("対照（今の標準）", control)] + [tuple(s.split("=", 1)) for s in sys.argv[3:]]
    loaded = [(name, *load(run_dir, spec)) for name, spec in specs]
    _, _, _, cv = loaded[0]
    n = len(cv)
    c_carn = d78.mean([v["carnivores"] for v in cv.values()])
    c_herb = d78.mean([v["herbivores"] for v in cv.values()])

    def counts(vals):
        k = {}
        k["survived"] = sum(v["survived"] for v in vals.values())
        k["old"] = sum(1 for v in vals.values() if v["old_share"] is not None and v["old_share"] >= 0.5)
        k["ext"] = sum(v["extinctions"] for v in vals.values())
        k["carn"] = d78.mean([v["carnivores"] for v in vals.values()])
        k["herb"] = d78.mean([v["herbivores"] for v in vals.values()])
        k["herb_ext"] = sum(v["herb_extinct"] for v in vals.values())
        k["floor"] = sum(1 for v in vals.values() if v["herb_min"] >= 0.3 * c_herb)
        k["complete"] = sum(v["complete"] for v in vals.values())
        for p in ("P1", "P2", "M1new"):
            k[p] = sum(1 for v in vals.values() if v["mimicry"] and v["mimicry"][p])
        return k

    ck = counts(cv)
    need = math.ceil(n * 5 / 8)
    print("### 合格条件")
    print("| 条件 | 1 越えた seed | 2 前からの系統が半分以上 | 3 肉食が 0 になった回数 | 4 肉食の数 | 5 草食の数・絶滅・最小 | 6 P1 / P2 / M1（新） | 満たした数 | 完走 |")
    print("|" + "---|" * 9)
    for name, _, _, vals in loaded:
        k = counts(vals)
        is_control = vals is cv
        c1 = k["survived"] >= need
        c2 = k["old"] >= need
        c3 = k["ext"] < ck["ext"]
        c4 = k["carn"] >= c_carn
        c5 = k["herb_ext"] == 0 and k["herb"] >= 0.7 * c_herb and k["floor"] > ck["floor"] - 2
        c6 = all(k[p] > ck[p] - 2 for p in ("P1", "P2", "M1new"))
        flags = [c1, c2, c3, c4, c5, c6]
        mark = (lambda f: "—") if is_control else fmt
        print(f"| {name} | {k['survived']}/{n} {mark(c1)} | {k['old']}/{n} {mark(c2)} | {k['ext']} {mark(c3)} | "
              f"{fmt(k['carn'], 1)}（{fmt(k['carn'] / c_carn)} 倍） {mark(c4)} | "
              f"{fmt(k['herb'], 0)}（{fmt(k['herb'] / c_herb)} 倍）・{k['herb_ext']}/{n}・{k['floor']}/{n} {mark(c5)} | "
              f"{k['P1']} / {k['P2']} / {k['M1new']} {mark(c6)} | "
              f"{'—' if is_control else str(sum(flags)) + '/6'} | {k['complete']}/{n} |")

    print()
    print("### seed ごと（最初の絶滅期、肉食の最小、前からの系統の割合）")
    print("| 条件 | " + " | ".join(str(sd) for sd in sorted(cv)) + " |")
    print("|" + "---|" * (n + 1))
    for name, dfound, arm, vals in loaded:
        cells = []
        for sd in sorted(vals):
            v = vals[sd]
            c = v["crash"]
            rows = dfound[arm][sd]
            start, end = c if c else (3000, 12000)
            mn = min(r["carnivores"] for r in rows if start <= r["tick"] <= end + 1000)
            cells.append(f"{int(start)}–{int(end)} 最小 {int(mn)} 系統 {fmt(v['old_share'])}" + ("" if c else "（絶滅期なし）"))
        print(f"| {name} | " + " | ".join(cells) + " |")

    print()
    print("### 狙いどおりに効いたか（10000〜30000 Tick、8 seed の合計。率は肉食 1 体 1000 Tick あたり）")
    print("| 条件 | 死んだ時に獲物が見えていた割合 | 死亡時の年齢 | 色で避けた回数 | 空腹で狙い直した回数 | 肉食の親からの出産率 | 胃で止まった割合 | 避けられた割合 有毒/擬態/他 |")
    print("|" + "---|" * 8)
    keys = ["carn_deaths_starvation", "carn_deaths_age", "carn_deaths_toxin", "carn_death_prey_visible",
            "carn_death_age_total", "carn_color_skips", "births_carnivore_to_carnivore",
            "carn_repro_physical_ready", "carn_repro_stomach_blocked"]
    for name, dfound, arm, vals in loaded:
        first = next(iter(dfound[arm].values()))[0]
        has_recheck = "carn_hungry_rechecks" in first
        p = pooled(dfound, arm, keys + (["carn_hungry_rechecks"] if has_recheck else []))
        k = p["carn_ticks"] / 1000
        deaths = p["carn_deaths_starvation"] + p["carn_deaths_age"] + p["carn_deaths_toxin"]
        avoid = [d78.mean([v["avoid"][g] for v in vals.values()]) for g in range(3)]
        print(f"| {name} | {fmt(div(p['carn_death_prey_visible'], deaths))} | {fmt(div(p['carn_death_age_total'], deaths), 0)} | "
              f"{fmt(div(p['carn_color_skips'], k), 0)} | "
              f"{fmt(div(p['carn_hungry_rechecks'], k), 1) if has_recheck else '—'} | "
              f"{fmt(div(p['births_carnivore_to_carnivore'], k))} | "
              f"{fmt(div(p['carn_repro_stomach_blocked'], p['carn_repro_physical_ready']), 3)} | "
              f"{' / '.join(fmt(a) for a in avoid)} |")

    print()
    print("### 最初の絶滅期の間（始まりから終わりの 1000 Tick 後まで、8 seed の合計。率は肉食 1 体 1000 Tick あたり）")
    print("| 条件 | 始まりの肉食（平均） | 草食の最小（平均） | 肉食の死 | うち餓死 | 死んだ時に獲物が見えていた割合 | 肉食の親からの出産 | 草食の親からの肉食の出産 | かみつき | 休んだ区切りの割合 |")
    print("|" + "---|" * 10)
    ck = ["carn_deaths_starvation", "carn_deaths_age", "carn_deaths_toxin", "carn_death_prey_visible",
          "births_carnivore_to_carnivore", "births_herbivore_to_carnivore", "carn_hunt_attempts"]
    for name, dfound, arm, vals in loaded:
        first = next(iter(dfound[arm].values()))[0]
        bouts = "carn_bouts_completed" in first
        keys = ck + (["carn_bouts_completed", "carn_bouts_rested"] if bouts else [])
        tot = {k: 0.0 for k in keys}
        ticks = 0.0
        starts, mins = [], []
        for sd, rows in dfound[arm].items():
            start, end = vals[sd]["crash"] or (3000, 12000)
            after = end + 1000
            r0 = next(r for r in rows if r["tick"] == start)
            r1 = next(r for r in rows if r["tick"] == after)
            for k in keys:
                tot[k] += r1[k] - r0[k]
            ticks += sum(r["carnivores"] * 500 for r in rows if start < r["tick"] <= after)
            starts.append(r0["carnivores"])
            mins.append(min(r["herbivores"] for r in rows if start <= r["tick"] <= after))
        deaths = tot["carn_deaths_starvation"] + tot["carn_deaths_age"] + tot["carn_deaths_toxin"]
        k = ticks / 1000
        rested = fmt(div(tot["carn_bouts_rested"], tot["carn_bouts_completed"])) if bouts else "—"
        print(f"| {name} | {fmt(d78.mean(starts), 1)} | {fmt(d78.mean(mins), 0)} | {deaths:.0f} | "
              f"{tot['carn_deaths_starvation']:.0f} | {fmt(div(tot['carn_death_prey_visible'], deaths))} | "
              f"{tot['births_carnivore_to_carnivore']:.0f} | {tot['births_herbivore_to_carnivore']:.0f} | "
              f"{fmt(div(tot['carn_hunt_attempts'], k), 1)} | {rested} |")


if __name__ == "__main__":
    main()
