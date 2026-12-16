//! Issue #85 (opt-in, stage 1): one body; animals hunt by their diet value.
use super::*;
use crate::config::{DietGeneSettings, UnifiedBodySettings};
use crate::SimulationConfig;

fn config(margin: f64) -> SimulationConfig {
    let mut cfg = SimulationConfig {
        seed: 8585,
        ..Default::default()
    };
    cfg.initial_population.plants = 10;
    cfg.initial_population.herbivores = 2;
    cfg.initial_population.carnivores = 0;
    cfg.herbivores.carnivore_offspring_probability = 0.;
    cfg.herbivores.reproduction_enabled = false;
    cfg.herbivores.predator_evasion_enabled = true;
    cfg.carnivores.enabled = true;
    cfg.diet_gene = Some(DietGeneSettings {
        effects: true,
        efficiency_exponent: 0.5,
        unified: Some(UnifiedBodySettings {
            prey_margin: margin,
            bite_cooldown_ticks: 20,
            ..Default::default()
        }),
        ..Default::default()
    });
    cfg
}

/// A fast hunter (value 0.95) next to a slow prey (value 0.05). World::step checks
/// conservation every tick, so a run that returns Ok kept N and E balanced.
fn fixture(margin: f64) -> World {
    let mut w = World::new(config(margin)).unwrap();
    let (hunter, prey) = (w.animals.items[0].id, w.animals.items[1].id);
    w.diet_set_value(hunter, 0.95);
    w.diet_set_value(prey, 0.05);
    w.animals.items[0].genes.speed = 4.;
    w.animals.items[1].genes.speed = 0.01;
    let (x, y) = (w.animals.items[1].x, w.animals.items[1].y);
    let width = w.config.world.width;
    w.animals.items[0].x = if x + 3. <= width { x + 3. } else { x - 3. };
    w.animals.items[0].y = y;
    w
}

#[test]
fn off_by_default_and_not_serialized() {
    let text = serde_json::to_string(&DietGeneSettings::default()).unwrap();
    assert!(!text.contains("unified"));
}

#[test]
fn hunter_bites_prey_with_a_lower_value() {
    let mut w = fixture(0.3);
    let hp = w.animals.items[1].hp;
    w.step(30).unwrap();
    let d = &w.unified.debug;
    assert!(d.hunt_ticks > 0, "never hunted");
    assert!(d.bites > 0, "never bit");
    assert!(d.meat_energy > 0. && d.meat_nutrients > 0.);
    let prey = w.animals.items.iter().find(|a| a.genes.speed < 0.1);
    assert!(prey.is_none_or(|p| p.hp < hp), "prey was not hurt");
    assert!(w.carnivores.is_empty(), "no carnivore body with one body");
}

#[test]
fn no_hunting_when_values_are_too_close() {
    let mut w = fixture(0.95);
    w.step(30).unwrap();
    assert_eq!(w.unified.debug.bites, 0);
    assert_eq!(w.unified.debug.hunt_ticks, 0);
}

#[test]
fn unified_needs_effects_and_no_initial_carnivores() {
    let mut cfg = config(0.3);
    cfg.diet_gene.as_mut().unwrap().effects = false;
    assert!(cfg.validate().is_err());
    let mut cfg = config(0.3);
    cfg.initial_population.carnivores = 1;
    assert!(cfg.validate().is_err());
    let mut cfg = config(0.);
    assert!(cfg.validate().is_err());
    cfg = config(0.3);
    assert!(cfg.validate().is_ok());
}

/// Stage 1b fixture: as `fixture`, with a plant on the hunter and stage 1b settings.
fn fixture_1b(set: impl Fn(&mut SimulationConfig)) -> World {
    let mut cfg = config(0.3);
    cfg.herbivores.plant_protection_enabled = false;
    set(&mut cfg);
    let mut w = World::new(cfg).unwrap();
    let (hunter, prey) = (w.animals.items[0].id, w.animals.items[1].id);
    w.diet_set_value(hunter, 0.95);
    w.diet_set_value(prey, 0.05);
    w.animals.items[0].genes.speed = 4.;
    w.animals.items[1].genes.speed = 0.01;
    let (x, y) = (w.animals.items[1].x, w.animals.items[1].y);
    let width = w.config.world.width;
    let hx = if x + 3. <= width { x + 3. } else { x - 3. };
    w.animals.items[0].x = hx;
    w.animals.items[0].y = y;
    w.plants.items[0].x = hx;
    w.plants.items[0].y = y;
    w
}

fn unified_mut(cfg: &mut SimulationConfig) -> &mut UnifiedBodySettings {
    cfg.diet_gene.as_mut().unwrap().unified.as_mut().unwrap()
}

