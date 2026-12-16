//! Issue #87 stage 0 (observation only): how the walls of the world act on the ecology.
//! Counts individuals and events near the walls. Nothing here changes the simulation or
//! draws from the RNG.
use super::World;

/// Width of the edge band: the carnivore vision radius of the standard config.
pub const EDGE_BAND: f32 = 120.;

/// Where a point lies: index 0 the edge band (closer than `EDGE_BAND` to a wall), 1 the
/// interior, 2 a corner square (closer than `EDGE_BAND` to two walls; also in the band).
pub type Zones = [u64; 3];

/// Cumulative counters (observation).
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct EdgeBook {
    /// Predator attacks (carnivore bites, or one-body bites), by where the prey was.
    pub attacks: Zones,
    /// Prey killed by a predator attack, by where the prey was.
    pub kills: Zones,
    /// Births by where the parent was: prey parents (herbivore body; in the one-body world
    /// diet value below 0.3) and predator parents (carnivore body, or diet value 0.3 and
    /// above in the one-body world).
    pub prey_births: Zones,
    pub predator_births: Zones,
    /// New plants (seed dispersal and spontaneous germination), by where they were placed.
    pub plant_births: Zones,
    /// Seeds whose landing point was outside the world and was put on the wall.
    pub seeds_on_wall: u64,
    /// Herbivore-body moves shortened by a wall, and those of them made while fleeing.
    pub animal_moves: u64,
    pub animal_wall_pushes: u64,
    pub flee_moves: u64,
    pub flee_wall_pushes: u64,
    /// Exploration headings of herbivore-body animals turned back at a wall.
    pub animal_wall_turns: u64,
    /// Carnivore-body moves and those shortened by a wall.
    pub carnivore_moves: u64,
    pub carnivore_wall_pushes: u64,
}

/// Nutrients in the land cells whose centre lies in the edge band and in the other cells.
#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
pub struct EdgeSoil {
    /// Number of cells [edge band, interior].
    pub cells: [u64; 2],
    /// Soil N and detritus N summed over those cells [edge band, interior].
    pub soil: [f64; 2],
    pub detritus: [f64; 2],
}

/// Individuals in the edge band, in the corner squares and in total at one moment.
#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
pub struct EdgeCensus {
    /// [edge band, corner squares, total]
    pub plants: [u64; 3],
    pub prey: [u64; 3],
    pub predators: [u64; 3],
}

/// Zone flags of a point in a world of this size: (in the edge band, in a corner square).
fn zone(width: f32, height: f32, x: f32, y: f32) -> (bool, bool) {
    let near_x = x < EDGE_BAND || x > width - EDGE_BAND;
    let near_y = y < EDGE_BAND || y > height - EDGE_BAND;
    (near_x || near_y, near_x && near_y)
}

fn add(zones: &mut Zones, (edge, corner): (bool, bool)) {
    zones[if edge { 0 } else { 1 }] += 1;
    if corner {
        zones[2] += 1;
    }
}

impl EdgeBook {
    /// A new plant at (x, y) in a world of this size. Takes the size rather than the world
    /// so that it can be called while the plant settings are borrowed.
    pub(super) fn plant_birth(&mut self, width: f32, height: f32, x: f32, y: f32) {
        add(&mut self.plant_births, zone(width, height, x, y));
    }
}

impl World {
    /// Zone flags of a point: (in the edge band, in a corner square).
    pub(super) fn edge_zone(&self, x: f32, y: f32) -> (bool, bool) {
        zone(self.config.world.width, self.config.world.height, x, y)
    }

    fn edge_add(&self, zones: &mut Zones, x: f32, y: f32) {
        add(zones, self.edge_zone(x, y));
    }

    /// A predator attack on prey at (x, y); `killed` when the prey's HP reached zero.
    pub(super) fn edge_attack(&mut self, x: f32, y: f32, killed: bool) {
        let mut attacks = self.edge.attacks;
        self.edge_add(&mut attacks, x, y);
        self.edge.attacks = attacks;
        if killed {
            let mut kills = self.edge.kills;
            self.edge_add(&mut kills, x, y);
            self.edge.kills = kills;
        }
    }

    /// A birth by a parent at (x, y); `predator` is the parent's role.
    pub(super) fn edge_birth(&mut self, x: f32, y: f32, predator: bool) {
        let mut zones = if predator {
            self.edge.predator_births
        } else {
            self.edge.prey_births
        };
        self.edge_add(&mut zones, x, y);
        if predator {
            self.edge.predator_births = zones;
        } else {
            self.edge.prey_births = zones;
        }
    }

    /// A herbivore-body parent's role: a predator in the one-body world at diet value 0.3
    /// and above, a prey otherwise.
    pub(super) fn edge_herbivore_role(&self, id: crate::entity::EntityId) -> bool {
        self.unified_settings().is_some()
            && super::unified::diet_level(self.diet_value(id, false).unwrap_or(0.)) > 0
    }

