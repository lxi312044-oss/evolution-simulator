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
//! Issue #85: UN<n> one body (diet_gene.unified, prey margin n/100; sets no initial
//! carnivores), UC<n> its bite cooldown in Ticks.
//! Issue #87 stage 0: the last columns (`wall_*`) observe the walls of the world.
//! Issue #87 stage 1: WR the opposite edges meet instead of being walls (`world.wrap`).
//! Issue #89: CR<n> dead bodies stay n Ticks as carcasses that hunters eat (needs UN<n>).
//! Issue #90: HF<n> animals with diet value n/100 and above set plants aside while their
//! reserve fraction is 0.3 or more (HR<n>: n/100 instead) and look for prey (needs UN<n>).
//! Issue #91: FS animals fear only hunting strangers with a diet value at least their own
//! (needs UN<n> and KN or KS).
//! Issue #91: CH<n> hunters chasing prey move n/100 times their speed (needs UN<n>).
//! Issue #92: TP<n> / TM<n> resistant eaters keep up to 1 + n/100 times more of toxic plants /
//! prey and carcasses; TR<n> the bonus starts at resistance n/100.
//! STD1201 stands for the standard chosen on 2026-12-01 (Issue #87): the one-body U3 with the
//! edges meeting, the same as config/standard-20261201.json. Other tokens may follow it.
//! STD1202 stands for the standard chosen on 2026-12-02 (Issue #91): STD1201 with fear only of
//! stronger hunters, hunt-first from diet 0.5, carcasses for 1500 Ticks and chasing 1.4 times
//! faster, the same as config/standard-20261202.json.
//! STD1203 stands for the standard chosen on 2026-12-03 (Issue #92): STD1202 with the toxic
//! plant bonus 0.5 from resistance 0.5, the same as config/standard-20261203.json.
//! Issue #88 stage 1: IC the animals present at the start take a red color with the toxic trait
//! and a blue-green one without it; TF<n> offspring flip the toxic trait with probability n/1000.
//! Issue #88 stage 5: IA<n> / IP<n> start with n animals / n plants; IS<n> n soil nutrients per
//! land cell at the start.
//! Issue #88 stage 6: IC40 founder colors by toxic trait at RGB distance ~0.40 (initial condition only).
//! Issue #88 stage 7: TC<n> herbivore toxin synthesis energy cost n per unit (opt-in).
//! A run that fails (for example a conservation check) prints the error to stderr and exits 2.
use sim_core::{
    config::{DietGeneSettings, HerbivoreRiskSettings, TraitFounderColors, UnifiedBodySettings},
    SimulationConfig, World,
};

/// The standard chosen on 2026-12-01 (Issue #87): U3 of Issue #85 with `world.wrap`.
const STD1201: &str =
    "DE_H20_M15_K75_RK_UN20_UC5_UO_UD10_UA10_KB60_KN_PT_PL_PS_PG400_PR20_CP20_CS20_WR";

/// The standard chosen on 2026-12-02 (Issue #91): FHCA of stage 3 (STD1201 with these tokens).
const STD1202_EXTRA: &str = "FS_HF50_CR1500_CH140";

/// The standard chosen on 2026-12-03 (Issue #92): P50 of stage 3 (STD1202 with these tokens).
const STD1203_EXTRA: &str = "TP50_TR50";