#[test]
fn stage_1b_settings_are_not_serialized_when_off() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    for key in [
        "max_bite_damage",
        "attack_upkeep_per_tick",
        "optimal_foraging",
    ] {
        assert!(!text.contains(key), "{key}");
    }
}

/// Issue #93 (opt-in): an animal below `hunt_min_diet` never starts a chase; at or above it,
/// it hunts as before. The setting is not serialized while unused.
#[test]
fn hunt_min_diet_stops_animals_below_it_from_hunting() {
    let mut below = fixture_1b(|c| unified_mut(c).hunt_min_diet = 0.99);
    below.step(40).unwrap();
    assert_eq!(below.unified.debug.hunt_ticks, 0);
    assert_eq!(below.unified.debug.bites, 0);
    let mut above = fixture_1b(|c| unified_mut(c).hunt_min_diet = 0.9);
    above.step(40).unwrap();
    assert!(above.unified.debug.hunt_ticks > 0, "never hunted");
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("hunt_min_diet"));
}

#[test]
fn bite_damage_scales_with_the_value() {
    let mut w = fixture_1b(|c| unified_mut(c).max_bite_damage = 10.);
    let mut before = w.animals.items[1].hp;
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
        before = w.animals.items[1].hp;
    }
    assert_eq!(w.unified.debug.bites, 1);
    let taken = before - w.animals.items[1].hp;
    // 9.5 HP, or 4.75 against a prey standing its ground (other HP changes are small).
    assert!(
        (taken - 9.5).abs() < 0.5 || (taken - 4.75).abs() < 0.5,
        "took {taken} HP"
    );
}

#[test]
fn upkeep_is_paid_by_the_value() {
    let mut w = fixture_1b(|c| unified_mut(c).attack_upkeep_per_tick = 0.5);
    w.step(3).unwrap();
    let paid = w.unified.debug.upkeep_energy;
    // Hunter 0.95 and prey 0.05 pay up to 0.5 x 1.0 per tick together.
    assert!(paid > 0. && paid <= 3. * 0.5 + 1e-9, "paid {paid}");
}

#[test]
fn optimal_foraging_grazes_when_meat_does_not_pay() {
    let mut w = fixture_1b(|c| {
        unified_mut(c).optimal_foraging = true;
        c.carnivores.bite_energy = 0.0001;
        c.carnivores.kill_bonus_energy = 0.;
        // Slow grazing keeps the plant in sight for the whole test (with no plant in sight,
        // any meat pays more than grazing).
        c.herbivores.feeding_nutrients_per_tick = 0.001;
    });
    w.step(20).unwrap();
    assert_eq!(w.unified.debug.hunt_ticks, 0);
}

#[test]
fn optimal_foraging_hunts_when_meat_pays() {
    let mut w = fixture_1b(|c| {
        let u = unified_mut(c);
        u.optimal_foraging = true;
        u.max_bite_damage = 100.;
        c.carnivores.bite_energy = 50.;
    });
    w.step(20).unwrap();
    assert!(w.unified.debug.hunt_ticks > 0);
    assert!(w.unified.debug.bites > 0);
}

/// Stage 1c fixture: hunter and prey put in the given species numbers.
fn fixture_1c(hunter_species: u32, prey_species: u32) -> World {
    let mut w = fixture_1b(|c| unified_mut(c).prey_other_species = true);
    let (hunter, prey) = (w.animals.items[0].id, w.animals.items[1].id);
    w.species.set_member_for_test(hunter, hunter_species);
    w.species.set_member_for_test(prey, prey_species);
    w
}

#[test]
fn stage_1c_setting_is_not_serialized_when_off() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("prey_other_species"));
}

#[test]
fn another_species_may_be_hunted() {
    let mut w = fixture_1c(0, 1);
    w.step(30).unwrap();
    assert!(w.unified.debug.hunt_ticks > 0);
    assert!(w.unified.debug.bites > 0);
}

#[test]
fn the_same_species_is_not_hunted_whatever_the_values() {
    let mut w = fixture_1c(0, 0);
    w.step(30).unwrap();
    assert_eq!(w.unified.debug.hunt_ticks, 0);
    assert_eq!(w.unified.debug.bites, 0);
}

/// Stage 1d (a): same ranked species, with the given values and diet gap.
fn fixture_1d_a(hunter_value: f64, prey_value: f64, gap: f64) -> World {
    let mut w = fixture_1b(|c| {
        let u = unified_mut(c);
        u.prey_other_species = true;
        u.species_diet_gap = gap;
    });
    let (hunter, prey) = (w.animals.items[0].id, w.animals.items[1].id);
    w.diet_set_value(hunter, hunter_value);
    w.diet_set_value(prey, prey_value);
    w.species.set_member_for_test(hunter, 0);
    w.species.set_member_for_test(prey, 0);
    w
}

