//! Issue #89: deaths by cause (stage 0, observation only) and carcasses (stage 1, opt-in).
use super::World;
use crate::entity::EntityId;
use std::collections::{BTreeMap, BTreeSet};

/// Deaths of herbivore-body animals by cause (observation; never changes the simulation).
#[derive(Debug, Default, Clone)]
pub struct DeathBook {
    /// Animals whose HP a predator's attack brought to zero, until they are removed.
    killed: BTreeSet<EntityId>,
    /// Cumulative deaths [predation, age, other HP death (hunger or toxin)] x
    /// [toxic trait, non-toxic].
    pub by_cause: [[u64; 2]; 3],
    /// Issue #93 stage 0b: what took the last HP (`ZERO_*`) of animals at zero HP, until they
    /// are removed.
    pub(super) zeroed_by: BTreeMap<EntityId, usize>,
}

impl World {
    /// A predator's attack brought animal `id` to zero HP.
    pub(super) fn death_mark_killed(&mut self, id: EntityId) {
        self.death_causes.killed.insert(id);
    }

    /// Count the removal of herbivore-body animal `i`; call before it is removed. Returns its
    /// toxic trait.
    pub(super) fn death_record(&mut self, i: usize) -> bool {
        let (id, hp_dead) = (self.animals.items[i].id, self.animals.items[i].hp <= 0.);
        let cause = if self.death_causes.killed.remove(&id) {
            0
        } else if hp_dead {
            2
        } else {
            1
        };
        let toxic = self.herbivore_is_toxic(id);
        self.death_causes.by_cause[cause][usize::from(!toxic)] += 1;
        // Issue #91 stage 0 (observation): deaths by diet class.
        let class = super::unified::why_class(self.diet_value(id, false).unwrap_or(0.));
        self.unified.debug.deaths_by_class[class][cause] += 1;
        // Issue #93 stage 0 (observation): age at death by diet class.
        self.unified.debug.death_age_sum[class] += u64::from(self.animals.items[i].age);
        // Issue #93 stage 0b (observation): zero-HP deaths by what took the last HP, and hunter
        // deaths by generation group (kills are counted where they happen).
        let zero = self.death_causes.zeroed_by.remove(&id);
        let zero = zero.unwrap_or(super::unified::ZERO_UNKNOWN);
        if cause == 2 {
            self.unified.debug.zero_hp_deaths[class][zero] += 1;
        }
        if let Some(g) = self.hunter_group(id) {
            let d = &mut self.unified.debug;
            if cause == 1 {
                d.hg_deaths[g][2] += 1;
            } else if cause == 2 {
                d.hg_deaths[g][3 + zero] += 1;
            }
            d.hg_death_age[g] += u64::from(self.animals.items[i].age);
            d.hg_death_toxin_damage[g] += self.animals.items[i].lifetime_toxin_damage;
        }
        self.unified.hunter_gen.remove(&id);
        // Issue #88 stage 0 (observation).
        self.unified_mimic_event(id, super::unified::MB_DIED);
        self.unified.mimic_group.remove(&id);
        toxic
    }
}

/// Issue #89 stage 1 (opt-in, `diet_gene.unified.carcass_ticks`): a dead animal's body left
/// where it died. Hunters (diet value 0.3 and above) eat it like prey that does not flee or
/// fight back; its toxin passes to them and they learn its color in the prey memory.
#[derive(Debug, Clone)]
pub struct Carcass {
    pub x: f32,
    pub y: f32,
    /// The dead animal's body account; its reserve and stomach were moved into it.
    pub account: crate::resources::AccountId,
    pub color: crate::animals::color::BodyColor,
    /// Inherited toxic trait of the dead animal (observation).
    pub toxic: bool,
    /// Toxin left in the body per kind: from plants (`residual`) and made by the animal.
    residual: [f64; 16],
    produced: [f64; 16],
    /// N and E at death; a `carcass_ticks`-th of each returns every Tick.
    start_n: f64,
    start_e: f64,
    pub ticks_left: u32,
}

/// Carcasses and their counters (the counters are observation; cumulative).
#[derive(Debug, Default, Clone)]
pub struct CarcassBook {
    pub items: Vec<Carcass>,
    /// By the dead animal's toxic trait [toxic, non-toxic]: carcasses made, meals taken, and
    /// choices where the nearest carcass in sight was refused by the hunter's color memory.
    pub made: [u64; 2],
    pub meals: [u64; 2],
    pub refused: [u64; 2],
    /// Hunter-ticks spent going for a carcass.
    pub chosen: u64,
    /// Kept by hunters from carcasses, toxin dose taken in, and N and E returned by decay.
    pub eaten_n: f64,
    pub eaten_e: f64,
    pub dose: f64,
    pub returned_n: f64,
    pub returned_e: f64,
}

