//! Issue #78: comparisons for the heritable diet value on the current standard config.
//! Usage: diet_goal <arm> <seed> <ticks> [every]   (CSV to stdout, default every 500 ticks)
//!        diet_goal <arm> config                    (effective config JSON to stdout)
//! An arm is a list of tokens joined by `_` applied to config/stage4-standard-20261120.json
//! (the standard before the diet value; the current standard is its DE_H20_M15_K50):
//!   std  no change (carnivores are born from herbivores with probability 0.002)
//!   DO   diet value observed only (`diet_gene` with `effects` false, default values)
//!   DE   diet value decides the body and the feeding gains (`effects` true; the fixed
//!        herbivore-to-carnivore probability is set to 0)
//!   K<n> efficiency exponent n/100        M<n> mutation scale n/100
//!   Q<n> mutation probability n/100       H<n> founder herbivore value n/100
//!   W<n> founder spread n/100
//! K, M, Q, H and W add the diet value (observed only) when no D token came first.
//! Issue #80 (herbivores weigh carnivore danger against hunger):
//!   RK   `herbivore_risk` with its default values
//!   U<n> hunger weight n/100              F<n> keep fleeing until n/100 detection radii
//!   T<n> remember the danger for n Ticks  P<n> plant danger radius n/100 detection radii
//! U, F, T and P add `herbivore_risk` with default values when RK did not come first.
//! Issue #83 diagnosis: NL carnivores do not learn colors; G<n> carnivore learning gain n.
//! Issue #83 fixes: FG<n> carnivores forget learned color harm at n/10000 per tick (A);
//! ST<n> carnivores can reproduce up to stomach fullness n % (C).
//! OM<n> carnivores eat non-toxic plants keeping n/100 x (1 - value)^k (E, needs DE).
//! A run that fails (for example a conservation check) prints the error to stderr and exits 2.
use sim_core::{
    config::{DietGeneSettings, HerbivoreRiskSettings},
    SimulationConfig, World,
};

fn config_for(arm: &str) -> SimulationConfig {
    let mut c: SimulationConfig = serde_json::from_str(include_str!(
        "../../../config/stage4-standard-20261120.json"
    ))
    .unwrap();
    for token in arm.split('_') {
        let percent = |t: &str| -> f64 {
            let n: u32 = t[1..].parse().unwrap_or_else(|_| panic!("bad token {t}"));
            f64::from(n) / 100.
        };
        match token {
            "std" => {}
            "DO" => c.diet_gene = Some(DietGeneSettings::default()),
            "DE" => {
                c.diet_gene = Some(DietGeneSettings {
                    effects: true,
                    ..c.diet_gene.take().unwrap_or_default()
                });
                c.herbivores.carnivore_offspring_probability = 0.;
            }
            "RK" => c.herbivore_risk = Some(HerbivoreRiskSettings::default()),
            "NL" => c.animal_toxin.color_learning_enabled = false,
            t if t.len() > 2 && &t[..2] == "FG" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: u32 = t[2..].parse().unwrap();
                c.carnivores.color_memory_decay_per_tick = f64::from(n) / 10000.;
            }
            t if t.len() > 2 && &t[..2] == "OM" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: u32 = t[2..].parse().unwrap();
                c.diet_gene
                    .as_mut()
                    .expect("OM<n> needs DE")
                    .carnivore_plant_gain = f64::from(n) / 100.;
            }
            t if t.len() > 2 && &t[..2] == "ST" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: u32 = t[2..].parse().unwrap();
                c.carnivores.reproduction_stomach_max_fraction = f64::from(n) / 100.;
            }
            t if t.len() > 1 && &t[..1] == "G" && t[1..].bytes().all(|b| b.is_ascii_digit()) => {
                c.animal_toxin.carnivore_learning_gain = Some(t[1..].parse().unwrap());
            }
            t if t.len() > 1
                && t[1..].bytes().all(|b| b.is_ascii_digit())
                && matches!(&t[..1], "U" | "F" | "T" | "P") =>
            {
                let r = c
                    .herbivore_risk
                    .get_or_insert_with(HerbivoreRiskSettings::default);
                match &t[..1] {
                    "U" => r.hunger_weight = percent(t),
                    "F" => r.flee_until_factor = percent(t),
                    "T" => r.memory_ticks = t[1..].parse().unwrap(),
                    _ => r.plant_danger_factor = percent(t),
                }
            }
            t if t.len() > 1 && t[1..].bytes().all(|b| b.is_ascii_digit()) => {
                let d = c.diet_gene.get_or_insert_with(DietGeneSettings::default);
                match &t[..1] {
                    "K" => d.efficiency_exponent = percent(t),
                    "M" => d.mutation_scale = percent(t),
                    "Q" => d.mutation_probability = percent(t),
                    "H" => d.initial_herbivore = percent(t),
                    "W" => d.initial_spread = percent(t),
                    _ => panic!("unknown arm token {t}"),
                }
            }
            other => panic!("unknown arm token {other}"),
        }
    }
    c
}