    /// Plants, prey and predators in the edge band, in the corner squares and in total.
    pub fn edge_census(&self) -> EdgeCensus {
        let mut census = EdgeCensus::default();
        let add = |counts: &mut [u64; 3], x: f32, y: f32| {
            let (edge, corner) = self.edge_zone(x, y);
            counts[0] += u64::from(edge);
            counts[1] += u64::from(corner);
            counts[2] += 1;
        };
        for p in &self.plants.items {
            add(&mut census.plants, p.x, p.y);
        }
        let unified = self.unified_settings().is_some();
        for a in &self.animals.items {
            let hunter = unified
                && super::unified::diet_level(self.diet_value(a.id, false).unwrap_or(0.)) > 0;
            if hunter {
                add(&mut census.predators, a.x, a.y);
            } else {
                add(&mut census.prey, a.x, a.y);
            }
        }
        for c in &self.carnivores {
            add(&mut census.predators, c.x, c.y);
        }
        census
    }

    /// Soil and detritus nutrients of the land cells in the edge band and in the interior,
    /// by the position of each cell's centre (observation only).
    pub fn edge_soil(&self) -> EdgeSoil {
        let mut out = EdgeSoil::default();
        let (cols, rows) = (self.land.columns as usize, self.land.rows as usize);
        let (w, h) = (self.config.world.width, self.config.world.height);
        for (i, cell) in self.land.cells.iter().enumerate() {
            let x = ((i % cols) as f32 + 0.5) * w / cols as f32;
            let y = ((i / cols) as f32 + 0.5) * h / rows as f32;
            let k = if self.edge_zone(x, y).0 { 0 } else { 1 };
            out.cells[k] += 1;
            out.soil[k] += self.resources.nutrient_balance(cell.soil).unwrap_or(0.);
            out.detritus[k] += self.resources.nutrient_balance(cell.detritus).unwrap_or(0.);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use crate::{SimulationConfig, World};

    /// The current standard world (2000 x 2000).
    fn standard() -> World {
        let c: SimulationConfig = serde_json::from_str(include_str!(
            "../../../../config/stage4-standard-20261120.json"
        ))
        .unwrap();
        World::new(c).unwrap()
    }

    #[test]
    fn zones_follow_the_band_and_the_corners() {
        let w = standard();
        assert_eq!(w.edge_zone(1000., 1000.), (false, false));
        assert_eq!(w.edge_zone(119., 1000.), (true, false));
        assert_eq!(w.edge_zone(120., 1000.), (false, false));
        assert_eq!(w.edge_zone(1000., 1881.), (true, false));
        assert_eq!(w.edge_zone(1881., 1.), (true, true));
        assert_eq!(w.edge_zone(0., 0.), (true, true));
        assert_eq!(w.edge_zone(2000., 2000.), (true, true));
    }

    #[test]
    fn census_counts_every_individual_once() {
        let w = standard();
        let census = w.edge_census();
        assert_eq!(census.plants[2], w.plants.items.len() as u64);
        assert_eq!(
            census.prey[2] + census.predators[2],
            (w.animals.items.len() + w.carnivores.len()) as u64
        );
        assert!(census.plants[1] <= census.plants[0] && census.plants[0] <= census.plants[2]);
        // 40 x 40 cells of 50: the outer two rings of cells have their centre in the band.
        let soil = w.edge_soil();
        assert_eq!(soil.cells, [1600 - 36 * 36, 36 * 36]);
        assert!(soil.soil[0] > 0. && soil.soil[1] > 0.);
    }

    /// Every birth and every new plant is counted once, by place.
    #[test]
    fn counters_match_the_existing_totals() {
        let mut w = standard();
        w.step(300).unwrap();
        let e = &w.edge;
        let births =
            e.prey_births[0] + e.prey_births[1] + e.predator_births[0] + e.predator_births[1];
        assert_eq!(births, w.diagnostics.herbivore_births + w.carnivore_births);
        let d = &w.diagnostics;
        assert_eq!(
            e.plant_births[0] + e.plant_births[1],
            d.toxic_seed_success + d.nontoxic_seed_success + w.spontaneous_births
        );
        assert!(e.animal_moves > 0);
        assert!(e.animal_wall_pushes <= e.animal_moves && e.flee_wall_pushes <= e.flee_moves);
        assert!(e.kills[0] + e.kills[1] <= e.attacks[0] + e.attacks[1]);
        for zones in [
            e.attacks,
            e.kills,
            e.prey_births,
            e.predator_births,
            e.plant_births,
        ] {
            assert!(zones[2] <= zones[0]);
        }
    }
}
