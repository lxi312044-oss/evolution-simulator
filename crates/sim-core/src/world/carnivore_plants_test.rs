//! Issue #83 (opt-in): carnivores eating plants.
use super::*;
use crate::config::DietGeneSettings;
use crate::SimulationConfig;

/// One slow carnivore (0.01 per tick; speed must be positive) standing on a plant, no
/// herbivores. World::step checks conservation every tick, so a run that returns Ok kept N
/// and E balanced.
fn fixture(gain: f64, toxic_plants: bool) -> World {
    let mut cfg = SimulationConfig {
        seed: 4343,
        ..Default::default()
    };
    cfg.initial_population.plants = 40;
    cfg.initial_population.herbivores = 0;
    cfg.initial_population.carnivores = 1;
    cfg.herbivores.carnivore_offspring_probability = 0.;
    cfg.herbivores.plant_protection_enabled = false;
    cfg.carnivores.enabled = true;
    cfg.carnivores.reproduction_enabled = false;
    cfg.carnivores.speed = 0.01;
    cfg.carnivores.movement_strategy = 0;
    cfg.carnivores.satiety_enabled = false;
    cfg.carnivores.digestion_enabled = false;
    cfg.carnivores.all_bites_to_stomach = false;
    cfg.toxin.enabled = toxic_plants;
    cfg.diet_gene = Some(DietGeneSettings {
        effects: true,
        initial_carnivore: 0.6,
        initial_spread: 0.,
        efficiency_exponent: 0.5,
        carnivore_plant_gain: gain,
        ..Default::default()
    });
    let mut w = World::new(cfg).unwrap();
    for p in &mut w.plants.items {
        p.produces_toxin = toxic_plants;
    }
    w.carnivores[0].x = w.plants.items[0].x;
    w.carnivores[0].y = w.plants.items[0].y;
    w
}

#[test]
fn off_by_default_and_not_serialized() {
    let text = serde_json::to_string(&DietGeneSettings::default()).unwrap();
    assert!(!text.contains("carnivore_plant_gain"));
    let debug = serde_json::to_string(&CarnivoreDebug::default()).unwrap();
    assert!(!debug.contains("plant_meals") && !debug.contains("plant_energy"));
}

#[test]
fn no_plant_meals_without_the_gain() {
    let mut w = fixture(0., false);
    w.step(5).unwrap();
    assert_eq!(w.carnivore_debug.plant_meals, 0);
}

#[test]
fn carnivore_eats_a_plant_within_reach_and_keeps_a_fraction() {
    let mut w = fixture(0.5, false);
    w.step(5).unwrap();
    let d = &w.carnivore_debug;
    assert!(d.plant_meals > 0, "no plant meal");
    assert!(d.plant_energy > 0. && d.plant_nutrients > 0.);
    // Kept at most 0.5 x (1 - 0.6)^0.5 of 0.35 N per meal.
    let per_meal = 0.5 * 0.4_f64.sqrt() * w.config.herbivores.feeding_nutrients_per_tick;
    assert!(d.plant_nutrients <= d.plant_meals as f64 * per_meal + 1e-9);
}

#[test]
fn toxic_plants_are_not_eaten() {
    let mut w = fixture(0.5, true);
    w.step(5).unwrap();
    assert_eq!(w.carnivore_debug.plant_meals, 0);
}

#[test]
fn gain_above_one_is_rejected() {
    let mut cfg = SimulationConfig::default();
    cfg.herbivores.carnivore_offspring_probability = 0.;
    cfg.carnivores.enabled = true;
    cfg.diet_gene = Some(DietGeneSettings {
        carnivore_plant_gain: 1.5,
        ..Default::default()
    });
    assert!(cfg.validate().is_err());
}
