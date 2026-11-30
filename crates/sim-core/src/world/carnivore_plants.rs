//! Issue #83 (opt-in): carnivores may eat plants (omnivory through the diet gene).
//!
//! A carnivore with no prey target that is still feeding eats from the nearest non-toxic plant
//! within its attack range. It keeps `carnivore_plant_gain x (1 - value)^k` of the plant matter
//! and energy it takes: the kept part goes where its bites go (stomach or reserve), the rest of
//! the nutrients to the plant's detritus and the rest of the energy to heat. Nothing is
//! created, no random numbers are drawn, and nothing changes while the gain is zero.
//! Simplification for this first stage: carnivores do not eat toxic plants and learn nothing
//! from plant meals.
use super::World;

impl World {
    /// Gain fraction for carnivore `index`, or zero when plant feeding is off.
    pub(super) fn carnivore_plant_fraction(&self, index: usize) -> f64 {
        let Some(d) = &self.config.diet_gene else {
            return 0.;
        };
        if !d.effects || d.carnivore_plant_gain <= 0. {
            return 0.;
        }
        let Some(v) = self.diet_value(self.carnivores[index].id, true) else {
            return 0.;
        };
        d.carnivore_plant_gain * (1. - v).clamp(0., 1.).powf(d.efficiency_exponent)
    }

    /// Carnivore `index` eats from a plant within reach, if any (see the module comment).
    pub(super) fn carnivore_eat_plant(
        &mut self,
        index: usize,
        fraction: f64,
    ) -> Result<(), String> {
        let c = &self.config.carnivores;
        let h = &self.config.herbivores;
        if fraction <= 0.
            || (h.plant_protection_enabled
                && self.plants.len() <= h.plant_protection_threshold as usize)
        {
            return Ok(());
        }
        let toxin = self.config.toxin.enabled;
        let (x, y) = (self.carnivores[index].x, self.carnivores[index].y);
        let resources = &self.resources;
        let plants = &self.plants;
        let Some(pi) = self
            .plant_grid
            .nearest_where(plants, x, y, c.attack_range, |j| {
                !(toxin && plants.items[j].produces_toxin)
                    && resources
                        .nutrient_balance(plants.items[j].body)
                        .unwrap_or(0.)
                        > 0.
            })
        else {
            return Ok(());
        };
        let stomach = self.carnivores[index].stomach;
        let (target, free_n, free_e) = if c.all_bites_to_stomach {
            (
                stomach,
                (c.stomach_capacity_nutrients
                    - self.resources.nutrient_balance(stomach).unwrap_or(0.))
                .max(0.),
                (c.stomach_capacity_energy - self.resources.energy_balance(stomach).unwrap_or(0.))
                    .max(0.),
            )
        } else {
            (self.carnivores[index].reserve, f64::INFINITY, f64::INFINITY)
        };
        let (pbody, pres) = (self.plants.items[pi].body, self.plants.items[pi].reserve);
        let detritus = self.land.cells[self.plants.items[pi].cell].detritus;
        let eaten_n = self
            .resources
            .nutrient_balance(pbody)
            .unwrap_or(0.)
            .min(h.feeding_nutrients_per_tick)
            .min(free_n / fraction);
        let taken_e = self
            .resources
            .energy_balance(pres)
            .unwrap_or(0.)
            .min(eaten_n * 2.)
            .min(free_e / fraction);
        let (kept_n, kept_e) = (eaten_n * fraction, taken_e * fraction);
        if kept_n > 0. {
            self.resources
                .transfer_nutrients(pbody, target, kept_n)
                .map_err(|e| format!("carnivore plant N: {e:?}"))?;
        }
        if eaten_n - kept_n > 0. {
            self.resources
                .transfer_nutrients(pbody, detritus, eaten_n - kept_n)
                .map_err(|e| format!("carnivore plant waste: {e:?}"))?;
        }
        if kept_e > 0. {
            self.resources
                .transfer_energy(pres, target, kept_e)
                .map_err(|e| format!("carnivore plant E: {e:?}"))?;
        }
        if taken_e - kept_e > 0. {
            self.ledger
                .dissipate_heat(&mut self.resources, pres, taken_e - kept_e)
                .map_err(|e| format!("carnivore plant heat: {e:?}"))?;
        }
        if eaten_n > 0. {
            self.carnivore_debug.plant_meals += 1;
            self.carnivore_debug.plant_nutrients += kept_n;
            self.carnivore_debug.plant_energy += kept_e;
        }
        if c.all_bites_to_stomach {
            let fullness = (self.resources.energy_balance(stomach).unwrap_or(0.)
                / c.stomach_capacity_energy)
                .max(
                    self.resources.nutrient_balance(stomach).unwrap_or(0.)
                        / c.stomach_capacity_nutrients,
                );
            if fullness >= c.feeding_stop_fraction {
                self.carnivores[index].feeding_active = false;
            }
        }
        Ok(())
    }
}