fn config_for(arm: &str) -> SimulationConfig {
    let mut c: SimulationConfig = serde_json::from_str(include_str!(
        "../../../config/stage4-standard-20261120.json"
    ))
    .unwrap();
    let tokens: Vec<&str> = arm
        .split('_')
        .flat_map(|t| {
            if t == "STD1201" {
                STD1201.split('_').collect()
            } else if t == "STD1202" {
                STD1201.split('_').chain(STD1202_EXTRA.split('_')).collect()
            } else if t == "STD1203" {
                let std1202 = STD1201.split('_').chain(STD1202_EXTRA.split('_'));
                std1202.chain(STD1203_EXTRA.split('_')).collect()
            } else {
                vec![t]
            }
        })
        .collect();
    for token in tokens {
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
            // G3: carnivores without color learning (as mimicry_goal's NL).
            "NL" => c.animal_toxin.color_learning_enabled = false,
            // Issue #87 stage 1: WR the opposite edges of the world meet (`world.wrap`).
            "WR" => c.world.wrap = true,
            // Issue #89 stage 1: CR<n> dead bodies stay n Ticks as carcasses (needs UN<n>).
            t if t.len() > 2 && &t[..2] == "CR" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("CR<n> needs UN<n>").carcass_ticks = t[2..].parse().unwrap();
            }
            // Issue #92: TP<n> / TM<n> toxic plant / meat bonus n/100; TR<n> its start.
            t if t.len() > 2
                && matches!(&t[..2], "TP" | "TM" | "TR")
                && t[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                let n = f64::from(t[2..].parse::<u32>().unwrap()) / 100.;
                match &t[..2] {
                    "TP" => c.toxin.toxic_plant_bonus = n,
                    "TM" => c.toxin.toxic_meat_bonus = n,
                    _ => c.toxin.toxic_food_bonus_from = n,
                }
            }
            // Issue #91: CH<n> hunters chasing prey move n/100 times their speed.
            t if t.len() > 2 && &t[..2] == "CH" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("CH<n> needs UN<n>").chase_speed_multiplier =
                    f64::from(t[2..].parse::<u32>().unwrap()) / 100.;
            }
            // Issue #88: LX turns the hunters' prey color learning off, with the settings that
            // need it (the control without color avoidance; needs UN<n>). Prey toxins stay.
            "LX" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                let u = u.expect("LX needs UN<n>");
                u.prey_color_learning = false;
                u.prey_memory_separate = false;
                u.prey_learning_gain = 0.;
                u.prey_safe_meal_relief = 0.;
            }
            // Issue #88 stage 1: IC the animals present at the start are red with the toxic
            // trait and blue-green without it (initial condition only).
            "IC" => {
                c.animal_toxin.trait_founder_colors = Some(TraitFounderColors {
                    toxic: [0.80, 0.19, 0.13],
                    non_toxic: [0.25, 0.71, 0.65],
                    spread: 0.05,
                });
            }
            // Issue #88 stage 6: IC40 founder colors by toxic trait at RGB distance ~0.404
            // along the IC red->blue-green axis (initial condition only).
            "IC40" => {
                c.animal_toxin.trait_founder_colors = Some(TraitFounderColors {
                    toxic: [0.80, 0.19, 0.13],
                    non_toxic: [0.56, 0.42, 0.36],
                    spread: 0.05,
                });
            }
            // Issue #88 stage 1: TF<n> offspring take the opposite toxic trait with probability
            // n/1000.
            t if t.len() > 2 && &t[..2] == "TF" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                c.animal_toxin.herbivore_toxic_mutation_probability =
                    f64::from(t[2..].parse::<u32>().unwrap()) / 1000.;
            }
            // Issue #88 stage 7: TC<n> herbivore toxin energy cost n per unit (opt-in).
            t if t.len() > 2 && &t[..2] == "TC" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                c.animal_toxin.herbivore_toxin_energy_per_unit =
                    Some(f64::from(t[2..].parse::<u32>().unwrap()));
            }
            // Issue #88 stage 5: IA<n> n animals at the start, IP<n> n plants at the start, IS<n>
            // n soil nutrients per land cell at the start (initial conditions only).
            t if t.len() > 2
                && matches!(&t[..2], "IA" | "IP" | "IS")
                && t[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                let n: u32 = t[2..].parse().unwrap();
                match &t[..2] {
                    "IA" => c.initial_population.herbivores = n,
                    "IP" => c.initial_population.plants = n,
                    _ => c.plants.initial_soil_nutrients_per_cell = f64::from(n),
                }
            }
            // Issue #93: NH<n> animals below diet value n/100 never start a chase (needs UN<n>).
            t if t.len() > 2 && &t[..2] == "NH" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("NH<n> needs UN<n>").hunt_min_diet =
                    f64::from(t[2..].parse::<u32>().unwrap()) / 100.;
            }
            // Issue #91: FS fear only hunting strangers at least as high in diet value.
            "FS" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("FS needs UN<n>").fear_only_stronger = true;
            }
            // Issue #90: HF<n> hunters from diet value n/100 set plants aside while the reserve
            // fraction is 0.3 or more; HR<n> sets that reserve fraction to n/100 (needs UN<n>).
            t if t.len() > 2
                && (&t[..2] == "HF" || &t[..2] == "HR")
                && t[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                let u = u.expect("HF<n> and HR<n> need UN<n>");
                let n = f64::from(t[2..].parse::<u32>().unwrap()) / 100.;
                if &t[..2] == "HF" {
                    u.hunt_first_diet = n;
                    if u.hunt_first_reserve == 0. {
                        u.hunt_first_reserve = 0.3;
                    }
                } else {
                    u.hunt_first_reserve = n;
                }
            }
            // Issue #85: UN<n> one body with prey margin n/100 (needs DE); UC<n> bite cooldown.
            t if t.len() > 2 && &t[..2] == "UN" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: u32 = t[2..].parse().unwrap();
                c.initial_population.carnivores = 0;
                c.diet_gene.as_mut().expect("UN<n> needs DE").unified = Some(UnifiedBodySettings {
                    prey_margin: f64::from(n) / 100.,
                    ..Default::default()
                });
            }
            t if t.len() > 2 && &t[..2] == "UC" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("UC<n> needs UN<n>").bite_cooldown_ticks = t[2..].parse().unwrap();
            }
            // Issue #85 stage 1b: UO optimal foraging, UD<n> max bite damage n, UA<n> upkeep
            // n/1000 per tick (needs UN<n>); KB<n> kill meal of n energy and n/4 nutrients.
            "UO" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("UO needs UN<n>").optimal_foraging = true;
            }
            // Issue #85 stage 1c: SP prey is any animal of another species (needs UN<n>).
            "SP" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("SP needs UN<n>").prey_other_species = true;
            }
            // Issue #85 stage 1d: SG<n> as SP with a species diet gap n/100 (a); KN prey is
            // any non-kin animal (b). Both need UN<n>.
            t if t.len() > 2 && &t[..2] == "SG" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: f64 = t[2..].parse().unwrap();
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                let u = u.expect("SG<n> needs UN<n>");
                u.prey_other_species = true;
                u.species_diet_gap = n / 100.;
            }
            "KN" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("KN needs UN<n>").prey_non_kin = true;
            }
            // Herbivore counterattack (Issue #54 settings): CA<n> energy n/100, CT<n> strength
            // threshold n/100.
            // PR<n>: prey safe-meal relief n/100 (H1).
            t if t.len() > 2 && &t[..2] == "PR" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("PR<n> needs UN<n>").prey_safe_meal_relief = percent(&t[1..]);
            }
            // PG<n>: prey memory learning gain n (stage 2 F1, needs PS).
            t if t.len() > 2 && &t[..2] == "PG" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                u.expect("PG<n> needs UN<n>").prey_learning_gain = t[2..].parse().unwrap();
            }
            // I2: probability that a child's toxic trait differs from its parent's, n/1000.
            t if t.len() > 2 && &t[..2] == "TF" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: u32 = t[2..].parse().unwrap();
                c.animal_toxin.herbivore_toxic_mutation_probability = f64::from(n) / 1000.;
            }
            // I1: body-color mutation probability (CP<n>) and scale (CS<n>) per channel, n/100.
            t if t.len() > 2
                && matches!(&t[..2], "CP" | "CS")
                && t[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                let v = Some(percent(&t[1..]) as f32);
                if &t[..2] == "CP" {
                    c.herbivores.body_color_mutation_probability = v;
                } else {
                    c.herbivores.body_color_mutation_scale = v;
                }
            }
            t if t.len() > 2 && &t[..2] == "CA" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                c.herbivores.counterattack_energy = percent(&t[1..]);
            }
            t if t.len() > 2 && &t[..2] == "CT" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                c.herbivores.counterattack_strength_threshold = percent(&t[1..]);
            }
            // Issue #85 stage 2: PT prey toxins and counterattack; PL prey color learning.
            // PS: prey colors in a memory of their own (stage 2 B).
            "PT" | "PL" | "PS" => {
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                let u = u.expect("PT / PL / PS need UN<n>");
                match token {
                    "PT" => u.prey_toxins = true,
                    "PL" => u.prey_color_learning = true,
                    _ => u.prey_memory_separate = true,
                }
            }
            t if t.len() > 2
                && matches!(&t[..2], "UD" | "UA")
                && t[2..].bytes().all(|b| b.is_ascii_digit()) =>
            {
                let n: f64 = t[2..].parse().unwrap();
                let u = c.diet_gene.as_mut().and_then(|d| d.unified.as_mut());
                let u = u.expect("UD<n> / UA<n> need UN<n>");
                if &t[..2] == "UD" {
                    u.max_bite_damage = n;
                } else {
                    u.attack_upkeep_per_tick = n / 1000.;
                }
            }
            t if t.len() > 2 && &t[..2] == "KB" && t[2..].bytes().all(|b| b.is_ascii_digit()) => {
                let n: f64 = t[2..].parse().unwrap();
                c.carnivores.kill_bonus_energy = n;
                c.carnivores.kill_bonus_nutrients = n / 4.;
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
/// E1 column groups, in the Issue #76 order.
const GROUPS: [&str; 3] = ["defended", "mimic", "other"];

/// Issue #85 stage 2 (cumulative, by the prey's toxic trait [toxic, non-toxic]) and the
/// number of living animals with the toxic trait.
const STAGE2: [&str; 10] = [
    "uni_seen_toxic",
    "uni_seen_nontoxic",
    "uni_refused_toxic",
    "uni_refused_nontoxic",
    "uni_bites_toxic",
    "uni_bites_nontoxic",
    "uni_toxin_dose",
    "uni_counterattacks",
    "uni_counter_energy",
    "toxic_animals",
];
/// Issue #85 (cumulative): one-body hunting counters.
const UNIFIED: [&str; 13] = [
    "hunt_ticks",
    "bites",
    "kills",
    "meat_nutrients",
    "meat_energy",
    "threat_ticks",
    "plant_energy_l0",
    "plant_energy_l1",
    "plant_energy_l2",
    "meat_energy_l0",
    "meat_energy_l1",
    "meat_energy_l2",
    "upkeep_energy",
];
const RESERVE_BINS: [&str; 3] = ["low", "mid", "high"];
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
    // Issue #85 (cumulative): one-body hunting.
    h.extend(UNIFIED.map(|k| format!("uni_{k}")));
    h.push("animal_species".into());
    h.extend(STAGE2.map(String::from));
    for level in ["l0", "l1", "l2"] {
        for what in ["seen", "refused"] {
            for class in ["toxic", "nontoxic"] {
                h.push(format!("uni_{what}_{level}_{class}"));
            }
        }
    }
    for what in ["harm_known", "hunts_started"] {
        for class in ["toxic", "nontoxic"] {
            h.push(format!("uni_{what}_{class}"));
        }
    }
    for class in ["toxic", "nontoxic"] {
        for source in ["made", "plant"] {
            h.push(format!("uni_dose_{class}_{source}"));
        }
    }
    for what in ["seen", "refused", "bites"] {
        for class in ["strong", "weak"] {
            h.push(format!("uni_{what}_{class}"));
        }
    }
    h.extend(
        [
            "nontoxic_near_toxic_color",
            "nontoxic_toxic_color_distance",
            "toxic_near_nontoxic_color",
            "color_spread",
            "toxic_nontoxic_mean_color_distance",
        ]
        .map(String::from),
    );
    // E1: the Issue #76 mimicry indicators with this world's predators (carnivores, or
    // hunters at diet value 0.3 or above in the one-body world).
    h.push("mim_predators".into());
    for k in ["n", "avoid", "attacks", "exposure"] {
        h.extend(GROUPS.map(|g| format!("mim_{k}_{g}")));
    }
    h.extend(["mim_mimic_share", "mim_mean_distance"].map(String::from));
    for k in ["choice_first", "choice_skipped"] {
        h.extend(GROUPS.map(|g| format!("mim_{k}_{g}")));
    }
    // G3 (observation): kills by group, founder lineages, color variance explained by toxicity.
    h.extend(GROUPS.map(|g| format!("mim_kills_{g}")));
    h.extend(["founder_lineages", "color_toxicity_r2"].map(String::from));
    // H1 (observation): meals without toxin by the prey's toxic trait.
    h.extend(["uni_safe_bites_toxic", "uni_safe_bites_nontoxic"].map(String::from));
    // Stage 3 (observation): living hunters by the founding tick of their lineage (1000-Tick
    // bins, the last holds 30000 and later).
    h.extend((0..31).map(|b| format!("hunter_lineage_k{b}")));
    // Issue #87 stage 0 (observation): the walls. Census [edge band, corner squares, total];
    // cumulative events [edge band, interior, corner squares] (the band includes the corners).
    for what in ["plants", "prey", "predators"] {
        h.extend(["edge", "corner", "total"].map(|z| format!("wall_{what}_{z}")));
    }
    for what in [
        "attacks",
        "kills",
        "prey_births",
        "predator_births",
        "plant_births",
    ] {
        h.extend(["edge", "interior", "corner"].map(|z| format!("wall_{what}_{z}")));
    }
    h.extend(
        [
            "wall_seeds_on_wall",
            "wall_animal_moves",
            "wall_animal_pushes",
            "wall_flee_moves",
            "wall_flee_pushes",
            "wall_animal_turns",
            "wall_carnivore_moves",
            "wall_carnivore_pushes",
            "wall_carnivore_turns",
        ]
        .map(String::from),
    );
    // Issue #87 stage 1 (observation): land cells by where their centre lies.
    for what in ["cells", "soil_n", "detritus_n"] {
        h.extend(["edge", "interior"].map(|z| format!("wall_{what}_{z}")));
    }
    // Issue #89 stage 0 (observation): deaths by cause and toxic trait (cumulative).
    for cause in ["predation", "age", "other"] {
        h.extend(["toxic", "nontoxic"].map(|c| format!("death_{cause}_{c}")));
    }
    // Issue #89 stage 1: carcasses (count now; the rest cumulative, by the dead animal's
    // toxic trait where split).
    h.push("carcass_count".into());
    for what in ["made", "meals", "refused"] {
        h.extend(["toxic", "nontoxic"].map(|c| format!("carcass_{what}_{c}")));
    }
    h.extend(
        [
            "carcass_chosen",
            "carcass_eaten_n",
            "carcass_eaten_e",
            "carcass_dose",
            "carcass_returned_n",
            "carcass_returned_e",
        ]
        .map(String::from),
    );
    // Issue #90 stage 0 (observation): animal-ticks by diet class and by why the animal hunted
    // or did not; of those, ticks it moved to a plant; plant ticks by reserve fraction.
    for what in ["why", "why_plant"] {
        for c in 0..4 {
            h.extend(WHY_NAMES.map(|r| format!("{what}_d{c}_{r}")));
        }
    }
    for c in 0..4 {
        h.extend(["lo", "mid", "hi"].map(|b| format!("plant_reserve_d{c}_{b}")));
    }
    // Issue #90 stages 1 and 3 (observation): energy kept from plants, live prey and carcasses
    // by diet class.
    for what in ["plant_e", "meat_e", "carcass_e"] {
        h.extend((0..4).map(|c| format!("{what}_d{c}")));
    }
    // Issue #91 stage 0 (observation): flee threats, chases, kills, deaths and births by
    // diet class.
    for c in 0..4 {
        h.extend(["weaker", "stronger", "memory"].map(|t| format!("flee_d{c}_{t}")));
    }
    for what in ["flee_targeted", "chase", "kill"] {
        h.extend((0..4).map(|c| format!("{what}_d{c}")));
    }
    for c in 0..4 {
        h.extend(["pred", "age", "other"].map(|t| format!("death_d{c}_{t}")));
    }
    for p in 0..4 {
        h.extend((0..4).map(|c| format!("birth_d{p}_to_d{c}")));
    }
    // Issue #91 stage 1 (observation): catchable chase starts, why chases ended without a
    // kill, and ticks fled while chasing, by diet class.
    h.extend((0..4).map(|c| format!("chase_catch_d{c}")));
    for c in 0..4 {
        h.extend(["counter", "gone", "lost"].map(|t| format!("chase_end_d{c}_{t}")));
    }
    h.extend((0..4).map(|c| format!("chase_fled_d{c}")));
    // Issue #91 stage 3 (observation): kills by the hunter's and the prey's diet class.
    for a in 0..4 {
        h.extend((0..4).map(|b| format!("kill_d{a}_to_d{b}")));
    }
    // Issue #92 stage 0 (observation): resistance sums, plant N eaten and meat E kept by toxin,
    // by diet class.
    for (what, parts) in [
        ("resist", ["t0", "t1"]),
        ("plant_tox_n", ["toxic", "safe"]),
        ("meat_tox_e", ["toxic", "safe"]),
    ] {
        for c in 0..4 {
            h.extend(parts.map(|p| format!("{what}_d{c}_{p}")));
        }
    }
    // Issue #92 (toxic food bonus): N and E kept beyond the usual share, by diet class.
    for what in ["tox_bonus_n", "tox_bonus_e"] {
        h.extend((0..4).map(|c| format!("{what}_d{c}")));
    }
    // Issue #93 stage 0 (observation): energy spent by kind, reproduction gates, the
    // local-plant birth chance, ages at death, and body and state sums, by diet class.
    for c in 0..4 {
        h.extend(COST_NAMES.map(|k| format!("cost_d{c}_{k}")));
    }
    for c in 0..4 {
        h.extend(GATE_NAMES.map(|k| format!("gate_d{c}_{k}")));
    }
    for what in ["food_chance", "food_draws", "death_age"] {
        h.extend((0..4).map(|c| format!("{what}_d{c}")));
    }
    for c in 0..4 {
        h.extend(STATE_NAMES.map(|k| format!("state_d{c}_{k}")));
    }
    // Issue #93 stage 0b (observation): zero-HP deaths by what took the last HP, by diet
    // class; hunters (diet value 0.5 and above) by generation group.
    for c in 0..4 {
        h.extend(["hunger", "toxin", "unknown"].map(|k| format!("zero_d{c}_{k}")));
    }
    for g in HG_NAMES {
        h.push(format!("hg_{g}_ticks"));
        h.extend(WHY_NAMES.map(|w| format!("hg_{g}_why_{w}")));
        h.extend(HG_STATE_NAMES.map(|k| format!("hg_{g}_{k}")));
        h.extend(["gain", "chases", "kills", "births"].map(|k| format!("hg_{g}_{k}")));
        h.extend(HG_DEATH_NAMES.map(|k| format!("hg_{g}_death_{k}")));
        h.extend(["age_at_death_sum", "death_toxin_damage"].map(|k| format!("hg_{g}_{k}")));
    }
    // Issue #88 stage 0 (observation): mimicry groups by toxic trait and color.
    for g in MB_NAMES {
        h.extend(
            [
                "ticks",
                "hunted_ticks",
                "avoid",
                "chased",
                "killed",
                "born",
                "died",
            ]
            .map(|k| format!("mb_{g}_{k}")),
        );
    }
    h.join(",")
}