const BODIES: [&str; 2] = ["herbivore", "carnivore"];
const LOST: [&str; 4] = [
    "herbivore_nutrients",
    "herbivore_energy",
    "carnivore_nutrients",
    "carnivore_energy",
];
const RESERVE_BINS: [&str; 3] = ["low", "mid", "high"];
/// Issue #83 (cumulative): carnivore deaths and hunting.
const CARNIVORE_LOG: [&str; 27] = [
    "deaths_starvation",
    "deaths_age",
    "deaths_toxin",
    "death_prey_visible",
    "death_prey_absent",
    "death_feeding_paused",
    "death_age_total",
    "hunt_attempts",
    "hunt_positive_energy",
    "hunt_energy",
    "target_ticks",
    "search_ticks",
    "satiated_ticks",
    "color_skips",
    "kills_with_meal",
    "repro_physical_ready",
    "repro_cooldown_blocked",
    "repro_age_blocked",
    "repro_body_n_blocked",
    "repro_reserve_n_blocked",
    "repro_energy_blocked",
    "repro_capacity_blocked",
    "repro_food_blocked",
    "repro_trend_blocked",
    "repro_stomach_blocked",
    "repro_all_gates_passed",
    "starvation_with_stomach_energy",
];
const BIRTHS: [&str; 4] = [
    "herbivore_to_herbivore",
    "herbivore_to_carnivore",
    "carnivore_to_carnivore",
    "carnivore_to_herbivore",
];

