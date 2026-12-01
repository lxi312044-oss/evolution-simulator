//! Issue #89: deaths by cause (stage 0, observation only).
use super::World;
use crate::entity::EntityId;
use std::collections::BTreeSet;

/// Deaths of herbivore-body animals by cause (observation; never changes the simulation).
#[derive(Debug, Default, Clone)]
pub struct DeathBook {
    /// Animals whose HP a predator's attack brought to zero, until they are removed.
    killed: BTreeSet<EntityId>,
    /// Cumulative deaths [predation, age, other HP death (hunger or toxin)] x
    /// [toxic trait, non-toxic].
    pub by_cause: [[u64; 2]; 3],
}

impl World {
    /// A predator's attack brought animal `id` to zero HP.
    pub(super) fn death_mark_killed(&mut self, id: EntityId) {
        self.death_causes.killed.insert(id);
    }

    /// Count the removal of herbivore-body animal `i`; call before it is removed.
    pub(super) fn death_record(&mut self, i: usize) {
        let (id, hp_dead) = (self.animals.items[i].id, self.animals.items[i].hp <= 0.);
        let cause = if self.death_causes.killed.remove(&id) {
            0
        } else if hp_dead {
            2
        } else {
            1
        };
        let class = usize::from(!self.herbivore_is_toxic(id));
        self.death_causes.by_cause[cause][class] += 1;
    }
}
