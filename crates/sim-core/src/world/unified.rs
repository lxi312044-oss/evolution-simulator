//! Issue #85 (opt-in, stage 1): one body for all animals; the diet value is a gradient of
//! behavior. See `UnifiedBodySettings` for the rules. Nothing here runs unless
//! `diet_gene.unified` is set, and it never draws from the ecology RNG.
use super::World;
use crate::config::UnifiedBodySettings;
use crate::entity::EntityId;
use std::collections::BTreeMap;

/// Salt of the stateless stream for the hunt-or-graze choice.
const HUNT_SALT: u64 = 0x6875_6e74_5f63_686f;
/// Grid cell; at least the largest vision or detection radius plus a tick of movement.
const CELL: f32 = 120.;

/// Cumulative counters (observation).
#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct UnifiedDebug {
    /// Animal-ticks in which an animal chose to hunt.
    pub hunt_ticks: u64,
    pub bites: u64,
    /// Prey whose HP reached zero from a bite.
    pub kills: u64,
    /// Nutrients and energy kept from meat (after the diet factor).
    pub meat_nutrients: f64,
    pub meat_energy: f64,
    /// Animal-ticks in which an animal saw a hunter of the same body.
    pub threat_ticks: u64,
    /// Energy kept from plants and from meat by level of the eater's diet value
    /// (below 0.3, 0.3 to below 0.7, 0.7 and above).
    pub plant_energy_by_level: [f64; 3],
    pub meat_energy_by_level: [f64; 3],
}

/// Level of a diet value: 0 below 0.3, 1 from 0.3 to below 0.7, 2 from 0.7.
pub(super) fn diet_level(value: f64) -> usize {
    if value < 0.3 {
        0
    } else if value < 0.7 {
        1
    } else {
        2
    }
}

/// Per-tick snapshot and hunting state (not part of the state audit in stage 1).
#[derive(Debug, Default)]
pub struct UnifiedBook {
    /// Diet value of each animal index at the start of the herbivore update.
    values: Vec<f64>,
    /// Animal indices by grid cell (positions at the start of the update).
    cells: Vec<Vec<usize>>,
    columns: usize,
    rows: usize,
    /// The prey each hunter is chasing.
    chasing: BTreeMap<EntityId, EntityId>,
    /// Ticks until each hunter may bite again.
    cooldown: BTreeMap<EntityId, u32>,
    pub debug: UnifiedDebug,
}

impl World {
    pub(super) fn unified_settings(&self) -> Option<UnifiedBodySettings> {
        let d = self.config.diet_gene.as_ref()?;
        if d.effects {
            d.unified.clone()
        } else {
            None
        }
    }

    /// Snapshot diet values and positions before the herbivore update (unified only).
    pub(super) fn unified_begin_tick(&mut self) {
        let (w, h) = (self.config.world.width, self.config.world.height);
        let columns = ((w / CELL).ceil() as usize).max(1);
        let rows = ((h / CELL).ceil() as usize).max(1);
        let mut cells = vec![Vec::new(); columns * rows];
        let mut values = Vec::with_capacity(self.animals.items.len());
        for (i, a) in self.animals.items.iter().enumerate() {
            values.push(self.diet_value(a.id, false).unwrap_or(0.));
            cells[cell_of(a.x, a.y, columns, rows)].push(i);
        }
        for left in self.unified.cooldown.values_mut() {
            *left = left.saturating_sub(1);
        }
        let book = &mut self.unified;
        book.values = values;
        book.cells = cells;
        book.columns = columns;
        book.rows = rows;
    }

    /// Diet value of animal `i` at the start of this tick's herbivore update.
    pub(super) fn unified_value(&self, i: usize) -> f64 {
        self.unified.values.get(i).copied().unwrap_or(0.)
    }