#[test]
fn stage_1d_settings_are_not_serialized_when_off() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("species_diet_gap") && !text.contains("prey_non_kin"));
}

#[test]
fn a_diet_gap_makes_another_species_within_a_ranked_species() {
    let mut w = fixture_1d_a(0.95, 0.05, 0.2);
    w.step(30).unwrap();
    assert!(
        w.unified.debug.bites > 0,
        "values 0.9 apart should be hunted"
    );
    let mut w = fixture_1d_a(0.95, 0.85, 0.2);
    w.step(30).unwrap();
    assert_eq!(
        w.unified.debug.hunt_ticks, 0,
        "values 0.1 apart are the same species"
    );
}

/// Stage 1d (b): kin recognition, with the prey optionally a child of the hunter.
fn fixture_1d_b(child: bool) -> World {
    let mut w = fixture_1b(|c| unified_mut(c).prey_non_kin = true);
    let (hunter, prey) = (w.animals.items[0].id, w.animals.items[1].id);
    if child {
        w.unified_set_parent_for_test(prey, hunter);
    }
    w
}

#[test]
fn b_kin_is_not_hunted_and_strangers_are() {
    let mut w = fixture_1d_b(true);
    w.step(30).unwrap();
    assert_eq!(w.unified.debug.hunt_ticks, 0, "a child is not prey");
    let mut w = fixture_1d_b(false);
    w.step(30).unwrap();
    assert!(w.unified.debug.bites > 0, "a stranger is prey");
}

#[test]
fn kin_and_species_rules_are_exclusive() {
    let mut cfg = config(0.3);
    let u = unified_mut(&mut cfg);
    u.prey_non_kin = true;
    u.prey_other_species = true;
    assert!(cfg.validate().is_err());
    let mut cfg = config(0.3);
    unified_mut(&mut cfg).species_diet_gap = 0.2;
    assert!(cfg.validate().is_err(), "the gap needs prey_other_species");
}

/// Stage 2: the stage 1b fixture with prey toxins and, optionally, prey color learning.
fn fixture_2(learning: bool, set: impl Fn(&mut SimulationConfig)) -> World {
    fixture_1b(|c| {
        c.herbivores.color_learning_enabled = true;
        let u = unified_mut(c);
        u.prey_toxins = true;
        u.prey_color_learning = learning;
        set(c);
    })
}

#[test]
fn stage_2_settings_are_not_serialized_when_off() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("prey_toxins") && !text.contains("prey_color_learning"));
    assert!(!text.contains("prey_memory_separate") && !text.contains("prey_learning_gain"));
    assert!(!text.contains("prey_safe_meal_relief"));
}

#[test]
fn a_bite_moves_the_prey_toxin_to_the_hunter() {
    let mut w = fixture_2(false, |_| {});
    w.animals.items[1].toxin_load = 5.;
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    assert!(w.unified.debug.bites > 0);
    assert!(w.unified.debug.toxin_dose > 0., "no toxin moved");
    assert!(w.animals.items[0].lifetime_toxin_dose > 0.);
    let id = w.animals.items[0].id;
    assert!(
        !w.plant_color_learning.contains_key(&id),
        "no memory without learning"
    );
}

#[test]
fn with_learning_the_dose_is_remembered_with_the_prey_color() {
    let mut w = fixture_2(true, |_| {});
    w.animals.items[1].toxin_load = 5.;
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    let id = w.animals.items[0].id;
    assert!(w.plant_color_learning.contains_key(&id), "no memory");
}

#[test]
fn with_learning_a_harmful_prey_color_is_skipped() {
    let mut w = fixture_2(true, |_| {});
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.plant_color_learning
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.1);
    w.step(20).unwrap();
    assert!(w.unified.debug.prey_refused[0] + w.unified.debug.prey_refused[1] > 0);
    assert_eq!(w.unified.debug.bites, 0);
}

#[test]
fn a_strong_prey_counterattacks() {
    let mut w = fixture_2(false, |c| {
        c.herbivores.counterattack_energy = 1.;
        c.herbivores.counterattack_strength_threshold = 0.1;
    });
    w.animals.items[1].genes.aggression = 1.;
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    assert!(w.unified.debug.counterattacks > 0);
    assert!(w.unified.debug.counter_energy > 0.);
}

