//! Issue #87 stage 1 (opt-in): a world whose opposite edges meet (`world.wrap`).
use crate::{SimulationConfig, World};

/// The current standard world, shrunk, with the edges meeting.
fn small(wrap: bool) -> World {
    let mut c: SimulationConfig = serde_json::from_str(include_str!(
        "../../../../config/stage4-standard-20261120.json"
    ))
    .unwrap();
    c.world.width = 600.;
    c.world.height = 600.;
    c.world.land_columns = 12;
    c.world.land_rows = 12;
    c.world.wrap = wrap;
    c.initial_population.plants = 300;
    c.initial_population.herbivores = 60;
    World::new(c).unwrap()
}

/// A plant just across the seam is found only when the edges meet.
#[test]
fn plants_are_seen_across_the_seam() {
    for wrap in [false, true] {
        let mut w = small(wrap);
        w.plants.items[0].x = 3.;
        w.plants.items[0].y = 300.;
        w.plant_grid.rebuild(&w.plants);
        let found = w
            .plant_grid
            .nearest_where(&w.plants, 595., 300., 30., |i| i == 0);
        assert_eq!(found.is_some(), wrap);
        let counted = w.plant_grid.count_within(&w.plants, 595., 300., 30.);
        let near = w
            .plants
            .items
            .iter()
            .filter(|p| w.geometry().dist2(595., 300., p.x, p.y) <= 900.);
        assert_eq!(counted, near.count());
    }
}

/// Animals cross the seam and stay inside the world; World::step checks the conservation
/// of N and E every tick, so the run returning Ok kept them balanced.
#[test]
fn animals_go_around_and_nothing_is_lost() {
    let mut w = small(true);
    let size = w.config.world.width;
    let mut last: std::collections::BTreeMap<_, f32> =
        w.animals.items.iter().map(|a| (a.id, a.x)).collect();
    let mut crossings = 0;
    for _ in 0..400 {
        w.step(1).unwrap();
        for a in &w.animals.items {
            assert!((0. ..size).contains(&a.x) && (0. ..size).contains(&a.y));
            if let Some(&x) = last.get(&a.id) {
                if (a.x - x).abs() > size / 2. {
                    crossings += 1;
                }
            }
        }
        last = w.animals.items.iter().map(|a| (a.id, a.x)).collect();
        for p in &w.plants.items {
            assert!((0. ..size).contains(&p.x) && (0. ..size).contains(&p.y));
        }
    }
    assert!(crossings > 0, "no animal crossed the left-right seam");
    assert_eq!(w.edge.animal_wall_pushes, 0);
    assert_eq!(w.edge.seeds_on_wall, 0);
}

/// The edges meet only when the world is wide enough for every radius it looks across.
#[test]
fn wrap_needs_a_wide_enough_world() {
    let mut c = small(true).config.clone();
    c.world.width = 200.;
    assert!(c.validate().is_err());
    c.world.wrap = false;
    assert!(c.validate().is_ok());
}

/// Without wrap the config is written out as before (no `wrap` key), so hashes stay the same.
#[test]
fn wrap_false_is_not_written_out() {
    let c = small(false).config.clone();
    assert!(!serde_json::to_string(&c).unwrap().contains("\"wrap\""));
    let c = small(true).config.clone();
    assert!(serde_json::to_string(&c).unwrap().contains("\"wrap\":true"));
}