    /// Indices of animals in the 3 x 3 cells around (x, y).
    fn unified_near(&self, x: f32, y: f32) -> impl Iterator<Item = usize> + '_ {
        let b = &self.unified;
        let (cx, cy) = (
            ((x / CELL) as isize).clamp(0, b.columns as isize - 1),
            ((y / CELL) as isize).clamp(0, b.rows as isize - 1),
        );
        (cy - 1..=cy + 1)
            .flat_map(move |r| (cx - 1..=cx + 1).map(move |c| (c, r)))
            .filter(move |&(c, r)| {
                c >= 0 && r >= 0 && c < b.columns as isize && r < b.rows as isize
            })
            .flat_map(move |(c, r)| b.cells[r as usize * b.columns + c as usize].iter().copied())
    }

    /// Nearest living animal at least `prey_margin` higher than animal `i` within `radius`,
    /// as (distance^2, dx, dy) pointing away from it, like the carnivore threat.
    pub(super) fn unified_threat(
        &self,
        i: usize,
        x: f32,
        y: f32,
        radius: f32,
        margin: f64,
    ) -> Option<(f32, f32, f32)> {
        let own = *self.unified.values.get(i)?;
        self.unified_near(x, y)
            .filter(|&j| j != i && self.unified.values[j] >= own + margin)
            .filter_map(|j| {
                let p = &self.animals.items[j];
                if p.hp <= 0. {
                    return None;
                }
                let (dx, dy) = (x - p.x, y - p.y);
                let d2 = dx * dx + dy * dy;
                (d2 < radius * radius).then_some((d2, dx, dy))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Prey animal `i` hunts this tick, if any: the prey it is chasing while still in sight,
    /// otherwise the nearest eligible animal in sight, chosen with probability = its value.
    pub(super) fn unified_choose_prey(
        &mut self,
        i: usize,
        x: f32,
        y: f32,
        vision: f32,
        margin: f64,
    ) -> Option<usize> {
        let own = *self.unified.values.get(i)?;
        let id = self.animals.items[i].id;
        let eligible = |w: &World, j: usize| {
            let p = &w.animals.items[j];
            j != i
                && p.hp > 0.
                && w.unified.values[j] <= own - margin
                && (p.x - x).powi(2) + (p.y - y).powi(2) <= vision * vision
        };
        if let Some(&prey) = self.unified.chasing.get(&id) {
            let found = self
                .unified_near(x, y)
                .find(|&j| self.animals.items[j].id == prey);
            if let Some(j) = found.filter(|&j| eligible(self, j)) {
                self.unified.debug.hunt_ticks += 1;
                return Some(j);
            }
            self.unified.chasing.remove(&id);
        }
        let nearest = self
            .unified_near(x, y)
            .filter(|&j| eligible(self, j))
            .min_by(|&a, &b| {
                let d = |j: usize| {
                    let p = &self.animals.items[j];
                    (p.x - x).powi(2) + (p.y - y).powi(2)
                };
                d(a).total_cmp(&d(b)).then(a.cmp(&b))
            })?;
        let draw = crate::toxin::herbivore_type_draw(
            self.config.seed ^ HUNT_SALT,
            (u64::from(id.index) << 32) | u64::from(id.generation),
            0,
            self.tick,
        );
        if draw >= own {
            return None;
        }
        self.unified
            .chasing
            .insert(id, self.animals.items[nearest].id);
        self.unified.debug.hunt_ticks += 1;
        Some(nearest)
    }

    /// Animal `i` bites prey `j` if it is within reach and may bite (carnivore bite settings).
    pub(super) fn unified_bite(&mut self, i: usize, j: usize, cooldown: u32) -> Result<(), String> {
        let c = &self.config.carnivores;
        let h = &self.config.herbivores;
        let (hunter, prey) = (&self.animals.items[i], &self.animals.items[j]);
        if prey.hp <= 0.
            || (hunter.x - prey.x).powi(2) + (hunter.y - prey.y).powi(2)
                > c.attack_range * c.attack_range
            || self.unified.cooldown.get(&hunter.id).copied().unwrap_or(0) > 0
        {
            return Ok(());
        }
        let hp_max = hunter.genes.adult_max_hp;
        // Every animal has the herbivore body, so its value is read as a herbivore's.
        let k = self
            .config
            .diet_gene
            .as_ref()
            .map_or(1., |d| d.efficiency_exponent);
        let value = self.diet_value(hunter.id, false).unwrap_or(0.);
        let factor = value.powf(k);
        let level = diet_level(value);
        let (stomach, reserve) = (hunter.stomach, hunter.reserve);
        let (source, prey_reserve) = (prey.body, prey.reserve);
        let cell = self.land.cell_index(
            prey.x,
            prey.y,
            self.config.world.width,
            self.config.world.height,
        );
        let detritus = self.land.cells[cell].detritus;
        let n_target = if h.satiety_enabled { stomach } else { reserve };
        let free_n = if h.satiety_enabled {
            (h.stomach_capacity_n - self.resources.nutrient_balance(stomach).unwrap_or(0.)).max(0.)
        } else {
            f64::INFINITY
        };
        let free_e = (f64::from(hp_max) * h.max_energy_per_hp
            - self.resources.energy_balance(reserve).unwrap_or(0.))
        .max(0.);
        let take = |w: &mut World, n_want: f64, e_want: f64| -> Result<(f64, f64), String> {
            let n = n_want.min(w.resources.nutrient_balance(source).unwrap_or(0.));
            let e = e_want.min(w.resources.energy_balance(prey_reserve).unwrap_or(0.));
            let kept_n = (n * factor).min(free_n);
            let kept_e = (e * factor).min(free_e);
            if kept_n > 0. {
                w.resources
                    .transfer_nutrients(source, n_target, kept_n)
                    .map_err(|err| format!("unified bite N: {err:?}"))?;
            }
            if n - kept_n > 0. {
                w.resources
                    .transfer_nutrients(source, detritus, n - kept_n)
                    .map_err(|err| format!("unified bite waste: {err:?}"))?;
            }
            if kept_e > 0. {
                w.resources
                    .transfer_energy(prey_reserve, reserve, kept_e)
                    .map_err(|err| format!("unified bite E: {err:?}"))?;
            }
            if e - kept_e > 0. {
                w.ledger
                    .dissipate_heat(&mut w.resources, prey_reserve, e - kept_e)
                    .map_err(|err| format!("unified bite heat: {err:?}"))?;
            }
            w.unified.debug.meat_nutrients += kept_n;
            w.unified.debug.meat_energy += kept_e;
            w.unified.debug.meat_energy_by_level[level] += kept_e;
            Ok((n, e))
        };
        let (bite_n, bite_e) = (c.bite_nutrients, c.bite_energy);
        let (bonus_n, bonus_e) = (c.kill_bonus_nutrients, c.kill_bonus_energy);
        take(self, bite_n, bite_e)?;
        let hunter_id = self.animals.items[i].id;
        self.unified.cooldown.insert(hunter_id, cooldown);
        self.unified.debug.bites += 1;
        let prey = &mut self.animals.items[j];
        let damage = if prey.defense_active { 2.5 } else { 5. };
        let before = prey.hp;
        prey.hp = (before - damage).max(0.);
        if before > 0. && prey.hp <= 0. {
            self.unified.debug.kills += 1;
            self.unified.chasing.remove(&hunter_id);
            if bonus_n > 0. || bonus_e > 0. {
                take(self, bonus_n, bonus_e)?;
            }
        }
        Ok(())
    }
}

fn cell_of(x: f32, y: f32, columns: usize, rows: usize) -> usize {
    let c = ((x / CELL) as usize).min(columns - 1);
    let r = ((y / CELL) as usize).min(rows - 1);
    r * columns + c
}
