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