#[test]
fn a_separate_prey_memory_needs_prey_color_learning() {
    let mut cfg = config(0.3);
    cfg.herbivores.color_learning_enabled = true;
    let u = unified_mut(&mut cfg);
    u.prey_toxins = true;
    u.prey_memory_separate = true;
    assert!(cfg.validate().is_err());
    unified_mut(&mut cfg).prey_color_learning = true;
    assert!(cfg.validate().is_ok());
}

/// Stage 2 B: the stage 2 fixture with prey colors in a memory of their own.
fn fixture_2b() -> World {
    fixture_2(true, |c| unified_mut(c).prey_memory_separate = true)
}

#[test]
fn with_a_separate_memory_the_prey_color_goes_to_the_prey_memory() {
    let mut w = fixture_2b();
    w.animals.items[1].toxin_load = 5.;
    let color = super::animal_toxin::visible_color(w.animals.items[1].genes.body_color);
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    assert!(w.unified.debug.toxin_dose > 0.);
    let id = w.animals.items[0].id;
    let prey_memory = w.unified.prey_memory.get(&id).expect("no prey memory");
    assert!(
        !prey_memory.ingest_effect(color).0,
        "prey color not in the prey memory"
    );
    assert!(
        w.plant_color_learning
            .get(&id)
            .is_none_or(|m| m.ingest_effect(color).0),
        "prey color in the plant memory"
    );
}

#[test]
fn with_a_separate_memory_plant_harm_does_not_stop_hunting() {
    let mut w = fixture_2b();
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.plant_color_learning
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.1);
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    assert!(w.unified.debug.bites > 0, "plant harm stopped the hunt");
}

#[test]
fn with_a_separate_memory_prey_harm_stops_hunting() {
    let mut w = fixture_2b();
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.unified
        .prey_memory
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.1);
    w.step(20).unwrap();
    assert!(w.unified.debug.prey_refused[0] + w.unified.debug.prey_refused[1] > 0);
    assert_eq!(w.unified.debug.bites, 0);
}

/// E1: share of hunters refusing each animal's color, weighted back to refusals.
fn refusals(w: &World) -> f64 {
    let p = w.predator_mimicry();
    (0..3)
        .map(|g| p.avoided[g].unwrap_or(0.) * p.counts[g] as f64)
        .sum()
}

#[test]
fn predator_mimicry_counts_hunters_refusing_a_prey_color() {
    let mut w = fixture_2(true, |_| {});
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    assert_eq!(w.predator_mimicry().predators, 1);
    assert!(refusals(&w).abs() < 1e-12);
    w.plant_color_learning
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.1);
    assert!((refusals(&w) - 1.).abs() < 1e-9);
}

#[test]
fn predator_mimicry_without_prey_learning_avoids_nothing() {
    let mut w = fixture_2(false, |_| {});
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.plant_color_learning
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.1);
    assert!(refusals(&w).abs() < 1e-12);
}

#[test]
fn a_prey_learning_gain_needs_a_separate_prey_memory() {
    let mut cfg = config(0.3);
    cfg.herbivores.color_learning_enabled = true;
    let u = unified_mut(&mut cfg);
    u.prey_toxins = true;
    u.prey_color_learning = true;
    u.prey_learning_gain = 400.;
    assert!(cfg.validate().is_err());
    unified_mut(&mut cfg).prey_memory_separate = true;
    assert!(cfg.validate().is_ok());
    unified_mut(&mut cfg).prey_learning_gain = 20000.;
    assert!(cfg.validate().is_err());
}

/// F1: learned risk for a prey color after one tick of toxin damage, with gain `gain`.
fn risk_after_damage(gain: f64) -> f64 {
    let mut w = fixture_2(true, |c| {
        c.toxin.enabled = true;
        c.toxin.damage_threshold = 0.1;
        c.toxin.hp_damage_per_excess_unit = 0.01;
        let u = unified_mut(c);
        u.prey_memory_separate = true;
        u.prey_learning_gain = gain;
    });
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.unified
        .prey_memory
        .entry(hunter)
        .or_default()
        .ingest(color, 0, 5.);
    w.animals.items[0].toxin_load = 5.;
    w.step(1).unwrap();
    w.unified.prey_memory[&hunter].color_risk(color)
}

#[test]
fn a_prey_learning_gain_strengthens_toxin_harm_in_the_prey_memory() {
    let base = risk_after_damage(0.);
    let strong = risk_after_damage(400.);
    assert!(base > 0., "no harm learned");
    assert!(strong > 100. * base, "gain not applied: {base} -> {strong}");
}

