#!/usr/bin/env python3
"""Issue #93 stage 1: the standard against fix 1 (hunt first from 0.6 or 0.7) and fix 2 (no
hunting below diet value 0.3), 16 seeds x 200000 Ticks (readings fixed in Issue #93).

Usage: python tools/analyze_issue93_s1.py RUN_ROOT STAGE0B_ROOT CONTROL_DIR

RUN_ROOT holds a/ (seeds 90001-90008) and b/ (90009-90016) with the four arms. STAGE0B_ROOT holds
stage 0b (a/ and b/, STD1203): the standard arm must match it row for row (stage 0b wrote two
columns named hg_<group>_death_age; this version names the second hg_<group>_age_at_death_sum,
so the header is compared with that one name mapped). CONTROL_DIR holds DE_H20_M15_K50_RK (base
of the Issue #83 criteria).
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

S = "STD1203"
ARMS = [("S（今の標準）", S), ("H60（狩り優先 0.6 から）", "STD1203_HF60"),
        ("H70（狩り優先 0.7 から）", "STD1203_HF70"), ("N30（0.3 未満は狩らない）", "STD1203_NH30")]
CONTROL = "DE_H20_M15_K50_RK"
WHY = ["full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw"]
END = 200000
LATE = (100000, 200000)
LONG = (150000, 200000)
GROUPS = ["new", "mid", "old"]
DEATHS = ["by_low", "by_hunter", "age", "hunger", "toxin", "unknown"]


def same_as_stage0b(run_path, old_path):
    """Raw rows identical, and the header identical once stage 0b's repeated name is mapped."""
    with open(run_path, newline="") as fa, open(old_path, newline="") as fb:
        ra, rb = list(csv.reader(fa)), list(csv.reader(fb))
    seen, mapped = set(), []
    for name in rb[0]:
        if name in seen and name.endswith("_death_age"):
            name = name[: -len("death_age")] + "age_at_death_sum"
        mapped.append(name)
        seen.add(name)
    return ra[0] == mapped and ra[1:] == rb[1:], len(ra) - 1


def hunters(r, lo=5):
    return sum(r[f"herbivore_diet_hist{b}"] for b in range(lo, 10))


def late(rows):
    """Hunter numbers over 100000-200000 Ticks (every 500-Tick row)."""
    w = [r for r in rows if LATE[0] <= r["tick"] <= LATE[1]]
    h5 = [hunters(r, 5) for r in w]
    return {
        "h5": mean(h5),
        "h7": mean([hunters(r, 7) for r in w]),
        "h3": mean([hunters(r, 3) for r in w]),
        "zero": mean([1.0 if h == 0 else 0.0 for h in h5]),
        "animals": mean([r["herbivores"] for r in w]),
        "plants": mean([r["plants"] for r in w]),
    }


def long_window(rows):
    w = [r for r in rows if LONG[0] <= r["tick"] <= LONG[1] and r["tick"] % 1000 == 0]
    return {
        "avoid": mean([r["mim_avoid_defended"] for r in w]),
        "avoid_other": mean([r["mim_avoid_other"] for r in w]),
        "p2": s85.a76.judge(s85.e1.summary(rows, *LONG), None)["P2"],
        "alive": rows[-1]["herbivores"] > 0,
    }


def diff(rows, lo, hi, key):
    a = next(r for r in rows if r["tick"] == lo)
    b = next(r for r in rows if r["tick"] == hi)
    return (b.get(key) or 0) - (a.get(key) or 0)


def mechanism(by_seed, lo, hi):
    """Stage 0b readings summed over seeds between Ticks lo and hi."""
    t = {}
    keys = [f"hg_{g}_{k}" for g in GROUPS for k in ["ticks", "births"] + [f"death_{d}" for d in DEATHS]]
    keys += [f"kill_d{k}_to_d0" for k in range(4)]
    keys += [f"{w}_e_d{c}" for w in ("plant", "meat", "carcass") for c in (2, 3)]
    keys += [f"why_d{c}_{w}" for c in (2, 3) for w in WHY]
    for rows in by_seed.values():
        for k in keys:
            t[k] = t.get(k, 0.) + diff(rows, lo, hi, k)
    out = {}
    for g in GROUPS:
        ticks = t[f"hg_{g}_ticks"]
        out[g] = {
            "share": ticks,
            "death": 1000 * sum(t[f"hg_{g}_death_{d}"] for d in DEATHS) / ticks if ticks else None,
            "hunger": 1000 * t[f"hg_{g}_death_hunger"] / ticks if ticks else None,
            "by_low": 1000 * t[f"hg_{g}_death_by_low"] / ticks if ticks else None,
            "births": 1000 * t[f"hg_{g}_births"] / ticks if ticks else None,
        }
    total = sum(out[g]["share"] for g in GROUPS)
    for g in GROUPS:
        out[g]["share"] = out[g]["share"] / total if total else None
    kills = [t[f"kill_d{k}_to_d0"] for k in range(4)]
    out["killers_of_low"] = [k / sum(kills) if sum(kills) else None for k in kills]
    ticks = sum(t[f"why_d{c}_{w}"] for c in (2, 3) for w in WHY)
    gain = sum(t[f"{w}_e_d{c}"] for w in ("plant", "meat", "carcass") for c in (2, 3))
    meat = sum(t[f"{w}_e_d{c}"] for w in ("meat", "carcass") for c in (2, 3))
    out["gain"] = gain / ticks if ticks else None
    out["meat_share"] = meat / gain if gain else None
    return out