impl World {
    /// Ticks a body stays as a carcass (0 when off or outside the one-body world).
    pub(super) fn carcass_ticks(&self) -> u32 {
        self.unified_settings().map_or(0, |u| u.carcass_ticks)
    }

    /// Leave the body of `a` (already removed from the animals) as a carcass. Its reserve and
    /// stomach are moved into its body account; no N or E is created or lost.
    /// `produced` is the toxin it made and held, taken before its toxin state was removed.
    pub(super) fn carcass_from_death(
        &mut self,
        a: &crate::animals::Herbivore,
        toxic: bool,
        produced: Option<[f64; 16]>,
    ) -> Result<(), String> {
        for account in [a.reserve, a.stomach] {
            let n = self.resources.nutrient_balance(account).unwrap_or(0.);
            let e = self.resources.energy_balance(account).unwrap_or(0.);
            if n > 0. {
                self.resources
                    .transfer_nutrients(account, a.body, n)
                    .map_err(|e| format!("carcass N: {e:?}"))?;
            }
            if e > 0. {
                self.resources
                    .transfer_energy(account, a.body, e)
                    .map_err(|e| format!("carcass E: {e:?}"))?;
            }
        }
        let mut residual = a.typed_load;
        residual[0] = a.toxin_load;
        self.carcasses.made[usize::from(!toxic)] += 1;
        self.carcasses.items.push(Carcass {
            x: a.x,
            y: a.y,
            account: a.body,
            color: a.genes.body_color,
            toxic,
            residual,
            produced: produced.unwrap_or([0.; 16]),
            start_n: self.resources.nutrient_balance(a.body).unwrap_or(0.),
            start_e: self.resources.energy_balance(a.body).unwrap_or(0.),
            ticks_left: self.carcass_ticks(),
        });
        Ok(())
    }

    /// Return a share of every carcass to the soil (N) and heat (E); remove spent carcasses.
    pub(super) fn carcass_decay(&mut self) -> Result<(), String> {
        let ticks = f64::from(self.carcass_ticks().max(1));
        let (w, h) = (self.config.world.width, self.config.world.height);
        for k in 0..self.carcasses.items.len() {
            let c = &self.carcasses.items[k];
            let (account, last) = (c.account, c.ticks_left <= 1);
            let (share_n, share_e) = (c.start_n / ticks, c.start_e / ticks);
            let detritus = self.land.cells[self.land.cell_index(c.x, c.y, w, h)].detritus;
            let n_have = self.resources.nutrient_balance(account).unwrap_or(0.);
            let e_have = self.resources.energy_balance(account).unwrap_or(0.);
            let n = if last { n_have } else { share_n.min(n_have) };
            let e = if last { e_have } else { share_e.min(e_have) };
            if n > 0. {
                self.resources
                    .transfer_nutrients(account, detritus, n)
                    .map_err(|e| format!("carcass decay N: {e:?}"))?;
            }
            if e > 0. {
                self.ledger
                    .dissipate_heat(&mut self.resources, account, e)
                    .map_err(|e| format!("carcass decay E: {e:?}"))?;
            }
            self.carcasses.returned_n += n;
            self.carcasses.returned_e += e;
            let c = &mut self.carcasses.items[k];
            // The toxin goes with the N (it stays counted as discarded).
            let keep = if n_have > 0. {
                (n_have - n) / n_have
            } else {
                0.
            };
            for amount in c.residual.iter_mut().chain(c.produced.iter_mut()) {
                *amount *= keep;
            }
            c.ticks_left = c.ticks_left.saturating_sub(1);
        }
        let resources = &self.resources;
        self.carcasses.items.retain(|c| {
            c.ticks_left > 0
                && (resources.nutrient_balance(c.account).unwrap_or(0.) > 0.
                    || resources.energy_balance(c.account).unwrap_or(0.) > 0.)
        });
        Ok(())
    }