#[test]
fn founder_lineages_start_with_one_per_animal() {
    let w = fixture_2(true, |_| {});
    assert_eq!(w.founder_lineages(), 2);
}

#[test]
fn prey_safe_meal_relief_needs_toxins_and_learning() {
    let mut cfg = config(0.3);
    cfg.herbivores.color_learning_enabled = true;
    unified_mut(&mut cfg).prey_safe_meal_relief = 0.5;
    assert!(cfg.validate().is_err());
    let u = unified_mut(&mut cfg);
    u.prey_toxins = true;
    u.prey_color_learning = true;
    assert!(cfg.validate().is_ok());
    unified_mut(&mut cfg).prey_safe_meal_relief = 1.5;
    assert!(cfg.validate().is_err());
}

/// H1: learned risk for the prey's color after the first bite, starting from a small harm
/// that still allows the hunt, with safe-meal relief `relief`.
fn risk_after_safe_bite(relief: f64) -> f64 {
    let mut w = fixture_2(true, |c| {
        let u = unified_mut(c);
        u.prey_memory_separate = true;
        u.prey_safe_meal_relief = relief;
    });
    let (hunter, color) = (
        w.animals.items[0].id,
        super::animal_toxin::visible_color(w.animals.items[1].genes.body_color),
    );
    w.unified
        .prey_memory
        .entry(hunter)
        .or_default()
        .observe_injury(color, 0.02);
    for _ in 0..40 {
        w.step(1).unwrap();
        if w.unified.debug.bites > 0 {
            break;
        }
    }
    assert!(w.unified.debug.bites > 0, "no bite");
    assert!(w.unified.debug.safe_bites[0] + w.unified.debug.safe_bites[1] > 0);
    w.unified.prey_memory[&hunter].color_risk(color)
}

#[test]
fn a_safe_meal_lowers_the_learned_risk_of_the_prey_color() {
    let without = risk_after_safe_bite(0.);
    let with = risk_after_safe_bite(0.5);
    assert!(without > 0.);
    assert!(
        with < 0.6 * without,
        "relief not applied: {without} -> {with}"
    );
}

/// Issue #89: carcasses; off by default and not written out.
#[test]
fn carcasses_are_off_and_not_serialized_by_default() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("carcass_ticks"));
    let mut w = fixture(0.3);
    w.animals.items[1].hp = 0.;
    w.step(1).unwrap();
    assert!(w.carcasses.items.is_empty());
    assert_eq!(w.carcasses.made, [0, 0]);
}

/// A death leaves a carcass holding the body's N and E; it returns to the soil and heat over
/// `carcass_ticks` Ticks (World::step checks conservation every Tick).
#[test]
fn a_death_leaves_a_carcass_that_returns_to_the_soil() {
    let mut w = fixture_1b(|c| unified_mut(c).carcass_ticks = 10);
    // Nobody hunts: both animals graze.
    let hunter = w.animals.items[0].id;
    w.diet_set_value(hunter, 0.05);
    w.animals.items[1].hp = 0.;
    w.step(1).unwrap();
    assert_eq!(w.carcasses.items.len(), 1);
    assert_eq!(
        w.death_causes.by_cause[2][0] + w.death_causes.by_cause[2][1],
        1
    );
    let account = w.carcasses.items[0].account;
    let n = w.resources.nutrient_balance(account).unwrap();
    let e = w.resources.energy_balance(account).unwrap();
    assert!(n > 0. && e > 0., "the carcass holds the body");
    w.step(10).unwrap();
    assert!(
        w.carcasses.items.is_empty(),
        "the carcass did not return to the soil"
    );
    assert!((w.carcasses.returned_n - n).abs() < 1e-9 * n.max(1.) + 1e-6);
    assert_eq!(w.resources.nutrient_balance(account).unwrap(), 0.);
    assert_eq!(w.resources.energy_balance(account).unwrap(), 0.);
}

/// A hunter eats a carcass: its toxin passes in proportion to the N eaten and the color is
/// learned in the prey memory, as from live prey.
#[test]
fn a_hunter_eats_a_carcass_and_learns_its_toxin() {
    let mut w = fixture_2(true, |c| {
        let u = unified_mut(c);
        u.prey_memory_separate = true;
        u.carcass_ticks = 100;
    });
    let color = super::animal_toxin::visible_color(w.animals.items[1].genes.body_color);
    w.animals.items[1].toxin_load = 5.;
    w.animals.items[1].hp = 0.;
    w.step(1).unwrap();
    assert_eq!(w.carcasses.items.len(), 1);
    for _ in 0..60 {
        w.step(1).unwrap();
        if w.carcasses.meals[0] + w.carcasses.meals[1] > 0 && w.carcasses.dose > 0. {
            break;
        }
    }
    assert!(
        w.carcasses.meals[0] + w.carcasses.meals[1] > 0,
        "never ate the carcass"
    );
    assert!(w.carcasses.dose > 0., "no toxin from the carcass");
    assert!(w.carcasses.eaten_n > 0. || w.carcasses.eaten_e > 0.);
    let hunter = &w.animals.items[0];
    assert!(hunter.lifetime_toxin_dose > 0.);
    let memory = w
        .unified
        .prey_memory
        .get(&hunter.id)
        .expect("no prey memory");
    assert!(
        !memory.ingest_effect(color).0,
        "the carcass color was not learned"
    );
}