def small_groups(by_seed):
    """Hunters' deaths and births per 1000 hunter-ticks in 500-Tick steps that start with 1-4
    hunters (0.5 and above), over 0-200000 Ticks."""
    ticks = deaths = births = 0.
    for rows in by_seed.values():
        for a, b in zip(rows, rows[1:]):
            if not 1 <= hunters(a) <= 4:
                continue
            d = lambda k: (b.get(k) or 0) - (a.get(k) or 0)  # noqa: E731
            ticks += sum(d(f"why_d{c}_{w}") for c in (2, 3) for w in WHY)
            deaths += sum(d(f"death_d{c}_{x}") for c in (2, 3) for x in ("pred", "age", "other"))
            births += sum(d(f"birth_d{c}_to_d{x}") for c in (2, 3) for x in range(4))
    return (1000 * deaths / ticks, 1000 * births / ticks) if ticks else (None, None)


def main():
    root, stage0b, control_dir = sys.argv[1:4]
    a, b = runs(os.path.join(root, "a")), runs(os.path.join(root, "b"))
    all16 = {arm: {**a[arm], **b[arm]} for _, arm in ARMS}

    print("## 今の標準が段階 0b と一致するか")
    res = []
    for path in sorted(glob.glob(os.path.join(stage0b, "*", f"{S}_9*.csv"))):
        sub = os.path.basename(os.path.dirname(path))
        ok, n = same_as_stage0b(os.path.join(root, sub, os.path.basename(path)), path)
        res.append(ok)
    print(f"- {sum(res)}/{len(res)} seed が全行一致（各 {n} 行）")
    for name, arm in ARMS:
        done = sum(1 for r in all16[arm].values() if r[-1]["tick"] >= END)
        print(f"- {name}：{done}/{len(all16[arm])} seed が {END} Tick まで")

    print("\n## 主：肉食の数（100000〜200000 Tick、16 seed の平均）")
    print("| 世界 | 食性 0.5 以上 | S との比 | 0.5 以上が 0 匹の時間 | S との差 | 0.7 以上 | 0.3 以上 | 動物 | 植物 | 1〜4 匹のとき 死ぬ / 産む |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---|")
    prim = {}
    for name, arm in ARMS:
        ls = [late(rows) for rows in all16[arm].values()]
        m = lambda k: mean([x[k] for x in ls])  # noqa: E731
        prim[arm] = {k: m(k) for k in ("h5", "h7", "h3", "zero", "animals", "plants")}
        sd, sb = small_groups(all16[arm])
        prim[arm]["small"] = (sd, sb)
    for name, arm in ARMS:
        p, s = prim[arm], prim[S]
        p["ratio"] = p["h5"] / s["h5"] if s["h5"] else None
        p["zero_diff"] = (p["zero"] - s["zero"]) * 100
        print(f"| {name} | {fmt(p['h5'], 1)} | {fmt(p['ratio'])} | {fmt(p['zero'])} | {p['zero_diff']:+.1f} | "
              f"{fmt(p['h7'], 1)} | {fmt(p['h3'], 1)} | {fmt(p['animals'], 0)} | {fmt(p['plants'], 0)} | "
              f"{fmt(p['small'][0], 3)} / {fmt(p['small'][1], 3)} |")
    print("\nseed ごとの食性 0.5 以上の数（100000〜200000 Tick）")
    for name, arm in ARMS:
        vals = [late(all16[arm][sd])["h5"] for sd in sorted(all16[arm])]
        print(f"- {name}：" + " ".join(fmt(v, 0) for v in vals))

    print("\n## 守り：150000〜200000 Tick（16 seed）")
    print("| 世界 | 有毒を避ける割合 | ほかの無毒 | S との比 | P2 | 200000 Tick で動物が残った seed |")
    print("|---|---:|---:|---:|---:|---:|")
    guard = {}
    for name, arm in ARMS:
        ws = [long_window(rows) for rows in all16[arm].values()]
        g = {
            "avoid": mean([w["avoid"] for w in ws]),
            "avoid_other": mean([w["avoid_other"] for w in ws]),
            "p2": sum(1 for w in ws if w["p2"]),
            "alive": sum(1 for w in ws if w["alive"]),
        }
        guard[arm] = g
    for name, arm in ARMS:
        g = guard[arm]
        g["ratio"] = g["avoid"] / guard[S]["avoid"] if guard[S]["avoid"] else None
        print(f"| {name} | {fmt(g['avoid'], 3)} | {fmt(g['avoid_other'], 3)} | {fmt(g['ratio'])} | "
              f"{g['p2']}/16 | {g['alive']}/16 |")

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

    print("\n## 守り：#83 の条件（0〜100000 Tick、#92 段階 3 と同じ物差し）")
    print("| 世界 | 90001〜90008 | 90009〜90016 | 1 / 2 / 3 / 4 / 5 / 6（90001〜） | 1 / 2 / 3 / 4 / 5 / 6（90009〜） | 避ける割合 前半 / 後半（16 seed） |")
    print("|---|---|---|---|---|---|")
    c83 = {}
    for name, arm in ARMS:
        cells, tots, avoid = [], [], [[], []]
        for group in (a, b):
            cut = {sd: [r for r in rows if r["tick"] <= 100000] for sd, rows in group[arm].items()}
            vals = {sd: seed_values(r, False) for sd, r in cut.items()}
            c, tot = conditions(counts(vals, c_herb))
            cells.append(" / ".join("○" if y else "×" for y in c))
            tots.append(tot)
            for r in cut.values():
                e = a89.extra(r)
                avoid[0].append(e["avoid_early"])
                avoid[1].append(e["avoid_late"])
        c83[arm] = tots
        print(f"| {name} | {tots[0]}/6 | {tots[1]}/6 | {cells[0]} | {cells[1]} | "
              f"{fmt(mean(avoid[0]), 3)} / {fmt(mean(avoid[1]), 3)} |")

    print("\n## しくみの確認（判断には使わない）")
    print("| 世界 | 来たばかりの割合 | 来たばかり 死ぬ（うち飢え / 0.5 未満に殺される） | 5 世代以上 死ぬ | 来たばかり / 5 世代以上 | 草食を殺した相手 <0.3 / 0.3〜0.5 / 0.5〜0.7 / 0.7 以上 | 肉食が得る E/Tick | うち肉と死骸 |")
    print("|---|---:|---|---:|---:|---|---:|---:|")
    for name, arm in ARMS:
        m = mechanism(all16[arm], 0, END)
        n, o = m["new"], m["old"]
        ratio = n["death"] / o["death"] if n["death"] and o["death"] else None
        print(f"| {name} | {fmt(n['share'])} | {fmt(n['death'], 3)}（{fmt(n['hunger'], 3)} / {fmt(n['by_low'], 3)}） | "
              f"{fmt(o['death'], 3)} | {fmt(ratio)} | {' / '.join(fmt(x) for x in m['killers_of_low'])} | "
              f"{fmt(m['gain'], 4)} | {fmt(m['meat_share'])} |")

    print("\n## 判断の目安（Issue #93 段階 1 で前もって決めたもの）")
    passed = []
    for name, arm in ARMS[1:]:
        p, g = prim[arm], guard[arm]
        main_ok = [p["ratio"] is not None and p["ratio"] >= 1.5, p["zero_diff"] <= -10]
        guard_ok = [
            g["ratio"] is not None and g["ratio"] >= 0.8,
            g["p2"] >= guard[S]["p2"] - 2,
            g["alive"] >= guard[S]["alive"],
            c83[arm][0] >= c83[S][0] and c83[arm][1] >= c83[S][1],
        ]
        ok = all(main_ok) and all(guard_ok)
        if ok:
            passed.append((arm, p["h5"]))
        print(f"- {name}：主 {'○' if main_ok[0] else '×'}{'○' if main_ok[1] else '×'}"
              f"（{fmt(p['ratio'])} 倍、{p['zero_diff']:+.1f} ポイント）、守り "
              + "".join("○" if x else "×" for x in guard_ok)
              + f"（避ける {fmt(g['ratio'])} 倍、P2 {g['p2']}、残った {g['alive']}、#83 {c83[arm][0]}・{c83[arm][1]}）"
              + f" → {'推せる' if ok else '推さない'}")
    order = {arm: i for i, (_, arm) in enumerate(ARMS)}
    if passed:
        best = max(passed, key=lambda x: x[1])
        near = [x for x in passed if x[1] >= 0.9 * best[1]]
        pick = min(near, key=lambda x: order[x[0]])
        print(f"- 選ぶ世界：{pick[0]}")
    else:
        print("- 推せる世界はない")


if __name__ == "__main__":
    main()