    /// The carcass hunter `i` goes for this Tick, if any: the nearest one in sight whose color
    /// its memory allows, when meat pays (optimal foraging: more per Tick than grazing, by the
    /// hunting formula without the kill; otherwise the hunting draw with its diet value).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn unified_choose_carcass(
        &mut self,
        i: usize,
        x: f32,
        y: f32,
        vision: f32,
        speed: f32,
        plant_visible: bool,
        u: &crate::config::UnifiedBodySettings,
    ) -> Option<usize> {
        let own = self.unified_value(i);
        if super::unified::diet_level(own) == 0 || self.carcasses.items.is_empty() {
            return None;
        }
        let g = self.geometry();
        let resources = &self.resources;
        let in_sight = |c: &Carcass| {
            g.dist2(x, y, c.x, c.y) <= vision * vision
                && (resources.nutrient_balance(c.account).unwrap_or(0.) > 0.
                    || resources.energy_balance(c.account).unwrap_or(0.) > 0.)
        };
        let nearest = |allowed: &dyn Fn(usize) -> bool| {
            self.carcasses
                .items
                .iter()
                .enumerate()
                .filter(|&(k, c)| in_sight(c) && allowed(k))
                .min_by(|(a, ca), (b, cb)| {
                    g.dist2(x, y, ca.x, ca.y)
                        .total_cmp(&g.dist2(x, y, cb.x, cb.y))
                        .then(a.cmp(b))
                })
                .map(|(k, _)| k)
        };
        let first = nearest(&|_| true)?;
        let mut pick = first;
        let separate = u.prey_memory_separate;
        if u.prey_color_learning {
            let visible =
                |k: usize| super::animal_toxin::visible_color(self.carcasses.items[k].color);
            if !self.unified_allows_color(i, visible(first), separate) {
                let class = usize::from(!self.carcasses.items[first].toxic);
                self.carcasses.refused[class] += 1;
                pick = nearest(&|k| self.unified_allows_color(i, visible(k), separate))?;
            }
        }
        let id = self.animals.items[i].id;
        if u.optimal_foraging {
            let k = self
                .config
                .diet_gene
                .as_ref()
                .map_or(1., |d| d.efficiency_exponent);
            let (h, c) = (&self.config.herbivores, &self.config.carnivores);
            let graze = if plant_visible {
                (1. - own).max(0.).powf(k)
                    * 2.
                    * h.feeding_nutrients_per_tick
                    * h.feeding_energy_gain_fraction
            } else {
                0.
            };
            let carcass = &self.carcasses.items[pick];
            let n = self
                .resources
                .nutrient_balance(carcass.account)
                .unwrap_or(0.);
            let e = self.resources.energy_balance(carcass.account).unwrap_or(0.);
            let bites = (n / c.bite_nutrients.max(1e-9)).ceil().max(1.);
            let distance = g.dist2(x, y, carcass.x, carcass.y).sqrt();
            let approach = f64::from((distance - c.attack_range).max(0.) / speed.max(0.01));
            let meal = (bites * c.bite_energy).min(e);
            let rate = own.powf(k) * meal / (approach + bites * f64::from(u.bite_cooldown_ticks));
            if rate <= graze {
                return None;
            }
        } else {
            let draw = crate::toxin::herbivore_type_draw(
                self.config.seed ^ super::unified::HUNT_SALT,
                (u64::from(id.index) << 32) | u64::from(id.generation),
                0,
                self.tick,
            );
            if draw >= own {
                return None;
            }
        }
        self.carcasses.chosen += 1;
        Some(pick)
    }

    /// Hunter `i` takes one bite of carcass `k` if it is within attack range and may bite:
    /// the bite size of a hunt, kept by the diet value (the rest to the soil and heat), the
    /// toxin in proportion to the N eaten, and the color learned as from live prey.
    pub(super) fn unified_eat_carcass(
        &mut self,
        i: usize,
        k: usize,
        u: &crate::config::UnifiedBodySettings,
    ) -> Result<(), String> {
        let c = self.config.carnivores.clone();
        let h = self.config.herbivores.clone();
        let g = self.geometry();
        let hunter = &self.animals.items[i];
        let carcass = &self.carcasses.items[k];
        if g.dist2(hunter.x, hunter.y, carcass.x, carcass.y) > c.attack_range * c.attack_range
            || self.unified.cooldown.get(&hunter.id).copied().unwrap_or(0) > 0
        {
            return Ok(());
        }
        let (hunter_id, hp_max, stomach, reserve) = (
            hunter.id,
            hunter.genes.adult_max_hp,
            hunter.stomach,
            hunter.reserve,
        );
        let (source, toxic) = (carcass.account, carcass.toxic);
        let color = super::animal_toxin::visible_color(carcass.color);
        let (w, wh) = (self.config.world.width, self.config.world.height);
        let detritus = self.land.cells[self.land.cell_index(carcass.x, carcass.y, w, wh)].detritus;
        let k_exp = self
            .config
            .diet_gene
            .as_ref()
            .map_or(1., |d| d.efficiency_exponent);
        let value = self.diet_value(hunter_id, false).unwrap_or(0.);
        let base_factor = value.powf(k_exp);
        // Issue #92 (opt-in): a resistant hunter keeps more of a carcass that carries toxin.
        let tox = &self.config.toxin;
        let factor = if tox.enabled && tox.toxic_meat_bonus > 0. {
            let s = self.toxic_food_strength_of(i, &carcass.residual);
            (base_factor * (1. + tox.toxic_meat_bonus * s)).min(1.)
        } else {
            base_factor
        };
        let n_target = if h.satiety_enabled { stomach } else { reserve };
        let free_n = if h.satiety_enabled {
            (h.stomach_capacity_n - self.resources.nutrient_balance(stomach).unwrap_or(0.)).max(0.)
        } else {
            f64::INFINITY
        };
        let free_e = (f64::from(hp_max) * h.max_energy_per_hp
            - self.resources.energy_balance(reserve).unwrap_or(0.))
        .max(0.);
        let n_before = self.resources.nutrient_balance(source).unwrap_or(0.);
        let n = c.bite_nutrients.min(n_before);
        let e = c
            .bite_energy
            .min(self.resources.energy_balance(source).unwrap_or(0.));
        let kept_n = (n * factor).min(free_n);
        let kept_e = (e * factor).min(free_e);
        // Issue #92: what the toxic food bonus added (0 when it is off).
        let class = super::unified::why_class(value);
        self.unified.debug.toxic_bonus_n[class] += kept_n - (n * base_factor).min(free_n);
        self.unified.debug.toxic_bonus_e[class] += kept_e - (e * base_factor).min(free_e);
        if kept_n > 0. {
            self.resources
                .transfer_nutrients(source, n_target, kept_n)
                .map_err(|err| format!("carcass meal N: {err:?}"))?;
        }
        if n - kept_n > 0. {
            self.resources
                .transfer_nutrients(source, detritus, n - kept_n)
                .map_err(|err| format!("carcass meal waste: {err:?}"))?;
        }
        if kept_e > 0. {
            self.resources
                .transfer_energy(source, reserve, kept_e)
                .map_err(|err| format!("carcass meal E: {err:?}"))?;
        }
        if e - kept_e > 0. {
            self.ledger
                .dissipate_heat(&mut self.resources, source, e - kept_e)
                .map_err(|err| format!("carcass meal heat: {err:?}"))?;
        }
        self.unified
            .cooldown
            .insert(hunter_id, u.bite_cooldown_ticks);
        self.carcasses.meals[usize::from(!toxic)] += 1;
        self.carcasses.eaten_n += kept_n;
        self.carcasses.eaten_e += kept_e;
        // Issue #90 stage 3 (observation): carcass energy by the eater's diet class.
        let class = super::unified::why_class(self.diet_value(hunter_id, false).unwrap_or(0.));
        self.unified.debug.carcass_energy_by_class[class] += kept_e;
        // Issue #93 stage 0b (observation).
        if let Some(g) = self.hunter_group(hunter_id) {
            self.unified.debug.hg_gain[g] += kept_e;
        }
        if !u.prey_toxins || n <= 0. || n_before <= 0. {
            return Ok(());
        }
        // The toxin in proportion to the N eaten, as from a bite of live prey.
        let fraction = (n / n_before).clamp(0., 1.);
        let threshold = self.config.animal_toxin.plant_toxin_transfer_threshold;
        let (learn, separate) = (u.prey_color_learning, u.prey_memory_separate);
        let mut total = 0.;
        for kind in 0..16 {
            let carcass = &mut self.carcasses.items[k];
            let residual = if threshold <= 0. || carcass.residual[kind] >= threshold {
                let moved = carcass.residual[kind] * fraction;
                carcass.residual[kind] -= moved;
                moved
            } else {
                0.
            };
            let produced = carcass.produced[kind] * fraction;
            carcass.produced[kind] -= produced;
            let dose = residual + produced;
            if dose <= 0. {
                continue;
            }
            let hunter = &mut self.animals.items[i];
            if kind == 0 {
                hunter.toxin_load += dose;
            } else {
                hunter.typed_load[kind] += dose;
            }
            hunter.lifetime_toxin_dose += dose;
            hunter.lifetime_typed_dose[kind] += dose;
            if self.config.animal_toxin.enabled {
                self.animal_toxins.take_back_discarded(kind, dose);
            }
            if learn {
                self.unified_prey_memory_mut(hunter_id, separate)
                    .ingest(color, kind, dose);
            }
            total += dose;
        }
        self.carcasses.dose += total;
        // H1: a meal without toxin lowers the danger of its color (the plant rule).
        if total <= 0. && u.prey_safe_meal_relief > 0. {
            let memory = if separate {
                self.unified.prey_memory.get_mut(&hunter_id)
            } else {
                self.plant_color_learning.get_mut(&hunter_id)
            };
            if let Some(memory) = memory {
                memory.relieve_safe_meal(color, u.prey_safe_meal_relief);
            }
        }
        Ok(())
    }
}