/// Issue #90 stage 0 (observation): every hunting tick is counted as a hunt, and every tick
/// spent going to a plant is counted once by reserve.
#[test]
fn why_counts_match_hunts_and_plant_ticks() {
    use super::unified::{WHY_COUNT, WHY_HUNT};
    let mut w = fixture(0.3);
    w.step(60).unwrap();
    let d = &w.unified.debug;
    assert!(d.hunt_ticks > 0, "never hunted");
    let hunts: u64 = d.why.iter().map(|c| c[WHY_HUNT]).sum();
    assert_eq!(hunts, d.hunt_ticks);
    assert!(
        d.why[3][WHY_HUNT] > 0,
        "the 0.95 hunter is not in the top class"
    );
    let plant: u64 = d.why_plant.iter().flatten().sum();
    let by_reserve: u64 = d.plant_reserve.iter().flatten().sum();
    assert_eq!(plant, by_reserve);
    for c in 0..4 {
        for r in 0..WHY_COUNT {
            assert!(d.why_plant[c][r] <= d.why[c][r]);
        }
    }
    assert!(
        d.why.iter().flatten().sum::<u64>() > hunts,
        "the prey was never counted"
    );
}

/// Issue #90 (opt-in): a hunter at or above `hunt_first_diet` does not go to plants while its
/// reserve fraction is at least `hunt_first_reserve`; an animal below it still grazes. Off by
/// default and not written into the config.
#[test]
fn hunt_first_sets_plants_aside_until_the_reserve_is_low() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("hunt_first"));
    let run = |diet: f64| {
        // Values too close to hunt each other: both can only graze.
        let mut cfg = config(0.95);
        cfg.initial_population.plants = 400;
        let u = cfg.diet_gene.as_mut().unwrap().unified.as_mut().unwrap();
        u.hunt_first_diet = diet;
        u.hunt_first_reserve = if diet > 0. { 0.3 } else { 0. };
        let mut w = World::new(cfg).unwrap();
        let (a, b) = (w.animals.items[0].id, w.animals.items[1].id);
        w.diet_set_value(a, 0.95);
        w.diet_set_value(b, 0.05);
        w.step(100).unwrap();
        w.unified.debug.clone()
    };
    let off = run(0.);
    assert!(
        off.why_plant[3].iter().sum::<u64>() > 0,
        "the 0.95 animal never went to a plant"
    );
    let on = run(0.7);
    assert_eq!(on.plant_reserve[3][1] + on.plant_reserve[3][2], 0);
    assert!(
        on.why_plant[0].iter().sum::<u64>() > 0,
        "the 0.05 animal stopped grazing"
    );
    let mut cfg = config(0.3);
    cfg.diet_gene
        .as_mut()
        .unwrap()
        .unified
        .as_mut()
        .unwrap()
        .hunt_first_diet = 1.5;
    assert!(World::new(cfg).is_err());
}

/// Issue #91 stage 0 (observation): kills and deaths by diet class add up to their totals, and
/// the top-class hunter's chases are counted.
#[test]
fn class_counts_add_up_to_the_totals() {
    let mut w = fixture(0.3);
    w.step(200).unwrap();
    let d = &w.unified.debug;
    assert!(
        d.chase_starts[3] > 0,
        "the 0.95 hunter never started a chase"
    );
    assert_eq!(d.kills_by_class.iter().sum::<u64>(), d.kills);
    let deaths: u64 = w.death_causes.by_cause.iter().flatten().sum();
    assert_eq!(d.deaths_by_class.iter().flatten().sum::<u64>(), deaths);
    // Issue #91 stage 1: catchable starts are some of the starts.
    for c in 0..4 {
        assert!(d.chase_catchable[c] <= d.chase_starts[c]);
        // Issue #91 stage 3: each hunter class's kills are split by the prey's class.
        assert_eq!(d.kills_matrix[c].iter().sum::<u64>(), d.kills_by_class[c]);
    }
}