/// Issue #88 stage 0: mimicry groups (`MB_*`), in their order.
const MB_NAMES: [&str; 7] = [
    "defended",
    "toxic_trait",
    "near0",
    "near1",
    "far0",
    "far1",
    "none",
];

/// Issue #93 stage 0b: generation groups of hunters (`HG_*`), in their order.
const HG_NAMES: [&str; 3] = ["new", "mid", "old"];

/// Issue #93 stage 0b: column names of the hunter body and state sums, in their order.
const HG_STATE_NAMES: [&str; 9] = [
    "value",
    "speed",
    "vision",
    "hp_max",
    "aggression",
    "fear",
    "resistance",
    "reserve",
    "age",
];

/// Issue #93 stage 0b: column names of the hunter death causes, in their order.
const HG_DEATH_NAMES: [&str; 6] = ["by_low", "by_hunter", "age", "hunger", "toxin", "unknown"];

/// Issue #93 stage 0: column names of the `COST_*` kinds, in their order.
const COST_NAMES: [&str; 8] = [
    "basal",
    "move",
    "attack",
    "resist",
    "toxin",
    "injury",
    "offspring",
    "work",
];

/// Issue #93 stage 0: column names of the `GATE_*` reproduction gates, in their order.
const GATE_NAMES: [&str; 11] = [
    "capacity",
    "age",
    "cooldown",
    "hp",
    "energy",
    "satiety",
    "food",
    "body_n",
    "reserve_n",
    "transfer_e",
    "born",
];