fn header() -> String {
    let mut h: Vec<String> = [
        "arm",
        "seed",
        "tick",
        "plants",
        "herbivores",
        "carnivores",
        "herbivore_births",
        "carnivore_births",
        "carnivore_deaths",
        "carnivore_hunts",
        "carnivores_born_from_herbivores",
        "intermediate_share",
    ]
    .map(String::from)
    .to_vec();
    for b in BODIES {
        h.extend(["mean", "sd"].map(|k| format!("{b}_diet_{k}")));
        h.extend((0..10).map(|i| format!("{b}_diet_hist{i}")));
    }
    h.extend(BIRTHS.map(|k| format!("births_{k}")));
    h.extend(LOST.map(|k| format!("lost_{k}")));
    for k in ["herbivore_to_carnivore", "carnivore_to_herbivore"] {
        h.extend(["n", "mean"].map(|s| format!("parent_{k}_{s}")));
        h.extend((0..10).map(|i| format!("parent_{k}_hist{i}")));
    }
    // Issue #80 (cumulative): flee/pursue switches and pursuit in danger by reserve bin.
    h.extend(["herbivore_ticks", "switches", "flee_ticks"].map(|k| format!("risk_{k}")));
    for k in ["danger_ticks", "pursue_in_danger"] {
        h.extend(RESERVE_BINS.map(|b| format!("risk_{k}_{b}")));
    }
    h.extend(CARNIVORE_LOG.map(|k| format!("carn_{k}")));
    h.extend(["lineage_count", "lineage_unknown"].map(String::from));
    h.extend((0..30).map(|b| format!("lineage_founded_k{b}")));
    h.extend(["carn_plant_meals", "carn_plant_energy"].map(String::from));
    h.join(",")
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arm = a[1].as_str();
    let mut c = config_for(arm);
    if a[2] == "config" {
        println!("{}", serde_json::to_string(&c).unwrap());
        return;
    }
    c.seed = a[2].parse().unwrap();
    let ticks: u64 = a[3].parse().unwrap();
    let every: u64 = a.get(4).map_or(500, |v| v.parse().unwrap());
    let mut w = World::new(c).unwrap();
    w.enable_risk_observation();
    w.enable_carnivore_lineage_observation();
    println!("{}", header());
    let f = |v: &serde_json::Value| v.as_f64().map_or(String::new(), |x| format!("{x:.5}"));
    loop {
        if w.tick.is_multiple_of(every) {
            let d = w.diet_value_json();
            let mut row: Vec<String> = vec![
                arm.into(),
                w.config.seed.to_string(),
                w.tick.to_string(),
                w.plants.items.len().to_string(),
                w.animals.items.len().to_string(),
                w.carnivores.len().to_string(),
                w.diagnostics.herbivore_births.to_string(),
                w.carnivore_births.to_string(),
                w.carnivore_deaths.to_string(),
                w.carnivore_hunts.to_string(),
                w.defense.carnivores_born_from_herbivores.to_string(),
                f(&d["intermediate_share"]),
            ];
            for b in BODIES {
                row.extend(["mean", "sd"].map(|k| f(&d[b][k])));
                row.extend((0..10).map(|i| d[b]["hist"][i].to_string()));
            }
            row.extend(BIRTHS.map(|k| d["births"][k].to_string()));
            row.extend(LOST.map(|k| f(&d["lost"][k])));
            for k in ["herbivore_to_carnivore", "carnivore_to_herbivore"] {
                let p = &d["crossing_parents"][k];
                row.extend([p["n"].to_string(), f(&p["mean"])]);
                row.extend((0..10).map(|i| p["hist"][i].to_string()));
            }
            let r = w.risk_observation_json();
            row.extend(["herbivore_ticks", "switches", "flee_ticks"].map(|k| r[k].to_string()));
            for k in ["danger_ticks", "pursue_in_danger"] {
                row.extend((0..3).map(|b| r[k][b].to_string()));
            }
            let cd = &w.carnivore_debug;
            let t: serde_json::Value =
                serde_json::from_str(&w.animal_toxin_snapshot_json()).unwrap_or_default();
            row.extend([
                cd.carnivore_energy_deaths.to_string(),
                cd.carnivore_age_deaths.to_string(),
                t["toxin_deaths"].to_string(),
                cd.p40_death_prey_visible.to_string(),
                cd.p40_death_prey_absent.to_string(),
                cd.p40_death_feeding_paused.to_string(),
                cd.predator_death_age_total.to_string(),
                cd.hunt_attempts.to_string(),
                cd.hunt_positive_energy.to_string(),
                format!("{:.3}", cd.hunt_energy),
                cd.predator_target_ticks.to_string(),
                cd.predator_search_ticks.to_string(),
                cd.satiated_predator_ticks.to_string(),
                t["color_skips"].to_string(),
                cd.kills_with_meal.to_string(),
                cd.reproduction_physical_ready_ticks.to_string(),
                cd.reproduction_cooldown_blocked.to_string(),
                cd.reproduction_age_blocked.to_string(),
                cd.reproduction_body_n_blocked.to_string(),
                cd.reproduction_reserve_n_blocked.to_string(),
                cd.reproduction_energy_blocked.to_string(),
                cd.reproduction_capacity_blocked.to_string(),
                cd.reproduction_food_blocked.to_string(),
                cd.reproduction_trend_blocked.to_string(),
                cd.stomach_reproduction_blocked.to_string(),
                cd.reproduction_all_gates_passed_ticks.to_string(),
                cd.predator_starvation_with_stomach_energy.to_string(),
            ]);
            let l = w.carnivore_lineage_json();
            row.extend([l["lineages"].to_string(), l["unknown"].to_string()]);
            row.extend((0..30).map(|b| l["founded_bins"][b].to_string()));
            row.extend([
                w.carnivore_debug.plant_meals.to_string(),
                format!("{:.3}", w.carnivore_debug.plant_energy),
            ]);
            println!("{}", row.join(","));
        }
        if w.tick >= ticks {
            break;
        }
        if let Err(e) = w.step(100) {
            eprintln!("tick {}: {e}", w.tick);
            std::process::exit(2);
        }
    }
}