/// Issue #93 stage 0 (observation): the new counters agree with totals kept elsewhere: the basal
/// energy, the births, the energy given to offspring, and the body summed over animal-ticks.
#[test]
fn carnivore_counters_agree_with_the_totals() {
    use super::unified::{COST_BASAL, COST_OFFSPRING, GATE_BORN};
    let mut cfg = config(0.3);
    cfg.herbivores.reproduction_enabled = true;
    let mut w = World::new(cfg).unwrap();
    w.step(200).unwrap();
    let d = &w.unified.debug;
    let basal: f64 = d.cost_by_class.iter().map(|c| c[COST_BASAL]).sum();
    assert!(basal > 0., "no basal energy was counted");
    let kept = w.diagnostics.herbivore_basal_e;
    assert!((basal - kept).abs() <= 1e-9 * kept, "{basal} vs {kept}");
    let checks: u64 = d.repro_gate.iter().flatten().sum();
    assert!(checks > 0, "no reproduction check was counted");
    let born: u64 = d.repro_gate.iter().map(|g| g[GATE_BORN]).sum();
    assert_eq!(born, d.births_by_class.iter().flatten().sum::<u64>());
    let given: f64 = d.cost_by_class.iter().map(|c| c[COST_OFFSPRING]).sum();
    let expected = born as f64 * w.config.herbivores.offspring_energy;
    assert!((given - expected).abs() <= 1e-9 * expected.max(1.));
    let ticks: u64 = d.why.iter().flatten().sum();
    let hp: f64 = d.state_sum.iter().map(|s| s[0]).sum();
    assert!(ticks > 0 && (20. ..=200.).contains(&(hp / ticks as f64)));
}

/// Issue #93 stage 0b (observation): zero-HP deaths split by what took the last HP add up to the
/// other HP deaths, and the hunter generation groups add up to the hunter classes.
#[test]
fn hunter_generation_counts_add_up() {
    use super::unified::{HG_MID, HG_OLD};
    let mut w = fixture(0.3);
    w.step(200).unwrap();
    let d = &w.unified.debug;
    for c in 0..4 {
        assert_eq!(
            d.zero_hp_deaths[c].iter().sum::<u64>(),
            d.deaths_by_class[c][2]
        );
    }
    let hunter_ticks: u64 = d.why[2..].iter().flatten().sum();
    assert!(hunter_ticks > 0, "no hunter tick was counted");
    assert_eq!(d.hg_ticks.iter().sum::<u64>(), hunter_ticks);
    let hunter_chases = d.chase_starts[2] + d.chase_starts[3];
    assert!(hunter_chases > 0, "the 0.95 hunter never started a chase");
    assert_eq!(d.hg_chases.iter().sum::<u64>(), hunter_chases);
    let hunter_kills = d.kills_by_class[2] + d.kills_by_class[3];
    assert_eq!(d.hg_kills.iter().sum::<u64>(), hunter_kills);
    let hunter_deaths: u64 = d.deaths_by_class[2..].iter().flatten().sum();
    assert_eq!(d.hg_deaths.iter().flatten().sum::<u64>(), hunter_deaths);
    let hunter_births: u64 = d.births_by_class[2..].iter().flatten().sum();
    assert_eq!(d.hg_births.iter().sum::<u64>(), hunter_births);
    // An animal of the start counts as the first generation.
    assert_eq!(d.hg_ticks[HG_MID] + d.hg_ticks[HG_OLD], 0);
}

/// Issue #88 stage 0 (observation): the mimicry groups by toxic trait and color hold every
/// animal-tick of the census, and their events stay within the totals.
#[test]
fn mimicry_groups_hold_every_census_tick() {
    use super::unified::{MB_CHASED, MB_KILLED};
    let mut w = fixture(0.3);
    w.step(300).unwrap();
    let census: u64 = w.predator_mimicry().exposure.iter().sum();
    let d = &w.unified.debug;
    assert!(census > 0, "no census was taken");
    assert_eq!(d.mb_ticks.iter().sum::<u64>(), census);
    let chased: u64 = d.mb_events.iter().map(|e| e[MB_CHASED]).sum();
    assert!(chased <= d.chase_starts.iter().sum::<u64>());
    let killed: u64 = d.mb_events.iter().map(|e| e[MB_KILLED]).sum();
    assert!(killed <= d.kills_by_class.iter().sum::<u64>());
}