/// Issue #93 stage 0: column names of the `state_sum` entries, in their order.
const STATE_NAMES: [&str; 9] = [
    "hp_max",
    "speed",
    "vision",
    "aggression",
    "fear",
    "age",
    "reserve",
    "stomach",
    "hp",
];

/// Issue #90 stage 0: column names of the `WHY_*` reasons, in their order.
const WHY_NAMES: [&str; 8] = [
    "full", "flee", "carcass", "hunt", "noprey", "refused", "graze", "draw",
];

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
    // E1 (observation only): keep the census groups for choice scenes.
    w.enable_mimicry_choice_observation();
    w.enable_risk_observation();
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
            let u = &w.unified.debug;
            row.extend([
                u.hunt_ticks.to_string(),
                u.bites.to_string(),
                u.kills.to_string(),
                format!("{:.3}", u.meat_nutrients),
                format!("{:.3}", u.meat_energy),
                u.threat_ticks.to_string(),
            ]);
            row.extend(u.plant_energy_by_level.map(|e| format!("{e:.3}")));
            row.extend(u.meat_energy_by_level.map(|e| format!("{e:.3}")));
            row.push(format!("{:.3}", u.upkeep_energy));
            // Issue #85 (observation): species with living animals (herbivore body).
            let species: std::collections::BTreeSet<u32> = w
                .animals
                .items
                .iter()
                .filter_map(|a| w.species.species_of(a.id))
                .collect();
            row.push(species.len().to_string());
            row.extend([
                u.prey_seen[0].to_string(),
                u.prey_seen[1].to_string(),
                u.prey_refused[0].to_string(),
                u.prey_refused[1].to_string(),
                u.bites_by_toxicity[0].to_string(),
                u.bites_by_toxicity[1].to_string(),
                format!("{:.4}", u.toxin_dose),
                u.counterattacks.to_string(),
                format!("{:.3}", u.counter_energy),
                w.toxic_animal_count().to_string(),
            ]);
            for level in 0..3 {
                for counts in [u.seen_by_level[level], u.refused_by_level[level]] {
                    row.extend(counts.map(|n| n.to_string()));
                }
            }
            for counts in [u.harm_known, u.hunts_started] {
                row.extend(counts.map(|n| n.to_string()));
            }
            for split in u.dose_split {
                row.extend(split.map(|x| format!("{x:.4}")));
            }
            for counts in [u.seen_strength, u.refused_strength, u.bites_strength] {
                row.extend(counts.map(|n| n.to_string()));
            }
            row.extend(
                w.toxic_color_overlap(0.25)
                    .into_iter()
                    .chain(w.color_spread())
                    .map(|x| x.map_or(String::new(), |x| format!("{x:.4}"))),
            );
            let p = w.predator_mimicry();
            let opt = |x: Option<f64>| x.map_or(String::new(), |x| format!("{x:.6}"));
            row.push(p.predators.to_string());
            row.extend(p.counts.map(|n| n.to_string()));
            row.extend(p.avoided.map(opt));
            row.extend(p.attacks.map(|n| n.to_string()));
            row.extend(p.exposure.map(|n| n.to_string()));
            row.extend([opt(p.mimic_share), opt(p.mean_distance)]);
            row.extend(p.choice_first.map(|n| n.to_string()));
            row.extend(p.choice_skipped.map(|n| n.to_string()));
            row.extend(w.unified.debug.kills_by_group.map(|n| n.to_string()));
            row.push(w.founder_lineages().to_string());
            row.push(opt(w.color_toxicity_r2()));
            row.extend(w.unified.debug.safe_bites.map(|n| n.to_string()));
            row.extend(w.hunter_lineage_histogram().map(|n| n.to_string()));
            let census = w.edge_census();
            for counts in [census.plants, census.prey, census.predators] {
                row.extend(counts.map(|n| n.to_string()));
            }
            let e = &w.edge;
            for zones in [
                e.attacks,
                e.kills,
                e.prey_births,
                e.predator_births,
                e.plant_births,
            ] {
                row.extend(zones.map(|n| n.to_string()));
            }
            row.extend(
                [
                    e.seeds_on_wall,
                    e.animal_moves,
                    e.animal_wall_pushes,
                    e.flee_moves,
                    e.flee_wall_pushes,
                    e.animal_wall_turns,
                    e.carnivore_moves,
                    e.carnivore_wall_pushes,
                    w.carnivore_debug.search_wall_turns,
                ]
                .map(|n| n.to_string()),
            );
            let soil = w.edge_soil();
            row.extend(soil.cells.map(|n| n.to_string()));
            row.extend(
                soil.soil
                    .into_iter()
                    .chain(soil.detritus)
                    .map(|x| format!("{x:.3}")),
            );
            for counts in w.death_causes.by_cause {
                row.extend(counts.map(|n| n.to_string()));
            }
            let k = &w.carcasses;
            row.push(k.items.len().to_string());
            for counts in [k.made, k.meals, k.refused] {
                row.extend(counts.map(|n| n.to_string()));
            }
            row.push(k.chosen.to_string());
            row.extend(
                [k.eaten_n, k.eaten_e, k.dose, k.returned_n, k.returned_e]
                    .map(|x| format!("{x:.4}")),
            );
            let u = &w.unified.debug;
            for counts in u.why.iter().chain(u.why_plant.iter()) {
                row.extend(counts.iter().map(|n| n.to_string()));
            }
            for counts in u.plant_reserve {
                row.extend(counts.map(|n| n.to_string()));
            }
            for e in u
                .plant_energy_by_class
                .iter()
                .chain(&u.meat_energy_by_class)
                .chain(&u.carcass_energy_by_class)
            {
                row.push(format!("{e:.4}"));
            }
            let counts = u.flee_from.iter().flatten();
            let counts = counts.chain(&u.flee_targeted).chain(&u.chase_starts);
            let counts = counts.chain(&u.kills_by_class);
            let counts = counts.chain(u.deaths_by_class.iter().flatten());
            let counts = counts.chain(u.births_by_class.iter().flatten());
            let counts = counts.chain(&u.chase_catchable);
            let counts = counts
                .chain(u.chase_end.iter().flatten())
                .chain(&u.chase_fled);
            let counts = counts.chain(u.kills_matrix.iter().flatten());
            row.extend(counts.map(|n| n.to_string()));
            let sums = u.resistance_sum.iter().flatten();
            let sums = sums.chain(u.plant_eaten_n.iter().flatten());
            let sums = sums.chain(u.meat_toxic_e.iter().flatten());
            let sums = sums.chain(&u.toxic_bonus_n).chain(&u.toxic_bonus_e);
            row.extend(sums.map(|x| format!("{x:.4}")));
            // Issue #93 stage 0 (observation).
            row.extend(u.cost_by_class.iter().flatten().map(|x| format!("{x:.4}")));
            row.extend(u.repro_gate.iter().flatten().map(|n| n.to_string()));
            row.extend(u.repro_food_chance.iter().map(|x| format!("{x:.4}")));
            row.extend(u.repro_food_draws.iter().map(|n| n.to_string()));
            row.extend(u.death_age_sum.iter().map(|n| n.to_string()));
            row.extend(u.state_sum.iter().flatten().map(|x| format!("{x:.4}")));
            // Issue #93 stage 0b (observation).
            row.extend(u.zero_hp_deaths.iter().flatten().map(|n| n.to_string()));
            (0..3).for_each(|g| {
                row.push(u.hg_ticks[g].to_string());
                row.extend(u.hg_why[g].iter().map(|n| n.to_string()));
                row.extend(u.hg_state[g].iter().map(|x| format!("{x:.4}")));
                row.push(format!("{:.4}", u.hg_gain[g]));
                let counts = [u.hg_chases[g], u.hg_kills[g], u.hg_births[g]];
                row.extend(counts.iter().map(|n| n.to_string()));
                row.extend(u.hg_deaths[g].iter().map(|n| n.to_string()));
                row.push(u.hg_death_age[g].to_string());
                row.push(format!("{:.4}", u.hg_death_toxin_damage[g]));
            });
            // Issue #88 stage 0 (observation).
            (0..7).for_each(|g| {
                row.push(u.mb_ticks[g].to_string());
                row.push(u.mb_hunted_ticks[g].to_string());
                row.push(format!("{:.4}", u.mb_avoid[g]));
                row.extend(u.mb_events[g].iter().map(|n| n.to_string()));
            });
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
