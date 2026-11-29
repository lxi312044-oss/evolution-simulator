//! Issue #83 (observation only): when each living carnivore's carnivore lineage began.
//!
//! A carnivore born to a herbivore founds a lineage at its birth Tick; a carnivore born to a
//! carnivore keeps its parent's founder and founding Tick. A parent that was not recorded (it
//! existed before observation started) counts as the founder at Tick 0. Nothing here changes
//! the simulation or draws random numbers, and nothing is recorded unless observation is on.
use super::World;
use crate::entity::EntityId;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Width of the founding-Tick bins in [`World::carnivore_lineage_json`].
pub const LINEAGE_BIN_TICKS: u64 = 1000;
/// Number of founding-Tick bins; the last bin also holds every later founding.
pub const LINEAGE_BINS: usize = 30;

/// Observation only; not part of the state audit.
#[derive(Debug, Default)]
pub struct LineageBook {
    observe: bool,
    /// Founder id and founding Tick of every carnivore born while observing.
    founded: BTreeMap<EntityId, (EntityId, u64)>,
}

impl World {
    /// Start recording carnivore lineages (observation only).
    pub fn enable_carnivore_lineage_observation(&mut self) {
        self.lineage.observe = true;
    }

    /// Record a carnivore birth (no-op unless observation is on).
    pub(super) fn lineage_carnivore_birth(
        &mut self,
        child: EntityId,
        carnivore_parent: Option<EntityId>,
    ) {
        if !self.lineage.observe {
            return;
        }
        let origin = match carnivore_parent {
            Some(parent) => self
                .lineage
                .founded
                .get(&parent)
                .copied()
                .unwrap_or((parent, 0)),
            None => (child, self.tick),
        };
        self.lineage.founded.insert(child, origin);
    }

    /// Living carnivores by founding Tick (bins of [`LINEAGE_BIN_TICKS`]), the number of
    /// distinct living lineages, and living carnivores that were never recorded.
    pub fn carnivore_lineage_json(&self) -> Value {
        let mut bins = [0u64; LINEAGE_BINS];
        let mut founders = BTreeSet::new();
        let mut unknown = 0u64;
        for c in &self.carnivores {
            match self.lineage.founded.get(&c.id) {
                Some(&(founder, tick)) => {
                    let bin = ((tick / LINEAGE_BIN_TICKS) as usize).min(LINEAGE_BINS - 1);
                    bins[bin] += 1;
                    founders.insert(founder);
                }
                None => {
                    unknown += 1;
                    founders.insert(c.id);
                }
            }
        }
        json!({"founded_bins": bins, "lineages": founders.len(), "unknown": unknown})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SimulationConfig;

    #[test]
    fn lineage_is_inherited_from_carnivore_parents_and_founded_by_herbivore_parents() {
        let mut w = World::new(SimulationConfig::default()).unwrap();
        let id = |index| EntityId {
            index,
            generation: 0,
        };
        let (a, b, c) = (id(900_001), id(900_002), id(900_003));
        w.lineage_carnivore_birth(a, None);
        assert!(
            w.lineage.founded.is_empty(),
            "nothing is recorded while observation is off"
        );
        w.enable_carnivore_lineage_observation();
        w.tick = 1200;
        w.lineage_carnivore_birth(a, None);
        w.tick = 5000;
        w.lineage_carnivore_birth(b, Some(a));
        w.lineage_carnivore_birth(c, Some(b));
        assert_eq!(w.lineage.founded[&a], (a, 1200));
        assert_eq!(w.lineage.founded[&b], (a, 1200));
        assert_eq!(w.lineage.founded[&c], (a, 1200));
    }
}