/// Issue #91 (opt-in): with `fear_only_stronger`, a hunting stranger with a lower diet value is
/// no threat; one with a higher value still is. Off by default and not written into the config.
#[test]
fn fear_only_stronger_ignores_lower_hunters() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("fear_only_stronger"));
    let threat = |only_stronger: bool, high_hunts: bool| {
        let mut w = fixture_1b(|c| {
            let u = unified_mut(c);
            u.prey_non_kin = true;
            u.fear_only_stronger = only_stronger;
        });
        // Index 0 is the 0.95 animal, index 1 the 0.05 animal, 3 apart.
        let (high, low) = (w.animals.items[0].id, w.animals.items[1].id);
        let (hunter, watcher) = if high_hunts { (high, 1) } else { (low, 0) };
        let prey = if high_hunts { low } else { high };
        w.unified_set_chase_for_test(hunter, prey);
        w.unified_begin_tick();
        let u = w.unified_settings().unwrap();
        let (x, y) = (w.animals.items[watcher].x, w.animals.items[watcher].y);
        w.unified_threat(watcher, x, y, 55., &u).is_some()
    };
    assert!(
        threat(false, false),
        "without the setting, the 0.95 animal fears the 0.05 one"
    );
    assert!(!threat(true, false), "with it, a lower hunter is no threat");
    assert!(
        threat(false, true) && threat(true, true),
        "a higher hunter is a threat either way"
    );
}

/// Issue #91 (opt-in): with `chase_speed_multiplier`, a hunter chasing prey covers more ground
/// per tick. Off by default and not written into the config; out-of-range values are refused.
#[test]
fn chase_speed_multiplier_speeds_up_the_chase() {
    let text = serde_json::to_string(&UnifiedBodySettings::default()).unwrap();
    assert!(!text.contains("chase_speed_multiplier"));
    let travelled = |multiplier: f64| {
        let mut w = fixture_1b(|c| unified_mut(c).chase_speed_multiplier = multiplier);
        // Put the hunter 60 away from the slow prey, where it can see it.
        let (x, y) = (w.animals.items[1].x, w.animals.items[1].y);
        let width = w.config.world.width;
        let hx = if x + 60. <= width { x + 60. } else { x - 60. };
        w.animals.items[0].x = hx;
        w.animals.items[0].y = y;
        w.animals.items[0].genes.vision = 100.;
        w.step(5).unwrap();
        assert!(w.unified.debug.hunt_ticks > 0, "the hunter never chased");
        (w.animals.items[0].x - hx).abs()
    };
    let (off, on) = (travelled(0.), travelled(2.));
    assert!(on > off * 1.5, "chasing at 2x covered {on}, at 1x {off}");
    let mut cfg = config(0.3);
    unified_mut(&mut cfg).chase_speed_multiplier = 0.5;
    assert!(cfg.validate().is_err());
}

/// Issue #92 (opt-in): with `toxic_plant_bonus`, a fully resistant animal keeps a larger share
/// of the toxic plants it eats; nothing is created (the step checks conservation). Off by
/// default and not written into the config; out-of-range values are refused.
#[test]
fn toxic_plant_bonus_keeps_more_of_toxic_plants() {
    let text = serde_json::to_string(&crate::config::ToxinSettings::default()).unwrap();
    assert!(!text.contains("toxic_plant_bonus") && !text.contains("toxic_food_bonus_from"));
    let run = |bonus: f64| {
        // Values too close to hunt each other: both only graze, and every plant is toxic.
        let mut cfg = config(0.95);
        cfg.initial_population.plants = 400;
        cfg.toxin.enabled = true;
        cfg.toxin.resistance_enabled = true;
        cfg.toxin.toxic_plant_bonus = bonus;
        cfg.toxin.toxic_food_bonus_from = 0.5;
        let mut w = World::new(cfg).unwrap();
        for a in &mut w.animals.items {
            a.genes.toxin_resistance = 1.;
            a.genes.typed_resistance = [1.; 16];
        }
        let (a, b) = (w.animals.items[0].id, w.animals.items[1].id);
        w.diet_set_value(a, 0.95);
        w.diet_set_value(b, 0.05);
        w.step(100).unwrap();
        let share = w.diagnostics.herbivore_absorbed_n / w.diagnostics.plant_consumed_n;
        (share, w.unified.debug.toxic_bonus_n.iter().sum::<f64>())
    };
    let (off_share, off_bonus) = run(0.);
    let (on_share, on_bonus) = run(0.25);
    assert_eq!(off_bonus, 0.);
    assert!(on_bonus > 0., "no bonus was kept");
    assert!(on_share > off_share, "kept share {on_share} vs {off_share}");
    let mut cfg = config(0.3);
    cfg.toxin.toxic_food_bonus_from = 1.;
    assert!(cfg.validate().is_err());
}
