//! Issue #83 (opt-in): a hungry carnivore that refuses every prey in sight by color targets
//! the nearest of them anyway.
use super::*;
use crate::SimulationConfig;

/// One carnivore next to one motionless herbivore whose color it learned to avoid.
/// The reserve stays at 30 energy (fraction 0.5, tolerance 0.625 < learned risk 1).
fn fixture(recheck_below: f64) -> World {
    let mut cfg = SimulationConfig {
        seed: 4242,
        ..Default::default()
    };
    cfg.initial_population.plants = 1;
    cfg.initial_population.herbivores = 1;
    cfg.initial_population.carnivores = 1;
    cfg.herbivores.reproduction_enabled = false;
    cfg.herbivores.predator_evasion_enabled = false;
    cfg.carnivores.enabled = true;
    cfg.carnivores.reproduction_enabled = false;
    cfg.carnivores.initial_energy = 30.;
    cfg.carnivores.vision = 20.;
    cfg.carnivores.attack_range = 10.;
    cfg.carnivores.speed = 1.;
    cfg.carnivores.movement_strategy = 0;
    cfg.carnivores.bite_nutrients = 0.1;
    cfg.carnivores.bite_energy = 0.;
    cfg.carnivores.basal_energy_per_tick = 0.;
    cfg.carnivores.movement_energy_per_unit = 0.;
    cfg.carnivores.attack_cooldown_ticks = 0;
    cfg.carnivores.satiety_enabled = false;
    cfg.carnivores.digestion_enabled = false;
    cfg.carnivores.all_bites_to_stomach = false;
    cfg.carnivores.prey_refuge_enabled = false;
    cfg.carnivores.hungry_color_recheck_reserve_energy = recheck_below;
    cfg.animal_toxin.enabled = true;
    cfg.animal_toxin.color_learning_enabled = true;
    cfg.toxin.enabled = true;
    let mut w = World::new(cfg).unwrap();
    let (x, y) = (w.animals.items[0].x, w.animals.items[0].y);
    w.animals.items[0].genes.speed = 0.;
    let width = w.config.world.width;
    w.carnivores[0].x = if x + 3. <= width { x + 3. } else { x - 3. };
    w.carnivores[0].y = y;
    w.learn_counterattack(0, 0, 0.1);
    w
}

#[test]
fn off_by_default_and_not_serialized() {
    let text = serde_json::to_string(&SimulationConfig::default()).unwrap();
    assert!(!text.contains("hungry_color_recheck_reserve_energy"));
    let debug = serde_json::to_string(&CarnivoreDebug::default()).unwrap();
    assert!(!debug.contains("hungry_color_rechecks"));
}

#[test]
fn refused_prey_stays_refused_without_the_recheck() {
    for recheck_below in [0., 20.] {
        let mut w = fixture(recheck_below);
        w.step(5).unwrap();
        assert_eq!(w.carnivore_debug.hunt_attempts, 0, "below {recheck_below}");
        assert_eq!(w.carnivore_debug.hungry_color_rechecks, 0);
        let t: serde_json::Value = serde_json::from_str(&w.animal_toxin_snapshot_json()).unwrap();
        assert!(
            t["color_skips"].as_u64().unwrap() > 0,
            "the prey was never refused"
        );
    }
}

#[test]
fn hungry_carnivore_targets_and_bites_the_refused_prey() {
    let mut w = fixture(40.);
    w.step(5).unwrap();
    assert!(w.carnivore_debug.hungry_color_rechecks > 0);
    assert!(w.carnivore_debug.hunt_attempts > 0);
}

#[test]
fn negative_threshold_is_rejected() {
    let mut cfg = SimulationConfig::default();
    cfg.carnivores.hungry_color_recheck_reserve_energy = -1.;
    assert!(cfg.validate().is_err());
}
