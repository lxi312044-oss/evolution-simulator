use super::{
    behavior::{Action, Perception, Policy},
    World,
};
use crate::animals::{Herbivore, HerbivoreGenes};
impl World {
    pub(super) fn update_herbivores(&mut self) -> Result<(), String> {
        let h = self.config.herbivores.clone();
        // Issue #87 stage 1: walls, or edges that meet (`world.wrap`).
        let g = self.geometry();
        // Issue #85 (opt-in): one body for all animals; snapshot values and positions.
        let unified = self.unified_settings();
        // Issue #89 (opt-in): carcasses return a share to the soil and heat first.
        if self.carcass_ticks() > 0 {
            self.carcass_decay()?;
        }
        if unified.is_some() {
            self.unified_begin_tick();
        }
        self.plant_grid.rebuild(&self.plants);
        let plants_protected = h.plant_protection_enabled
            && self.plants.len() <= h.plant_protection_threshold as usize;
        // Global conservation safeguard: prohibit feeding at or below the configured living-plant threshold.
        // The threshold is evaluated once per tick; no N or E is created or destroyed.
        // One deterministic search and movement step per animal. The grid prevents O(animals * plants) scans.
        for i in 0..self.animals.items.len() {
            let animal = &self.animals.items[i];
            let foraging_observed = self
                .foraging_trace
                .as_ref()
                .is_some_and(|t| t.observes(animal.id, self.tick));
            let before_feeding = foraging_observed.then(|| {
                (
                    self.resources
                        .nutrient_balance(animal.stomach)
                        .unwrap_or(0.),
                    self.resources.energy_balance(animal.reserve).unwrap_or(0.),
                    animal.feeding_active,
                )
            });
            let mut digested_n = 0.;
            let health_observed = self
                .health_trace
                .as_ref()
                .is_some_and(|t| t.watched.contains(&self.animals.items[i].id));
            if health_observed {
                self.health_trace.as_mut().unwrap().record(
                    self.tick,
                    &self.animals.items[i],
                    &self.resources,
                    "begin_herbivore",
                    None,
                    serde_json::Value::Null,
                );
            }

            let trace_window = self
                .behavior_trace_window
                .is_some_and(|(start, end)| (start..=end).contains(&self.tick));
            let rng_before = trace_window.then(|| format!("{:?}", self.rng));
            let exploration_before = (
                self.animals.items[i].exploration_heading,
                self.animals.items[i].exploration_ticks,
            );

            let (x, y, vision, speed, range, reserve, hp_max) = {
                let a = &self.animals.items[i];
                (
                    a.x,
                    a.y,
                    a.genes.vision,
                    a.genes.speed,
                    a.genes.feeding_range,
                    a.reserve,
                    a.genes.adult_max_hp,
                )
            };
            // Digest existing stomach nutrients before feeding. This is an N transfer, not creation.
            if h.satiety_enabled {
                let stomach = self.animals.items[i].stomach;
                let n = self.resources.nutrient_balance(stomach).unwrap_or(0.);
                let digest = n.min(h.digestion_n_per_tick);
                digested_n = digest;
                if digest > 0. {
                    self.resources
                        .transfer_nutrients(stomach, reserve, digest)
                        .map_err(|e| format!("digestion N: {e:?}"))?;
                    self.diagnostics.herbivore_digested_n += digest;
                }
                let fraction = (n - digest) / h.stomach_capacity_n;
                if self.animals.items[i].feeding_active && fraction >= h.feeding_stop_fraction {
                    self.animals.items[i].feeding_active = false;
                } else if !self.animals.items[i].feeding_active
                    && fraction <= h.feeding_resume_fraction
                {
                    self.animals.items[i].feeding_active = true;
                }
            }
            // Phase 25: conservation-preserving repair of structural body N from digested reserve N.
            // No nutrients are created: reserve -> body, capped at the original body-N target.
            if h.body_n_repair_per_tick > 0. {
                let body = self.animals.items[i].body;
                let current_body = self.resources.nutrient_balance(body).unwrap_or(0.);
                let available = self.resources.nutrient_balance(reserve).unwrap_or(0.);
                let cap = h.initial_body_nutrients.max(h.offspring_body_nutrients);
                let repair = (cap - current_body)
                    .max(0.)
                    .min(h.body_n_repair_per_tick)
                    .min(available);
                if repair > 0. {
                    self.resources
                        .transfer_nutrients(reserve, body, repair)
                        .map_err(|e| format!("body N repair: {e:?}"))?;
                    self.diagnostics.phase25_body_n_repaired += repair;
                    self.diagnostics.phase25_body_n_repair_ticks += 1;
                }
            }
            // A consecutive well-fed period is required for reproduction when enabled.
            // This is behavioral state, not a new N/E account.
            let fraction = (self
                .resources
                .nutrient_balance(self.animals.items[i].stomach)
                .unwrap_or(0.)
                / h.stomach_capacity_n)
                .clamp(0., 1.);
            let a = &mut self.animals.items[i];
            let prior_streak = a.well_fed_ticks;
            let satiety_qualified =
                h.satiety_enabled && fraction >= h.reproduction_satiety_threshold;
            if satiety_qualified {
                a.well_fed_ticks = a.well_fed_ticks.saturating_add(1);
            } else {
                a.well_fed_ticks = 0;
            }
            self.diagnostics.phase26_stomach_above_threshold_samples += satiety_qualified as u64;
            self.diagnostics.phase26_stomach_below_threshold_samples += (!satiety_qualified) as u64;
            self.diagnostics.phase26_feeding_active_samples += a.feeding_active as u64;
            self.diagnostics.phase26_feeding_paused_samples += (!a.feeding_active) as u64;
            if prior_streak > 0 && !satiety_qualified {
                self.diagnostics.phase26_satiety_streak_resets += 1;
            }
            if a.well_fed_ticks == h.reproduction_well_fed_ticks {
                self.diagnostics.phase26_satiety_streak_completions += 1;
            }
            // Phase 21: per-animal-tick reserve and stomach snapshots, before metabolism.
            let reserve_e_before = self.resources.energy_balance(reserve).unwrap_or(0.);
            let reserve_n_before = self.resources.nutrient_balance(reserve).unwrap_or(0.);
            let stomach_n_before = self
                .resources
                .nutrient_balance(self.animals.items[i].stomach)
                .unwrap_or(0.);
            self.diagnostics.phase21_live_samples += 1;
            self.diagnostics.phase21_live_reserve_e_total += reserve_e_before;
            self.diagnostics.phase21_live_reserve_n_total += reserve_n_before;
            self.diagnostics.phase21_live_stomach_n_total += stomach_n_before;
            if reserve_e_before <= 1e-9 {
                self.diagnostics.phase21_live_zero_e_samples += 1;
            }
            if reserve_e_before
                >= hp_max as f64 * h.max_energy_per_hp * h.reproduction_min_energy_fraction
            {
                self.diagnostics.phase21_live_energy_gate_ready_samples += 1;
            }
            let basal = h.basal_energy_per_tick
                * (hp_max as f64 / 60.).powf(0.75)
                * crate::animals::speed_upkeep_factor(
                    h.speed_upkeep_slope,
                    speed,
                    (h.speed_min + h.speed_max) / 2.,
                );
            let current = self.resources.energy_balance(reserve).unwrap_or(0.);
            self.ledger
                .dissipate_heat(&mut self.resources, reserve, basal.min(current))
                .map_err(|e| format!("herbivore metabolism: {e:?}"))?;
            // Issue #93 stage 0 (observation): energy spent by diet class.
            self.unified_note_cost(
                self.animals.items[i].id,
                super::unified::COST_BASAL,
                basal.min(current),
            );
            self.record_energy(
                self.animals.items[i].id,
                "basal",
                current,
                self.resources.energy_balance(reserve).unwrap_or(0.),
                -basal.min(current),
            );
            if health_observed {
                self.health_trace.as_mut().unwrap().record(self.tick,&self.animals.items[i],&self.resources,
                    "basal",None,serde_json::json!({"requested_e":basal,"paid_e":basal.min(current),"reserve_before":current}));
            }
            self.diagnostics.herbivore_basal_e += basal.min(current);
            // Issue #85 (opt-in, stage 1b): upkeep of fangs and muscles.
            if let Some(u) = &unified {
                self.unified_upkeep(i, u)?;
            }
            self.diagnostics.phase21_basal_e_requested += basal;
            self.diagnostics.phase21_basal_e_unpaid += (basal - current).max(0.);
            // Vision is strictly local: the grid only returns plants inside the gene-defined radius.
            let may_feed =
                (!h.satiety_enabled || self.animals.items[i].feeding_active) && !plants_protected;
            if plants_protected {
                self.diagnostics.herbivore_plant_protection_blocked_ticks += 1;
            }
            if h.satiety_enabled && !may_feed {
                self.diagnostics.herbivore_satiety_blocked_ticks += 1;
            }
            let color_memory = if h.color_learning_enabled {
                self.plant_color_learning.get(&self.animals.items[i].id)
            } else {
                None
            };
            let observed_reserve_fraction = foraging_observed.then(|| {
                self.resources.energy_balance(reserve).unwrap_or(0.)
                    / (f64::from(hp_max) * h.max_energy_per_hp)
            });
            // Issue #90 (opt-in): a hunter at or above the diet value sets plants aside until its
            // reserve runs low, and looks for prey and carcasses instead.
            let plants_set_aside = match &unified {
                Some(u) if u.hunt_first_diet > 0. => {
                    self.unified_value(i) >= u.hunt_first_diet
                        && self.resources.energy_balance(reserve).unwrap_or(0.)
                            / (f64::from(hp_max) * h.max_energy_per_hp)
                            >= u.hunt_first_reserve
                }
                _ => false,
            };
            let mut target = if !may_feed || plants_set_aside {
                None
            } else if let Some(memory) = color_memory {
                let reserve_fraction = self.resources.energy_balance(reserve).unwrap_or(0.)
                    / (f64::from(hp_max) * h.max_energy_per_hp);
                self.plant_grid
                    .nearest_allowed(&self.plants, x, y, vision, |color| {
                        memory.allows(color, reserve_fraction)
                    })
            } else {
                self.plant_grid.nearest(&self.plants, x, y, vision)
            };
            let mut hungry_color_recheck = false;
            let recovery_enabled = h.hungry_color_recheck_enabled
                && h.hungry_color_recovery_enabled
                && h.color_learning_enabled;
            let id = self.animals.items[i].id;
            let mut recovery_active = recovery_enabled && self.hungry_color_recovery.contains(&id);
            let mut recovery_released = false;
            if recovery_active {
                let fraction = self.resources.energy_balance(reserve).unwrap_or(0.)
                    / (f64::from(hp_max) * h.max_energy_per_hp);
                if fraction >= 0.30 {
                    self.hungry_color_recovery.remove(&id);
                    recovery_active = false;
                    recovery_released = true;
                }
            }
            if h.hungry_color_recheck_enabled && may_feed && !plants_set_aside {
                if let Some(memory) = color_memory {
                    let fraction = self.resources.energy_balance(reserve).unwrap_or(0.)
                        / (f64::from(hp_max) * h.max_energy_per_hp);
                    let edible = |j: usize| {
                        self.resources
                            .nutrient_balance(self.plants.items[j].body)
                            .unwrap_or(0.)
                            > 0.
                    };
                    if (fraction < 0.25 || recovery_active) && !target.is_some_and(edible) {
                        let nearest_edible =
                            self.plant_grid
                                .nearest_where(&self.plants, x, y, vision, edible);
                        if nearest_edible.is_some()
                            && self
                                .plant_grid
                                .nearest_where(&self.plants, x, y, vision, |j| {
                                    edible(j) && memory.allows(self.plants.items[j].color, fraction)
                                })
                                .is_none()
                        {
                            // Tolerance 1 for the selected edible target in this tick only.
                            target = nearest_edible;
                            hungry_color_recheck = true;
                            if recovery_enabled && !recovery_active {
                                self.hungry_color_recovery.insert(id);
                                recovery_active = true;
                            }
                        }
                    }
                }
            }
            if target.is_some() {
                self.diagnostics.herbivore_target_ticks += 1;
            } else {
                self.diagnostics.herbivore_search_without_target += 1;
                if may_feed {
                    self.diagnostics.phase20_feeding_no_target_ticks += 1;
                }
            }
            if target.is_some() && self.animals.items[i].target.is_none() {
                self.diagnostics.herbivore_target_acquisitions += 1;
            }
            // Phase 32: nearest predator in detection radius triggers flight before plant pursuit.
            // No free movement: the existing energy-limited movement step pays for fleeing.
            let threat = if h.predator_evasion_enabled {
                self.carnivores
                    .iter()
                    .filter_map(|p| {
                        let (dx, dy) = g.delta(p.x, p.y, x, y);
                        let d2 = dx * dx + dy * dy;
                        if d2 < h.predator_detection_radius * h.predator_detection_radius {
                            Some((d2, dx, dy))
                        } else {
                            None
                        }
                    })
                    .min_by(|a, b| a.0.total_cmp(&b.0))
            } else {
                None
            };
            // Issue #85 (opt-in): animals at least `prey_margin` higher in diet value are
            // predators too; the nearest predator of either kind is the threat.
            let mut unified_threatened = false;
            // Issue #91 stage 0 (observation): the one-body animal that threatens this one.
            let mut threat_j = None;
            let threat = match &unified {
                Some(u) if h.predator_evasion_enabled => {
                    let own = self.unified_threat(i, x, y, h.predator_detection_radius, u);
                    unified_threatened = own.is_some();
                    threat_j = own.map(|t| t.3);
                    let own = own.map(|(d2, dx, dy, _)| (d2, dx, dy));
                    match (threat, own) {
                        (Some(a), Some(b)) => Some(if b.0 < a.0 { b } else { a }),
                        (a, b) => a.or(b),
                    }
                }
                _ => threat,
            };
            // Issue #80 (opt-in): weigh the danger of carnivores against hunger. The danger is
            // where the herbivore last saw a carnivore (now, or remembered); it stays a danger
            // until the herbivore is `flee_until_factor` detection radii away.
            let fear = (self.animals.items[i].genes.fear + self.animals.items[i].learned_fear)
                .clamp(0., 1.);
            let risk = self.config.herbivore_risk.clone();
            let mut danger_point = None;
            let mut risk_threat = None;
            let mut accepts_here = false;
            if let Some(r) = &risk {
                let id = self.animals.items[i].id;
                if let Some((_, dx, dy)) = threat {
                    self.herbivore_danger.insert(
                        id,
                        super::herbivore_risk::DangerMemory {
                            x: x - dx,
                            y: y - dy,
                            ticks_left: r.memory_ticks,
                        },
                    );
                } else {
                    let expired = match self.herbivore_danger.get_mut(&id) {
                        Some(m) if m.ticks_left > 0 => {
                            m.ticks_left -= 1;
                            false
                        }
                        Some(_) => true,
                        None => false,
                    };
                    if expired {
                        self.herbivore_danger.remove(&id);
                    }
                }
                danger_point = self.herbivore_danger.get(&id).map(|m| (m.x, m.y));
                if let Some(point) = danger_point {
                    let capacity = f64::from(hp_max) * h.max_energy_per_hp;
                    let hunger = (1.
                        - self.resources.energy_balance(reserve).unwrap_or(0.) / capacity)
                        .clamp(0., 1.);
                    let flee_radius = h.predator_detection_radius * r.flee_until_factor as f32;
                    let distance = g.dist2(point.0, point.1, x, y).sqrt();
                    if distance < flee_radius {
                        risk_threat = Some((distance, flee_radius));
                        accepts_here = super::herbivore_risk::accepts(
                            r,
                            hunger,
                            fear,
                            super::herbivore_risk::danger_at(
                                x,
                                y,
                                g.image_near(x, y, point.0, point.1),
                                flee_radius,
                            ),
                        );
                    }
                    // A plant near the danger is a target only when its danger is accepted;
                    // otherwise look for the nearest allowed plant whose danger is accepted.
                    let plant_radius = h.predator_detection_radius * r.plant_danger_factor as f32;
                    let accepted = |j: usize| {
                        let p = &self.plants.items[j];
                        super::herbivore_risk::accepts(
                            r,
                            hunger,
                            fear,
                            super::herbivore_risk::danger_at(
                                p.x,
                                p.y,
                                g.image_near(p.x, p.y, point.0, point.1),
                                plant_radius,
                            ),
                        )
                    };
                    if target.is_some_and(|t| !accepted(t)) {
                        let fraction = 1. - hunger;
                        let allowed = |j: usize| {
                            if hungry_color_recheck {
                                self.resources
                                    .nutrient_balance(self.plants.items[j].body)
                                    .unwrap_or(0.)
                                    > 0.
                            } else if let Some(memory) = color_memory {
                                memory.allows(self.plants.items[j].color, fraction)
                            } else {
                                true
                            }
                        };
                        target = self
                            .plant_grid
                            .nearest_where(&self.plants, x, y, vision, |j| {
                                accepted(j) && allowed(j)
                            });
                    }
                }
            }
            let (threat_distance, detection_radius) = match (&risk, risk_threat) {
                (None, _) => (
                    threat.map(|(d2, _, _)| d2.sqrt()),
                    h.predator_detection_radius,
                ),
                (Some(_), Some((distance, radius))) => (Some(distance), radius),
                (Some(_), None) => (None, h.predator_detection_radius),
            };
            let mut action = Policy {
                fear,
                aggression: self.animals.items[i].genes.aggression,
                detection_radius,
                flee_threshold: 0.,
            }
            .choose(Perception {
                threat_distance,
                food_visible: target.is_some(),
                satiated: !may_feed,
                energy_fraction: (reserve_e_before / 60.).clamp(0., 1.) as f32,
            });
            // Issue #80: a herbivore that accepts the danger where it stands goes for its
            // (accepted) food instead of fleeing or standing its ground.
            if accepts_here
                && target.is_some()
                && matches!(action, Action::Flee | Action::StandGround)
            {
                action = Action::Pursue;
            }
            if action == Action::Flee && target.is_some() {
                self.carnivore_debug.herbivore_flee_with_plant_visible += 1;
            }
            if let Some((d2, _, _)) = threat {
                if d2.sqrt() > h.predator_detection_radius * 0.85 {
                    self.carnivore_debug
                        .herbivore_threat_near_detection_boundary += 1;
                }
            }
            self.animals.items[i].defense_active =
                action == Action::StandGround && threat.is_some();
            if threat.is_some() {
                self.animals.items[i].learned_fear =
                    (self.animals.items[i].learned_fear + 0.0001).min(0.15);
            } else {
                self.animals.items[i].learned_fear =
                    (self.animals.items[i].learned_fear - 0.00002).max(-0.10);
            }
            // Issue #80: flee/pursue observation (no-op unless enabled).
            let risk_reserve_fraction = self.resources.energy_balance(reserve).unwrap_or(0.)
                / (f64::from(hp_max) * h.max_energy_per_hp);
            self.observe_risk_action(
                self.animals.items[i].id,
                action,
                if risk.is_some() {
                    risk_threat.is_some()
                } else {
                    threat.is_some()
                },
                risk_reserve_fraction,
            );
            // Issue #85 (opt-in): one body; an animal may hunt an eligible animal instead of
            // looking for plants, with probability equal to its diet value. Plant protection
            // does not stop hunting; a full stomach does.
            if unified_threatened {
                self.unified.debug.threat_ticks += 1;
            }
            let may_hunt = !h.satiety_enabled || self.animals.items[i].feeding_active;
            // Issue #89 (opt-in): a hunter may go for a carcass instead of live prey.
            let scavenge = match &unified {
                Some(u)
                    if u.carcass_ticks > 0
                        && may_hunt
                        && !matches!(action, Action::Flee | Action::StandGround) =>
                {
                    self.unified_choose_carcass(i, x, y, vision, speed, target.is_some(), u)
                }
                _ => None,
            };
            let hunt = match &unified {
                Some(u)
                    if scavenge.is_none()
                        && may_hunt
                        && !matches!(action, Action::Flee | Action::StandGround) =>
                {
                    self.unified_choose_prey(i, x, y, vision, speed, target.is_some(), u)
                }
                _ => None,
            };
            if hunt.is_some() || scavenge.is_some() {
                target = None;
            }
            let (tx, ty, plant_id) = if action == Action::Flee {
                // Issue #80: with `herbivore_risk`, flee from the danger point (the carnivore
                // seen now, or the remembered place).
                let (d2, dx, dy) = match (risk.is_some(), danger_point) {
                    (true, Some((px, py))) => {
                        let (dx, dy) = g.delta(px, py, x, y);
                        (dx * dx + dy * dy, dx, dy)
                    }
                    _ => threat.unwrap(),
                };
                self.carnivore_debug.herbivore_predator_detected_ticks += 1;
                let norm = d2.sqrt().max(0.001);
                let flee_speed = speed * h.predator_flee_speed_multiplier;
                (x + dx / norm * flee_speed, y + dy / norm * flee_speed, None)
            } else if action == Action::StandGround {
                (x, y, None)
            } else if let Some(k) = scavenge {
                let c = &self.carcasses.items[k];
                (c.x, c.y, None)
            } else if let Some(j) = hunt {
                let p = &self.animals.items[j];
                (p.x, p.y, None)
            } else if let Some(pi) = target {
                let p = &self.plants.items[pi];
                (p.x, p.y, Some(p.id))
            } else {
                // Persist a direction for 30..100 ticks instead of drawing a new random
                // direction every tick. This produces long-range correlated exploration.
                let a = &mut self.animals.items[i];
                if a.exploration_ticks == 0 {
                    a.exploration_heading = self.rng.unit() * std::f32::consts::TAU;
                    a.exploration_ticks = 30 + (self.rng.next_u64() % 71) as u32;
                }
                a.exploration_ticks -= 1;
                // Reflect from world edges, without getting stuck against a wall.
                let mut vx = a.exploration_heading.cos();
                let mut vy = a.exploration_heading.sin();
                // Issue #87 stage 1: no walls to turn at when the edges meet.
                if !g.wrap {
                    let turned = ((x <= 0. && vx < 0.)
                        || (x >= self.config.world.width && vx > 0.))
                        || ((y <= 0. && vy < 0.) || (y >= self.config.world.height && vy > 0.));
                    if (x <= 0. && vx < 0.) || (x >= self.config.world.width && vx > 0.) {
                        vx = -vx;
                    }
                    if (y <= 0. && vy < 0.) || (y >= self.config.world.height && vy > 0.) {
                        vy = -vy;
                    }
                    // Issue #87 stage 0 (observation): headings turned back at a wall.
                    if turned {
                        self.edge.animal_wall_turns += 1;
                    }
                }
                a.exploration_heading = vy.atan2(vx);
                (x + vx * speed, y + vy * speed, None)
            };
            // Issue #90 stage 0 (observation): why the animal hunted or did not, and whether
            // it went to a plant instead (reads only).
            if unified.is_some() {
                use super::unified::{why_class, WHY_CARCASS, WHY_FLEE, WHY_FULL};
                let why = if !may_hunt {
                    WHY_FULL
                } else if matches!(action, Action::Flee | Action::StandGround) {
                    WHY_FLEE
                } else if scavenge.is_some() {
                    WHY_CARCASS
                } else {
                    self.unified.why
                };
                let class = why_class(self.unified_value(i));
                // Issue #91 stage 0 (observation): what the animal fled from.
                let flee = (why == WHY_FLEE).then(|| match threat_j {
                    Some(j) => self.unified_flee_from(i, j),
                    None => (2, false),
                });
                let fled_chase = why == WHY_FLEE && self.unified_has_chase(i);
                // Issue #92 stage 0 (observation): resistance of the animal.
                let genes = &self.animals.items[i].genes;
                let resistance = [genes.toxin_resistance, genes.typed_resistance[1]];
                // Issue #93 stage 0b (observation): the hunter's generation group.
                let group = self.hunter_group(self.animals.items[i].id);
                let value = self.unified_value(i);
                // Issue #93 stage 0 (observation): body and state of the animal.
                let a = &self.animals.items[i];
                let stomach_n = self.resources.nutrient_balance(a.stomach).unwrap_or(0.);
                let state = [
                    f64::from(a.genes.adult_max_hp),
                    f64::from(a.genes.speed),
                    f64::from(a.genes.vision),
                    f64::from(a.genes.aggression),
                    f64::from(a.genes.fear),
                    f64::from(a.age),
                    risk_reserve_fraction,
                    stomach_n / h.stomach_capacity_n,
                    f64::from(a.hp / a.genes.adult_max_hp),
                ];
                let hunter_state = [
                    value,
                    f64::from(a.genes.speed),
                    f64::from(a.genes.vision),
                    f64::from(a.genes.adult_max_hp),
                    f64::from(a.genes.aggression),
                    f64::from(a.genes.fear),
                    f64::from(a.genes.toxin_resistance),
                    risk_reserve_fraction,
                    f64::from(a.age),
                ];
                let d = &mut self.unified.debug;
                for (sum, x) in d.state_sum[class].iter_mut().zip(state) {
                    *sum += x;
                }
                if let Some(g) = group {
                    d.hg_ticks[g] += 1;
                    d.hg_why[g][why] += 1;
                    for (sum, x) in d.hg_state[g].iter_mut().zip(hunter_state) {
                        *sum += x;
                    }
                }
                d.chase_fled[class] += u64::from(fled_chase);
                for (sum, r) in d.resistance_sum[class].iter_mut().zip(resistance) {
                    *sum += f64::from(r);
                }
                if let Some((from, targeted)) = flee {
                    d.flee_from[class][from] += 1;
                    d.flee_targeted[class] += u64::from(targeted);
                }
                d.why[class][why] += 1;
                if plant_id.is_some() {
                    d.why_plant[class][why] += 1;
                    let bin = if risk_reserve_fraction < 0.3 {
                        0
                    } else if risk_reserve_fraction < 0.6 {
                        1
                    } else {
                        2
                    };
                    d.plant_reserve[class][bin] += 1;
                }
            }
            let (dx, dy) = g.delta(x, y, tx, ty);
            let dist = (dx * dx + dy * dy).sqrt();
            let energy = self.resources.energy_balance(reserve).unwrap_or(0.).max(0.);
            let movement_cost = h.movement_energy_per_unit * (hp_max as f64 / 60.).powf(0.75);
            // Issue #91 (opt-in): a hunter chasing prey moves `chase_speed_multiplier` times its
            // speed.
            let chase = match &unified {
                Some(u) if hunt.is_some() && u.chase_speed_multiplier > 0. => {
                    Some(u.chase_speed_multiplier as f32)
                }
                _ => None,
            };
            let desired_distance = dist.min(if action == Action::Flee {
                speed * h.predator_flee_speed_multiplier
            } else if let Some(m) = chase {
                speed * m
            } else {
                speed
            });
            self.diagnostics.phase21_movement_e_requested +=
                desired_distance as f64 * movement_cost;
            // Compute the actual in-world destination before charging movement energy.
            // Use f64 for cost arithmetic and never debit more than the account balance.
            let affordable = if movement_cost > 0.0 {
                (energy / movement_cost).min(desired_distance as f64) as f32
            } else {
                desired_distance
            };
            let step = affordable.min(desired_distance);
            self.diagnostics.phase21_movement_e_unpaid +=
                (desired_distance - step) as f64 * movement_cost;
            if step > 0. && dist > 0. {
                let (ux, uy) = (x + dx / dist * step, y + dy / dist * step);
                let (nx, ny) = g.place(ux, uy);
                // Issue #87 stage 0 (observation): moves shortened by a wall.
                let pushed = !g.wrap && (nx != ux || ny != uy);
                self.edge.animal_moves += 1;
                self.edge.animal_wall_pushes += u64::from(pushed);
                if action == Action::Flee {
                    self.edge.flee_moves += 1;
                    self.edge.flee_wall_pushes += u64::from(pushed);
                }
                let (mx, my) = g.delta(x, y, nx, ny);
                let traveled = ((mx as f64).powi(2) + (my as f64).powi(2)).sqrt();
                let charge = (traveled * movement_cost).min(energy);
                if charge > 0. {
                    self.ledger.dissipate_heat(&mut self.resources,reserve,charge).map_err(|e|
      format!("movement tick={} animal={:?} reserve={:?} balance={:.17} charge={:.17} cost_per_unit={:.17} distance={:.9}: {e:?}",
       self.tick,self.animals.items[i].id,reserve,energy,charge,movement_cost,traveled)
     )?;
                    self.unified_note_cost(
                        self.animals.items[i].id,
                        super::unified::COST_MOVE,
                        charge,
                    );
                }
                self.record_energy(
                    self.animals.items[i].id,
                    "movement",
                    energy,
                    self.resources.energy_balance(reserve).unwrap_or(0.),
                    -charge,
                );
                self.diagnostics.herbivore_movement_e += charge;
                if action == Action::Flee {
                    self.carnivore_debug.herbivore_flee_distance += traveled;
                }
                if target.is_some() {
                    self.diagnostics.herbivore_target_distance += traveled;
                } else {
                    self.diagnostics.herbivore_exploration_steps += 1;
                    self.diagnostics.herbivore_exploration_distance += traveled;
                }
                let a = &mut self.animals.items[i];
                a.x = nx;
                a.y = ny;
            }
            if trace_window
                && (self.focal_trace_id == Some(self.animals.items[i].id)
                    || self.behavior_trace_subject == Some(self.animals.items[i].id))
            {
                self.focal_trace.push(serde_json::json!({
                    "phase": "behavior", "tick": self.tick,
                    "id":[self.animals.items[i].id.index,self.animals.items[i].id.generation],
                    "position_before": [x,y], "position_after": [self.animals.items[i].x,self.animals.items[i].y],
                    "action": format!("{action:?}"), "may_feed": may_feed,
                    "target": target.map(|j| {
                        let p = &self.plants.items[j];
                        serde_json::json!({"id":[p.id.index,p.id.generation],"x":p.x,"y":p.y,
                            "body_n":self.resources.nutrient_balance(p.body).unwrap_or(0.)})
                    }),
                    "threat": threat, "predators": self.carnivores.iter().map(|p|
                        serde_json::json!({"id":[p.id.index,p.id.generation],"x":p.x,"y":p.y})).collect::<Vec<_>>(),
                    "learned_fear": self.animals.items[i].learned_fear,
                    "energy_before": reserve_e_before, "movement_energy": energy,
                    "desired_distance": desired_distance, "actual_step": step,
                    "exploration_before": exploration_before,
                    "exploration_after": [self.animals.items[i].exploration_heading,
                        self.animals.items[i].exploration_ticks as f32],
                    "rng_before": rng_before, "rng_after": format!("{:?}",self.rng),
                }));
            }
            self.animals.items[i].target = plant_id;
            if let (Some(j), Some(u)) = (hunt, &unified) {
                self.unified_bite(i, j, u)?;
            }
            if let (Some(k), Some(u)) = (scavenge, &unified) {
                self.unified_eat_carcass(i, k, u)?;
            }
            self.animals.items[i].age = self.animals.items[i].age.saturating_add(1);
            self.animals.items[i].reproduction_cooldown = self.animals.items[i]
                .reproduction_cooldown
                .saturating_sub(1);
            let (ax, ay) = (self.animals.items[i].x, self.animals.items[i].y);
            let mut feeding_outcome = None;
            let decision = if let Some((stomach_before, reserve_before, feeding_before)) =
                before_feeding
            {
                let mut visible = 0_u64;
                let mut visible_n = 0_u64;
                let mut visible_ne = 0_u64;
                let mut color_rejected_n = 0_u64;
                let mixed_observation = self.config.toxin.experimental_plant_toxicity_colors;
                let inherited = self.config.toxin.experimental_inherited_plant_colors;
                let mut color_visible = [0_u64; 2];
                let mut color_in_range = [0_u64; 2];
                let mut color_rejected = [0_u64; 2];
                let stomach_n = self
                    .resources
                    .nutrient_balance(self.animals.items[i].stomach)
                    .unwrap_or(0.);
                let can_ingest = h.feeding_nutrients_per_tick > 0.
                    && (!h.satiety_enabled
                        || h.feeding_nutrient_absorption == 0.
                        || stomach_n < h.stomach_capacity_n);
                let mut visible_by_toxicity = [0_u64; 2];
                let mut rejected_by_toxicity = [0_u64; 2];
                let mut in_range_by_toxicity = [0_u64; 2];
                let memory = h
                    .color_learning_enabled
                    .then(|| self.plant_color_learning.get(&self.animals.items[i].id))
                    .flatten();
                for p in &self.plants.items {
                    let in_vision = g.dist2(x, y, p.x, p.y) <= vision * vision;
                    if mixed_observation
                        && g.dist2(ax, ay, p.x, p.y) <= range * range
                        && self.resources.nutrient_balance(p.body).unwrap_or(0.) > 0.
                    {
                        in_range_by_toxicity[usize::from(p.produces_toxin)] += 1;
                    }
                    if in_vision {
                        visible += 1;
                        let n = self.resources.nutrient_balance(p.body).unwrap_or(0.);
                        let e = self.resources.energy_balance(p.reserve).unwrap_or(0.);
                        if n > 0. {
                            visible_n += 1;
                            if inherited {
                                let color = usize::from(p.color == 0xb86be3ff);
                                color_visible[color] += 1;
                                if can_ingest
                                    && may_feed
                                    && g.dist2(x, y, p.x, p.y) <= range * range
                                {
                                    color_in_range[color] += 1;
                                }
                                if memory.is_some_and(|m| {
                                    !m.allows(p.color, observed_reserve_fraction.unwrap())
                                }) {
                                    color_rejected[color] += 1;
                                }
                            }
                            if mixed_observation {
                                visible_by_toxicity[usize::from(p.produces_toxin)] += 1;
                            }
                            if memory.is_some_and(|m| {
                                !m.allows(p.color, observed_reserve_fraction.unwrap())
                            }) {
                                color_rejected_n += 1;
                                if mixed_observation {
                                    rejected_by_toxicity[usize::from(p.produces_toxin)] += 1;
                                }
                            }
                            if e > 0. {
                                visible_ne += 1;
                            }
                        }
                    }
                }
                let observed_target = target.map(|j| {let p=&self.plants.items[j];serde_json::json!({"id":[p.id.index,p.id.generation],
                        "distance_after":((ax-p.x).powi(2)+(ay-p.y).powi(2)).sqrt(),
                        "in_range":(ax-p.x).powi(2)+(ay-p.y).powi(2) <= range*range,
                        "n":self.resources.nutrient_balance(p.body).unwrap_or(0.),"e":self.resources.energy_balance(p.reserve).unwrap_or(0.)})});
                let mixed = serde_json::json!({"visible":visible_by_toxicity,"rejected":rejected_by_toxicity,
                    "in_range":in_range_by_toxicity,"target_toxic":target.map(|j| self.plants.items[j].produces_toxin)});
                let inherited_choice = inherited.then(|| {
                    let mut remembered = [false; 2];
                    if let Some(memory) = memory {
                        for (color, _) in memory.harm_scores() {
                            if color == 0x4ecb7000 { remembered[0] = true; }
                            if color == 0xb86be300 { remembered[1] = true; }
                        }
                    }
                    serde_json::json!({"visible":color_visible,"in_range":color_in_range,
                        "rejected":color_rejected,"both_remembered":remembered.iter().all(|&v| v),
                        "target":target.map(|j| usize::from(self.plants.items[j].color == 0xb86be3ff)),
                        "target_toxic":target.map(|j| self.plants.items[j].produces_toxin)})
                });
                let mut event = serde_json::json!({"id":[self.animals.items[i].id.index,self.animals.items[i].id.generation],"tick":self.tick,
                    "plants":self.plants.len(),"plant_protected":plants_protected,"satiety_blocked":h.satiety_enabled && !self.animals.items[i].feeding_active,
                    "may_feed":may_feed,"action":format!("{action:?}"),"visible":visible,"visible_n":visible_n,"visible_ne":visible_ne,"color_rejected_visible_n":color_rejected_n,
                    "position_before":[x,y],"position_after":[ax,ay],"vision":vision,"range":range,
                    "desired_step":desired_distance,"affordable_step":step,"movement_energy":energy,
                    "reserve_e":self.resources.energy_balance(reserve).unwrap_or(0.),
                    "mixed":mixed,
                    "stomach_n_before_digest":stomach_before,"digested_n":digested_n,
                    "stomach_n_before_feeding":self.resources.nutrient_balance(self.animals.items[i].stomach).unwrap_or(0.),
                    "reserve_e_before_tick":reserve_before,"hp_before_feeding":self.animals.items[i].hp,
                    "reserve_fraction_at_choice":observed_reserve_fraction,
                    "max_reserve_e":f64::from(hp_max)*h.max_energy_per_hp,
                    "hungry_color_recheck":hungry_color_recheck,
                    "recovery_active":recovery_active,"recovery_released":recovery_released,
                    "energy_threshold":f64::from(hp_max)*h.max_energy_per_hp*h.reproduction_min_energy_fraction,
                    "feeding_active_before":feeding_before,"feeding_active":self.animals.items[i].feeding_active,
                    "streak_before":prior_streak,"streak_after":self.animals.items[i].well_fed_ticks,
                    "target": observed_target});
                if let Some(choice) = inherited_choice {
                    event["inherited_choice"] = choice;
                }
                Some(event)
            } else {
                None
            };
            if let Some(pi) = target {
                let (px, py) = (self.plants.items[pi].x, self.plants.items[pi].y);
                let d2 = g.dist2(px, py, ax, ay);
                if d2 > range * range && may_feed {
                    self.diagnostics.phase20_feeding_target_out_of_range_ticks += 1;
                }
                if d2 <= range * range {
                    let pbody = self.plants.items[pi].body;
                    let pres = self.plants.items[pi].reserve;
                    let ares = self.animals.items[i].reserve;
                    let cell = self.plants.items[pi].cell;
                    let detritus = self.land.cells[cell].detritus;
                    let available = self.resources.nutrient_balance(pbody).unwrap_or(0.);
                    let stomach = self.animals.items[i].stomach;
                    // Issue #78 (opt-in): the diet value scales plant gains; exactly 1 otherwise.
                    let diet = self.diet_factor(self.animals.items[i].id, false);
                    let base_absorption = h.feeding_nutrient_absorption * diet;
                    let base_gain_fraction = h.feeding_energy_gain_fraction * diet;
                    // Issue #92 (opt-in): a resistant eater keeps more of a toxic plant, out of
                    // what would have gone to detritus or heat.
                    let tox = &self.config.toxin;
                    let (absorption, gain_fraction) = if tox.enabled
                        && tox.toxic_plant_bonus > 0.
                        && self.plants.items[pi].produces_toxin
                    {
                        let kind = if tox.herbivore_multi_toxin_enabled {
                            self.plants.items[pi].toxin_type.0 as usize
                        } else {
                            0
                        };
                        let mut loads = [0.; 16];
                        loads[kind] = 1.;
                        let boost =
                            1. + tox.toxic_plant_bonus * self.toxic_food_strength_of(i, &loads);
                        (
                            (base_absorption * boost).min(1.),
                            (base_gain_fraction * boost).min(1.),
                        )
                    } else {
                        (base_absorption, base_gain_fraction)
                    };
                    let free_space = if h.satiety_enabled {
                        (h.stomach_capacity_n
                            - self.resources.nutrient_balance(stomach).unwrap_or(0.))
                        .max(0.)
                    } else {
                        f64::INFINITY
                    };
                    let eaten = available.min(h.feeding_nutrients_per_tick).min(
                        if h.satiety_enabled && absorption > 0. {
                            free_space / absorption
                        } else {
                            f64::INFINITY
                        },
                    );
                    // Phase 07.1: chemical exposure is proportional to actual consumed plant matter.
                    // The toxin is a dimensionless concentration, not a newly created energy or nutrient account.
                    if self.config.toxin.enabled
                        && self.plants.items[pi].produces_toxin
                        && eaten > 0.
                    {
                        let dose = crate::toxin::exposure_dose(eaten, &self.config.toxin);
                        if self.config.toxin.herbivore_multi_toxin_enabled {
                            let toxin_type = self.plants.items[pi].toxin_type.0 as usize;
                            if toxin_type == 0 {
                                self.animals.items[i].toxin_load += dose;
                            } else {
                                self.animals.items[i].typed_load[toxin_type] += dose;
                            }
                        } else {
                            self.animals.items[i].toxin_load += dose;
                        }
                        self.animals.items[i].lifetime_toxin_dose += dose;
                        let exposure_type = if self.config.toxin.herbivore_multi_toxin_enabled {
                            self.plants.items[pi].toxin_type.0 as usize
                        } else {
                            0
                        };
                        self.animals.items[i].lifetime_typed_dose[exposure_type] += dose;
                        if self.config.animal_toxin.enabled {
                            self.animal_toxins.plant_intake[exposure_type] += dose;
                        }
                        if h.color_learning_enabled && dose > 0. {
                            self.plant_color_learning
                                .entry(self.animals.items[i].id)
                                .or_default()
                                .ingest(self.plants.items[pi].color, exposure_type, dose);
                        }
                        self.diagnostics.toxin_exposure_events += 1;
                        self.diagnostics.toxin_exposure_total += dose;
                    }
                    // Opt-in: eating plant matter without ingesting toxin is safe evidence
                    // for the visible color. Only the herbivore's own experience is used.
                    if h.color_learning_enabled
                        && h.color_memory_safe_meal_relief > 0.
                        && eaten > 0.
                        && !(self.config.toxin.enabled && self.plants.items[pi].produces_toxin)
                    {
                        let color = self.plants.items[pi].color;
                        if let Some(memory) =
                            self.plant_color_learning.get_mut(&self.animals.items[i].id)
                        {
                            memory.relieve_safe_meal(color, h.color_memory_safe_meal_relief);
                        }
                    }
                    // Issue #92 stage 0 (observation): plant N eaten, by the plant's toxin.
                    if unified.is_some() {
                        let class = super::unified::why_class(self.unified_value(i));
                        let toxic =
                            self.config.toxin.enabled && self.plants.items[pi].produces_toxin;
                        self.unified.debug.plant_eaten_n[class][usize::from(!toxic)] += eaten;
                    }
                    if eaten > 0. {
                        self.diagnostics.herbivore_feeding_events += 1;
                        self.diagnostics.plant_consumed_n += eaten;
                        self.diagnostics.phase20_feeding_in_range_success_ticks += 1;
                    } else {
                        self.diagnostics.phase20_feeding_in_range_zero_n_ticks += 1;
                    }
                    let absorbed = eaten * absorption;
                    self.diagnostics.herbivore_absorbed_n += absorbed;
                    let waste = eaten - absorbed;
                    if absorbed > 0. {
                        self.resources
                            .transfer_nutrients(
                                pbody,
                                if h.satiety_enabled { stomach } else { ares },
                                absorbed,
                            )
                            .map_err(|e| format!("feeding nutrients: {e:?}"))?;
                    }
                    if waste > 0. {
                        self.resources
                            .transfer_nutrients(pbody, detritus, waste)
                            .map_err(|e| format!("feeding waste: {e:?}"))?;
                    }
                    let capacity = (hp_max as f64 * h.max_energy_per_hp
                        - self.resources.energy_balance(ares).unwrap_or(0.))
                    .max(0.);
                    let plant_e = self.resources.energy_balance(pres).unwrap_or(0.);
                    // Transfer chemical energy, do not manufacture it from consumed nutrients.
                    let desired = eaten * 2.;
                    let available_e = plant_e.min(desired);
                    let gained = (available_e * gain_fraction).min(capacity);
                    // Issue #92: what the toxic food bonus added (0 when it is off).
                    if unified.is_some() {
                        let class = super::unified::why_class(self.unified_value(i));
                        let d = &mut self.unified.debug;
                        d.toxic_bonus_n[class] += absorbed - eaten * base_absorption;
                        d.toxic_bonus_e[class] +=
                            gained - (available_e * base_gain_fraction).min(capacity);
                    }
                    self.diagnostics.phase21_feeding_plant_energy_available += available_e;
                    self.diagnostics.phase21_feeding_energy_capacity_blocked +=
                        (available_e * gain_fraction - capacity).max(0.);
                    self.diagnostics.herbivore_feeding_e += gained;
                    let feeding_before = self.resources.energy_balance(ares).unwrap_or(0.);
                    if gained > 0. {
                        self.resources
                            .transfer_energy(pres, ares, gained)
                            .map_err(|e| format!("feeding energy: {e:?}"))?;
                    }
                    // Issue #85 (observation): plant energy by diet level.
                    if unified.is_some() {
                        let v = self.unified_value(i);
                        self.unified.debug.plant_energy_by_level[super::unified::diet_level(v)] +=
                            gained;
                        self.unified.debug.plant_energy_by_class[super::unified::why_class(v)] +=
                            gained;
                        // Issue #93 stage 0b (observation).
                        if let Some(g) = self.hunter_group(self.animals.items[i].id) {
                            self.unified.debug.hg_gain[g] += gained;
                        }
                    }
                    self.record_energy(
                        self.animals.items[i].id,
                        "feeding",
                        feeding_before,
                        self.resources.energy_balance(ares).unwrap_or(0.),
                        gained,
                    );
                    if health_observed {
                        self.health_trace.as_mut().unwrap().record(self.tick,&self.animals.items[i],&self.resources,
                            "feeding",None,serde_json::json!({"eaten_n":eaten,"gained_e":gained,
                            "plant":[self.plants.items[pi].id.index,self.plants.items[pi].id.generation],
                            "available_plant_e":plant_e,"wanted_e":desired}));
                    }
                    if foraging_observed {
                        feeding_outcome = Some(
                            serde_json::json!({"attempted":true,"eaten_n":eaten,"gained_e":gained,
                            "free_stomach_n":if free_space.is_finite(){Some(free_space)}else{None},"energy_capacity":capacity,
                                "available_plant_n":available,"available_plant_e":plant_e,
                                "absorbed_n":absorbed,"waste_n":waste}),
                        );
                    }
                    let dissipated = available_e - gained;
                    if diet < 1. {
                        self.diet_record_herbivore_loss(
                            eaten * h.feeding_nutrient_absorption * (1. - diet),
                            available_e * h.feeding_energy_gain_fraction * (1. - diet),
                        );
                    }
                    if dissipated > 0. {
                        self.ledger
                            .dissipate_heat(&mut self.resources, pres, dissipated)
                            .map_err(|e| format!("digestion heat: {e:?}"))?;
                    }
                }
            }
            if let Some(mut event) = decision {
                event["feeding"] = feeding_outcome.unwrap_or_else(
                    || serde_json::json!({"attempted":false,"eaten_n":0.,"gained_e":0.}),
                );
                event["reserve_e_after_feeding"] =
                    serde_json::json!(self.resources.energy_balance(reserve).unwrap_or(0.));
                self.foraging_trace.as_mut().unwrap().events.push(event);
            }
            // Opt-in forgetting of learned plant-color harm, before this tick's damage.
            if h.color_learning_enabled && h.color_memory_decay_per_tick > 0. {
                if let Some(memory) = self.plant_color_learning.get_mut(&self.animals.items[i].id) {
                    memory.decay(h.color_memory_decay_per_tick);
                }
                // Issue #85 stage 2 (B): a separate prey memory forgets at the same rate.
                if let Some(memory) = self.unified.prey_memory.get_mut(&self.animals.items[i].id) {
                    memory.decay(h.color_memory_decay_per_tick);
                }
            }
            // Clearance and physiological damage; HP is a health state, not a resource balance.
            if self.config.toxin.enabled {
                let t = &self.config.toxin;
                let animal = &mut self.animals.items[i];
                let mut memory = if h.color_learning_enabled {
                    self.plant_color_learning.get_mut(&animal.id)
                } else {
                    None
                };
                // Issue #85 stage 2 (B): toxin harm is shared with a separate prey memory in
                // proportion to the load each memory tracks (empty unless prey_memory_separate).
                let mut prey_memory = if h.color_learning_enabled {
                    self.unified.prey_memory.get_mut(&animal.id)
                } else {
                    None
                };
                // Issue #85 stage 2 (F1): the prey memory may learn more strongly.
                let prey_gain = unified.as_ref().map_or(0., |u| u.prey_learning_gain);
                let load_zero = animal.toxin_load;
                let result = crate::toxin::advance_burden(
                    animal.toxin_load,
                    animal.genes.toxin_resistance,
                    t,
                );
                animal.toxin_load = result.remaining_load;
                if self.config.animal_toxin.enabled {
                    self.animal_toxins.cleared[0] += result.cleared;
                }
                if t.herbivore_multi_toxin_enabled {
                    for toxin_type in 1..t.plant_toxin_type_count as usize {
                        let load = animal.typed_load[toxin_type];
                        let resistance = animal.genes.typed_resistance[toxin_type];
                        let step = crate::toxin::advance_burden(load, resistance, t);
                        animal.typed_load[toxin_type] = step.remaining_load;
                        if self.config.animal_toxin.enabled {
                            self.animal_toxins.cleared[toxin_type] += step.cleared;
                        }
                        if let Some(memory) = memory.as_deref_mut() {
                            memory.observe_damage(
                                toxin_type,
                                load,
                                step.remaining_load,
                                step.damage,
                            );
                        }
                        if let Some(memory) = prey_memory.as_deref_mut() {
                            if prey_gain > 0. {
                                memory.observe_damage_with_gain(
                                    toxin_type,
                                    load,
                                    step.remaining_load,
                                    step.damage,
                                    prey_gain,
                                );
                            } else {
                                memory.observe_damage(
                                    toxin_type,
                                    load,
                                    step.remaining_load,
                                    step.damage,
                                );
                            }
                        }
                        self.diagnostics.toxin_clearance_total += step.cleared;
                        self.diagnostics.resistance_prevented_damage_total += step.prevented_damage;
                        animal.lifetime_prevented_damage += step.prevented_damage;
                        animal.lifetime_toxin_damage += step.damage as f64;
                        if step.damage > 0. {
                            self.diagnostics.toxin_damage_ticks += 1;
                            self.diagnostics.toxin_hp_damage_total += step.damage as f64;
                        }
                        let hp_before = animal.hp;
                        animal.hp -= step.damage;
                        // Issue #93 stage 0b (observation): toxin took the last HP.
                        if hp_before > 0. && animal.hp <= 0. {
                            let zero = super::unified::ZERO_TOXIN;
                            self.death_causes.zeroed_by.insert(animal.id, zero);
                        }
                        if health_observed {
                            self.health_trace.as_mut().unwrap().record(self.tick,animal,&self.resources,
                                "toxin",Some(hp_before),serde_json::json!({"type":toxin_type,"damage":step.damage,"load_before":load}));
                        }
                    }
                }
                if let Some(memory) = memory {
                    memory.observe_damage(0, load_zero, result.remaining_load, result.damage);
                }
                if let Some(memory) = prey_memory {
                    if prey_gain > 0. {
                        memory.observe_damage_with_gain(
                            0,
                            load_zero,
                            result.remaining_load,
                            result.damage,
                            prey_gain,
                        );
                    } else {
                        memory.observe_damage(0, load_zero, result.remaining_load, result.damage);
                    }
                }
                self.diagnostics.toxin_clearance_total += result.cleared;
                self.diagnostics.resistance_prevented_damage_total += result.prevented_damage;
                animal.lifetime_prevented_damage += result.prevented_damage;
                animal.lifetime_toxin_damage += result.damage as f64;
                if result.damage > 0. {
                    self.diagnostics.toxin_damage_ticks += 1;
                    self.diagnostics.toxin_hp_damage_total += result.damage as f64;
                }
                let hp_before = animal.hp;
                animal.hp -= result.damage;
                // Issue #93 stage 0b (observation): toxin took the last HP.
                if hp_before > 0. && animal.hp <= 0. {
                    let zero = super::unified::ZERO_TOXIN;
                    self.death_causes.zeroed_by.insert(animal.id, zero);
                }
                if health_observed {
                    self.health_trace.as_mut().unwrap().record(
                        self.tick,
                        animal,
                        &self.resources,
                        "toxin",
                        Some(hp_before),
                        serde_json::json!({"type":0,"damage":result.damage}),
                    );
                }
            }
            let upkeep_before =
                health_observed.then(|| self.resources.energy_balance(reserve).unwrap_or(0.));
            let paid_before =
                health_observed.then_some(self.animals.items[i].lifetime_resistance_cost);
            if self.config.toxin.resistance_enabled
                && self.resistance_upkeep_exempt != Some(self.animals.items[i].id)
            {
                let animal = &self.animals.items[i];
                let resistance = self
                    .focal_upkeep_override
                    .filter(|(id, _)| *id == animal.id)
                    .map_or(animal.genes.toxin_resistance, |(_, value)| value)
                    as f64;
                let mut cost = crate::toxin::resistance_upkeep(
                    resistance,
                    self.resources.energy_balance(reserve).unwrap_or(0.),
                    &self.config.toxin,
                );
                if self.config.toxin.herbivore_multi_toxin_enabled {
                    let extra = self.animals.items[i].genes.typed_resistance
                        [1..self.config.toxin.plant_toxin_type_count as usize]
                        .iter()
                        .map(|&r| r as f64)
                        .sum::<f64>();
                    cost = ((cost
                        + self.config.toxin.resistance_energy_cost_per_tick
                            * extra
                            * self
                                .config
                                .toxin
                                .additional_type_resistance_upkeep_multiplier)
                        * self.config.toxin.multi_type_resistance_upkeep_multiplier)
                        .min(self.resources.energy_balance(reserve).unwrap_or(0.));
                }
                if cost > 0. {
                    let energy_before = self.resources.energy_balance(reserve).unwrap_or(0.);
                    self.ledger
                        .dissipate_heat(&mut self.resources, reserve, cost)
                        .map_err(|e| format!("resistance upkeep: {e:?}"))?;
                    self.record_energy(
                        self.animals.items[i].id,
                        "resistance_upkeep",
                        energy_before,
                        self.resources.energy_balance(reserve).unwrap_or(0.),
                        -cost,
                    );
                    self.diagnostics.resistance_energy_cost_total += cost;
                    self.animals.items[i].lifetime_resistance_cost += cost;
                    self.unified_note_cost(
                        self.animals.items[i].id,
                        super::unified::COST_RESIST,
                        cost,
                    );
                }
            }
            if health_observed {
                self.health_trace.as_mut().unwrap().record(
                    self.tick,
                    &self.animals.items[i],
                    &self.resources,
                    "resistance_upkeep",
                    None,
                    serde_json::json!({"reserve_before":upkeep_before,
                    "paid_e":self.animals.items[i].lifetime_resistance_cost-paid_before.unwrap()}),
                );
            }
            let energy = self.resources.energy_balance(reserve).unwrap_or(0.);
            if energy <= 1e-9 {
                self.diagnostics.herbivore_zero_energy_ticks += 1;
                self.diagnostics.phase21_starvation_damage_ticks += 1;
                self.diagnostics.phase21_starvation_hp_damage +=
                    (hp_max * h.starvation_hp_fraction) as f64;
                let hp_before = self.animals.items[i].hp;
                self.animals.items[i].hp -= hp_max * h.starvation_hp_fraction;
                // Issue #93 stage 0b (observation): hunger took the last HP.
                if hp_before > 0. && self.animals.items[i].hp <= 0. {
                    let (id, zero) = (self.animals.items[i].id, super::unified::ZERO_HUNGER);
                    self.death_causes.zeroed_by.insert(id, zero);
                }
                if health_observed {
                    self.health_trace.as_mut().unwrap().record(self.tick,&self.animals.items[i],&self.resources,
                        "starvation",Some(hp_before),serde_json::json!({"damage":hp_max*h.starvation_hp_fraction,"reserve_e":energy}));
                }
            }
            if let Some(before) = rng_before {
                let after = format!("{:?}", self.rng);
                if before != after {
                    let a = &self.animals.items[i];
                    self.focal_trace.push(serde_json::json!({
                        "phase":"animal_rng_advance","tick":self.tick,"id":[a.id.index,a.id.generation],
                        "rng_before":before,"rng_after":after,
                        "exploration_before":exploration_before,
                        "exploration_after":[a.exploration_heading,a.exploration_ticks as f32],
                        "target":a.target.map(|id|[id.index,id.generation])
                    }));
                }
            }
        }
        if self
            .behavior_trace_window
            .is_some_and(|(start, end)| (start..=end).contains(&self.tick))
        {
            self.focal_trace.push(serde_json::json!({
                "phase": "rng_post_herbivores", "tick": self.tick, "rng": format!("{:?}",self.rng)
            }));
        }
        if let Some(id) = self.focal_trace_id {
            self.record_focal_state(id, "post_physiology");
        }
        // Remove fully consumed plants only after all feeding requests; return remaining matter and energy.
        let mut j = 0;
        while j < self.plants.items.len() {
            let body = self.plants.items[j].body;
            if self.resources.nutrient_balance(body).unwrap_or(0.) > 0.001 {
                j += 1;
                continue;
            }
            let p = self.plants.items.swap_remove(j);
            if self.config.toxin.experimental_inherited_plant_colors {
                if let Some(trace) = &mut self.foraging_trace {
                    trace.events.push(serde_json::json!({"plant_event":"consumed","color":p.color,"toxic":p.produces_toxin}));
                }
            }
            let detritus = self.land.cells[p.cell].detritus;
            for a in [p.body, p.reserve] {
                let n = self.resources.nutrient_balance(a).unwrap_or(0.);
                let e = self.resources.energy_balance(a).unwrap_or(0.);
                if n > 0. {
                    self.resources
                        .transfer_nutrients(a, detritus, n)
                        .map_err(|e| format!("plant eaten N: {e:?}"))?;
                }
                if e > 0. {
                    self.ledger
                        .dissipate_heat(&mut self.resources, a, e)
                        .map_err(|e| format!("plant eaten E: {e:?}"))?;
                }
            }
            if p.produces_toxin {
                self.diagnostics.toxic_plant_consumed_deaths += 1;
            } else {
                self.diagnostics.nontoxic_plant_consumed_deaths += 1;
            }
            self.entities.despawn(p.id);
            self.deaths += 1;
            self.diagnostics.plant_consumed_deaths += 1;
        }
        // Plant removals above invalidate grid indices (swap_remove). Rebuild before death diagnostics.
        self.plant_grid.rebuild(&self.plants);
        let mut i = 0;
        while i < self.animals.items.len() {
            if self.animals.items[i].hp > 0.
                && self.animals.items[i].age < self.animals.items[i].max_age
            {
                i += 1;
                continue;
            }
            if let Some(trace) = &mut self.health_trace {
                trace.record(self.tick,&self.animals.items[i],&self.resources,
                    "pre_removal",None,serde_json::json!({"trigger":if self.animals.items[i].hp<=0. {"hp_nonpositive"} else {"age_limit"}}));
            }
            // Issue #89 stage 0 (observation): the death's cause.
            let toxic = self.death_record(i);
            let last_index = self.animals.items.len() - 1;
            if i != last_index {
                let moved = self.animals.items[last_index].id;
                if let Some(trace) = &mut self.health_trace {
                    if trace.watches_reproduction(self.tick, moved) {
                        trace.record_reproduction(
                            self.tick,
                            moved,
                            "swap_remove_move",
                            serde_json::json!({"from":last_index,"to":i}),
                        );
                    }
                }
            }
            let a = self.animals.items.swap_remove(i);
            // Issue #89 (opt-in): the toxin it made, kept in its carcass.
            let produced = self.animal_toxins.herbivore_stock(a.id);
            if self.config.animal_toxin.enabled {
                self.animal_toxins.remove_herbivore(&a);
            }
            self.plant_color_learning.remove(&a.id);
            self.unified.prey_memory.remove(&a.id);
            self.unified.founder.remove(&a.id);
            self.unified.hunter_lineage.remove(&a.id);
            self.hungry_color_recovery.remove(&a.id);
            self.diet.remove(a.id);
            self.risk.remove(a.id);
            self.herbivore_danger.remove(&a.id);
            if self.herbivore_terminal_logging {
                self.herbivore_terminal_events
                    .push(super::HerbivoreTerminalEvent::capture(self.tick, &a));
            }
            if self.config.toxin.enabled && a.toxin_load > 0. {
                self.diagnostics.toxin_deaths_with_burden += 1;
                if a.hp <= 0. {
                    self.diagnostics.toxin_deaths_with_burden_and_hp_zero += 1;
                }
            }
            self.diagnostics.phase20_herbivore_death_samples += 1;
            let death_e = self.resources.energy_balance(a.reserve).unwrap_or(0.);
            self.diagnostics.phase21_death_reserve_e_total += death_e;
            self.diagnostics.phase21_death_stomach_n_total +=
                self.resources.nutrient_balance(a.stomach).unwrap_or(0.);
            if death_e <= 1e-9 {
                self.diagnostics.phase21_death_zero_e_count += 1;
            } else {
                self.diagnostics.phase21_death_positive_e_count += 1;
            }
            self.diagnostics.phase20_herbivore_death_reserve_e_total +=
                self.resources.energy_balance(a.reserve).unwrap_or(0.);
            self.diagnostics.phase20_herbivore_death_stomach_n_total +=
                self.resources.nutrient_balance(a.stomach).unwrap_or(0.);
            self.diagnostics.phase20_herbivore_death_nearby_plants_total +=
                self.plant_grid
                    .count_within(&self.plants, a.x, a.y, a.genes.vision) as u64;
            if a.hp <= 0. {
                self.diagnostics.herbivore_hp_deaths += 1;
                if self.resources.energy_balance(a.reserve).unwrap_or(0.) <= 1e-9 {
                    self.diagnostics.phase19_hp_zero_energy_deaths += 1;
                } else {
                    self.diagnostics.phase19_hp_positive_energy_deaths += 1;
                }
            } else {
                self.diagnostics.herbivore_age_deaths += 1;
            }
            let cell =
                self.land
                    .cell_index(a.x, a.y, self.config.world.width, self.config.world.height);
            let detritus = self.land.cells[cell].detritus;
            // Issue #89 (opt-in): the body stays as a carcass instead of returning at once.
            let carcass = self.carcass_ticks() > 0;
            if carcass {
                self.carcass_from_death(&a, toxic, produced)?;
            }
            for account in [a.body, a.reserve, a.stomach] {
                if carcass {
                    break;
                }
                let n = self.resources.nutrient_balance(account).unwrap_or(0.);
                let e = self.resources.energy_balance(account).unwrap_or(0.);
                if n > 0. {
                    self.resources
                        .transfer_nutrients(account, detritus, n)
                        .map_err(|e| format!("herbivore death N: {e:?}"))?;
                }
                if e > 0. {
                    self.ledger
                        .dissipate_heat(&mut self.resources, account, e)
                        .map_err(|e| format!("herbivore death E: {e:?}"))?;
                    if account == a.reserve {
                        self.record_energy(
                            a.id,
                            "removal_heat",
                            e,
                            self.resources.energy_balance(account).unwrap_or(0.),
                            -e,
                        );
                    }
                }
            }
            let remaining = self.resources.energy_balance(a.reserve).unwrap_or(0.);
            self.record_energy(a.id, "removal", 0., remaining, 0.);
            self.entities.despawn(a.id);
            self.deaths += 1;
        }
        self.reproduce_herbivores()?;
        Ok(())
    }

    fn reproduce_herbivores(&mut self) -> Result<(), String> {
        let h = self.config.herbivores.clone();
        let g = self.geometry();
        if !h.reproduction_enabled {
            return Ok(());
        }
        self.plant_grid.rebuild(&self.plants);
        // Global conservation safeguard: prohibit feeding at or below the configured living-plant threshold.
        // The threshold is evaluated once per tick; no N or E is created or destroyed.
        let parents = self.animals.items.len();
        for animal in &mut self.animals.items {
            if animal.age >= h.reproduction_min_age {
                animal.reproduction_age_reached = true;
            }
        }
        let capacity = self.config.world.max_living_entities as usize;
        let plants = self.plants.items.len();
        let mut cutoff = None;
        // Issue #93 stage 0 (observation): reproduction gates by diet class.
        use super::unified::{note_gate, GATE_CAPACITY};
        let observe = super::unified::observing(&self.config);
        let class_of = |w: &World, k: usize| {
            observe.then(|| {
                let id = w.animals.items[k].id;
                super::unified::why_class(w.diet_value(id, false).unwrap_or(0.))
            })
        };
        for i in 0..parents {
            let class = class_of(&*self, i);
            if cutoff.is_none()
                && plants + self.animals.items.len() + self.carnivores.len() >= capacity
            {
                self.diagnostics.herbivore_reproduction_capacity_blocked += 1;
                if !self.health_trace.as_ref().is_some_and(|trace| {
                    trace.observe_reproduction
                        && (trace.window.0..=trace.window.1).contains(&self.tick)
                }) {
                    for k in i..parents {
                        let c = class_of(&*self, k);
                        note_gate(&mut self.unified.debug, c, GATE_CAPACITY);
                    }
                    break;
                }
                cutoff = Some(i);
            }
            let a = &self.animals.items[i];
            let watched = self
                .health_trace
                .as_ref()
                .is_some_and(|trace| trace.watches_reproduction(self.tick, a.id));
            if cutoff.is_some() && !watched {
                note_gate(&mut self.unified.debug, class, GATE_CAPACITY);
                continue;
            }
            let e = self.resources.energy_balance(a.reserve).unwrap_or(0.);
            let emax = a.genes.adult_max_hp as f64 * h.max_energy_per_hp;
            // Phase 24: non-invasive, independent reproduction-gate observations.
            // Each gate is counted independently; cumulative counts can be differenced by time window.
            let body_n_now = self.resources.nutrient_balance(a.body).unwrap_or(0.);
            let reserve_n_now = self.resources.nutrient_balance(a.reserve).unwrap_or(0.);
            let stomach_n_now = self.resources.nutrient_balance(a.stomach).unwrap_or(0.);
            let age_ok = a.age >= h.reproduction_min_age;
            let cooldown_ok = a.reproduction_cooldown == 0;
            let hp_ok = a.hp >= a.genes.adult_max_hp * h.reproduction_min_hp_fraction;
            let energy_ok = e >= emax * h.reproduction_min_energy_fraction;
            let satiety_ok = !h.satiety_reproduction_enabled
                || (h.satiety_enabled && a.well_fed_ticks >= h.reproduction_well_fed_ticks);
            let body_n_ok = body_n_now >= h.offspring_body_nutrients;
            let reserve_n_ok = reserve_n_now >= h.offspring_reserve_nutrients;
            let transfer_e_ok = e >= h.offspring_energy + h.reproduction_work_energy;
            if let Some(first_unprocessed) = cutoff {
                self.health_trace.as_mut().unwrap().record_reproduction(
                    self.tick, a.id, "capacity_blocked", serde_json::json!({
                        "age_ok":age_ok,"cooldown_ok":cooldown_ok,"hp_ok":hp_ok,
                        "energy_ok":energy_ok,"satiety_ok":satiety_ok,"body_n_ok":body_n_ok,
                        "reserve_n_ok":reserve_n_ok,"transfer_e_ok":transfer_e_ok,
                        "hp":a.hp,"hp_threshold":a.genes.adult_max_hp*h.reproduction_min_hp_fraction,
                        "age":a.age,"cooldown":a.reproduction_cooldown,"well_fed_ticks":a.well_fed_ticks,
                        "reserve_e":e,"energy_threshold":emax*h.reproduction_min_energy_fraction,
                        "body_n":body_n_now,"reserve_n":reserve_n_now,"stomach_n":stomach_n_now,
                        "index":i,"first_unprocessed":first_unprocessed,
                        "plants":plants,"herbivores":self.animals.items.len(),
                        "carnivores":self.carnivores.len(),"capacity":capacity,
                        "entry_herbivores":parents,"earlier_births":self.animals.items.len()-parents,
                        "food_evaluated":false
                    }),
                );
                continue;
            }
            if self.focal_trace_id == Some(a.id) || watched {
                let gates = serde_json::json!({
                    "phase": "reproduction_gates", "tick": self.tick,
                    "hp": a.hp, "hp_threshold": a.genes.adult_max_hp * h.reproduction_min_hp_fraction,
                    "reserve_e": e, "energy_threshold": emax * h.reproduction_min_energy_fraction,
                    "body_n": body_n_now, "reserve_n": reserve_n_now, "stomach_n": stomach_n_now,
                    "age_ok": age_ok, "cooldown_ok": cooldown_ok, "hp_ok": hp_ok,
                    "energy_ok": energy_ok, "satiety_ok": satiety_ok, "body_n_ok": body_n_ok,
                    "reserve_n_ok": reserve_n_ok, "transfer_e_ok": transfer_e_ok,
                    "births": a.successful_births, "well_fed_ticks": a.well_fed_ticks,
                    "age":a.age,"cooldown":a.reproduction_cooldown,
                    "index":i, "entry_herbivores":parents,
                });
                if self.focal_trace_id == Some(a.id) {
                    self.focal_trace.push(gates.clone());
                }
                if watched {
                    self.health_trace.as_mut().unwrap().record_reproduction(
                        self.tick,
                        a.id,
                        "reproduction_gates",
                        gates,
                    );
                }
            }
            self.diagnostics.phase25_body_n_total += body_n_now;
            self.diagnostics.phase25_body_n_samples += 1;
            self.diagnostics.phase25_well_fed_ticks_total += a.well_fed_ticks as u64;
            self.diagnostics.phase25_well_fed_samples += 1;
            if !body_n_ok {
                self.diagnostics.phase25_body_n_deficit_samples += 1;
                if reserve_n_now >= h.offspring_body_nutrients {
                    self.diagnostics
                        .phase25_reserve_n_sufficient_when_body_n_low += 1;
                }
            }
            self.diagnostics.phase24_repro_samples += 1;
            self.diagnostics.phase24_repro_age_ready += age_ok as u64;
            self.diagnostics.phase24_repro_cooldown_ready += cooldown_ok as u64;
            self.diagnostics.phase24_repro_hp_ready += hp_ok as u64;
            self.diagnostics.phase24_repro_energy_ready += energy_ok as u64;
            self.diagnostics.phase24_repro_satiety_ready += satiety_ok as u64;
            self.diagnostics.phase24_repro_body_n_ready += body_n_ok as u64;
            self.diagnostics.phase24_repro_reserve_n_ready += reserve_n_ok as u64;
            self.diagnostics.phase24_repro_transfer_e_ready += transfer_e_ok as u64;
            self.diagnostics.phase24_repro_ready_all += (age_ok
                && cooldown_ok
                && hp_ok
                && energy_ok
                && satiety_ok
                && body_n_ok
                && reserve_n_ok
                && transfer_e_ok) as u64;
            self.diagnostics.phase24_repro_reserve_e_total += e;
            self.diagnostics.phase24_repro_reserve_n_total += reserve_n_now;
            self.diagnostics.phase24_repro_stomach_n_total += stomach_n_now;
            // Local food is counted by actual plant accounts, not global plant count.
            let r2 = h.reproduction_food_radius * h.reproduction_food_radius;
            if g.wrap {
                // Issue #87 stage 1: the same sums from the plant grid (nearby cells only);
                // scanning every plant with the seam-aware distance is several times slower.
                let (plants, resources, d) = (&self.plants, &self.resources, &mut self.diagnostics);
                self.plant_grid.for_each_within(
                    plants,
                    a.x,
                    a.y,
                    h.reproduction_food_radius,
                    |j| {
                        let plant = &plants.items[j];
                        d.phase24_repro_local_plant_count_total += 1;
                        d.phase24_repro_local_plant_n_total +=
                            resources.nutrient_balance(plant.body).unwrap_or(0.);
                        d.phase24_repro_local_plant_e_total +=
                            resources.energy_balance(plant.reserve).unwrap_or(0.);
                    },
                );
            } else {
                // Without wrap: exactly the loop as before (plain differences, every plant).
                for plant in &self.plants.items {
                    let dx = plant.x - a.x;
                    let dy = plant.y - a.y;
                    if dx * dx + dy * dy <= r2 {
                        self.diagnostics.phase24_repro_local_plant_count_total += 1;
                        self.diagnostics.phase24_repro_local_plant_n_total +=
                            self.resources.nutrient_balance(plant.body).unwrap_or(0.);
                        self.diagnostics.phase24_repro_local_plant_e_total +=
                            self.resources.energy_balance(plant.reserve).unwrap_or(0.);
                    }
                }
            }
            let energy_bad = e < emax * h.reproduction_min_energy_fraction;
            let other_bad = a.age < h.reproduction_min_age
                || a.reproduction_cooldown > 0
                || a.hp < a.genes.adult_max_hp * h.reproduction_min_hp_fraction
                || (h.satiety_reproduction_enabled
                    && (!h.satiety_enabled || a.well_fed_ticks < h.reproduction_well_fed_ticks))
                || self.resources.nutrient_balance(a.body).unwrap_or(0.)
                    < h.offspring_body_nutrients
                || self.resources.nutrient_balance(a.reserve).unwrap_or(0.)
                    < h.offspring_reserve_nutrients
                || e < h.offspring_energy + h.reproduction_work_energy;
            if energy_bad && !other_bad {
                self.diagnostics.phase21_repro_only_energy_blocked += 1;
            }
            if energy_bad && other_bad {
                self.diagnostics.phase21_repro_multiple_gates_blocked += 1;
            }
            if a.age < h.reproduction_min_age {
                self.diagnostics.phase20_repro_age_blocked += 1;
                note_gate(&mut self.unified.debug, class, super::unified::GATE_AGE);
                continue;
            }
            if a.reproduction_cooldown > 0 {
                self.diagnostics.phase20_repro_cooldown_blocked += 1;
                note_gate(
                    &mut self.unified.debug,
                    class,
                    super::unified::GATE_COOLDOWN,
                );
                continue;
            }
            if a.hp < a.genes.adult_max_hp * h.reproduction_min_hp_fraction {
                self.diagnostics.phase20_repro_hp_blocked += 1;
                note_gate(&mut self.unified.debug, class, super::unified::GATE_HP);
                continue;
            }
            let energy_max = a.genes.adult_max_hp as f64 * h.max_energy_per_hp;
            let energy = self.resources.energy_balance(a.reserve).unwrap_or(0.);
            if energy < energy_max * h.reproduction_min_energy_fraction {
                self.diagnostics.phase20_repro_energy_gate_blocked += 1;
                note_gate(&mut self.unified.debug, class, super::unified::GATE_ENERGY);
                continue;
            }
            if h.satiety_reproduction_enabled
                && (!h.satiety_enabled || a.well_fed_ticks < h.reproduction_well_fed_ticks)
            {
                self.diagnostics.herbivore_reproduction_satiety_blocked += 1;
                self.diagnostics.phase20_repro_satiety_blocked += 1;
                note_gate(&mut self.unified.debug, class, super::unified::GATE_SATIETY);
                continue;
            }
            if h.resource_dependent_reproduction {
                let local_plants = self.plant_grid.count_within(
                    &self.plants,
                    a.x,
                    a.y,
                    h.reproduction_food_radius,
                );
                let chance = (local_plants as f32 / h.reproduction_food_target as f32).min(1.);
                if let Some(c) = class {
                    self.unified.debug.repro_food_chance[c] += f64::from(chance);
                    self.unified.debug.repro_food_draws[c] += 1;
                }
                let failed = self.rng.unit() >= chance;
                if watched {
                    self.health_trace.as_mut().unwrap().record_reproduction(
                        self.tick, a.id, "food_gate",
                        serde_json::json!({"passed":!failed,"local_plants":local_plants,"chance":chance}),
                    );
                }
                if failed {
                    if self.focal_trace_id == Some(a.id) {
                        self.focal_trace.push(serde_json::json!({
                            "phase": "food_gate_failed", "tick": self.tick,
                            "local_plants": local_plants, "chance": chance
                        }));
                    }
                    self.diagnostics.herbivore_reproduction_food_blocked += 1;
                    self.diagnostics.phase20_repro_food_blocked += 1;
                    note_gate(&mut self.unified.debug, class, super::unified::GATE_FOOD);
                    continue;
                }
            }
            self.diagnostics.herbivore_reproduction_attempts += 1;
            let body_n = self.resources.nutrient_balance(a.body).unwrap_or(0.);
            let reserve_n = self.resources.nutrient_balance(a.reserve).unwrap_or(0.);
            if body_n < h.offspring_body_nutrients {
                self.diagnostics.herbivore_reproduction_resource_blocked += 1;
                self.diagnostics.phase20_repro_body_n_blocked += 1;
                note_gate(&mut self.unified.debug, class, super::unified::GATE_BODY_N);
                continue;
            }
            if reserve_n < h.offspring_reserve_nutrients {
                self.diagnostics.herbivore_reproduction_resource_blocked += 1;
                self.diagnostics.phase20_repro_reserve_n_blocked += 1;
                note_gate(
                    &mut self.unified.debug,
                    class,
                    super::unified::GATE_RESERVE_N,
                );
                continue;
            }
            if energy < h.offspring_energy + h.reproduction_work_energy {
                self.diagnostics.herbivore_reproduction_resource_blocked += 1;
                self.diagnostics.phase20_repro_transfer_e_blocked += 1;
                note_gate(
                    &mut self.unified.debug,
                    class,
                    super::unified::GATE_TRANSFER_E,
                );
                continue;
            }
            note_gate(&mut self.unified.debug, class, super::unified::GATE_BORN);
            let parent_id = self.animals.items[i].id;
            let (px, py, genes, body_src, reserve_src, max_age) = {
                let a = &self.animals.items[i];
                (a.x, a.y, a.genes, a.body, a.reserve, a.max_age)
            };
            let mutate = |value: f32,
                          lo: f32,
                          hi: f32,
                          rng: &mut crate::rng::SimulationRng,
                          diagnostics: &mut super::Diagnostics|
             -> f32 {
                if rng.unit() < h.mutation_probability {
                    diagnostics.herbivore_mutations += 1;
                    (value * (1. + (rng.unit() * 2. - 1.) * h.mutation_scale)).clamp(lo, hi)
                } else {
                    value
                }
            };
            let hp = mutate(
                genes.adult_max_hp,
                20.,
                200.,
                &mut self.rng,
                &mut self.diagnostics,
            );
            let mutated_speed = mutate(genes.speed, 0.5, 8., &mut self.rng, &mut self.diagnostics);
            // Experimental control: discard the drawn speed so the RNG sequence is unchanged.
            let speed = if h.speed_mutation_enabled {
                mutated_speed
            } else {
                genes.speed
            };
            let vision = mutate(
                genes.vision,
                20.,
                150.,
                &mut self.rng,
                &mut self.diagnostics,
            );
            // Color has its own deterministic stream and does not consume ecology RNG.
            let color_seed = self.config.seed ^ self.tick.rotate_left(17);
            // Issue #76 (opt-in): body color may mutate separately from the other genes.
            let (color, color_flags) = crate::animals::color::inherit_with_flags(
                genes.body_color,
                color_seed,
                self.births.wrapping_add(1),
                h.body_color_mutation_probability
                    .unwrap_or(h.mutation_probability),
                h.body_color_mutation_scale.unwrap_or(h.mutation_scale),
            );
            let fear = (genes.fear + (self.rng.unit() - 0.5) * 0.12).clamp(0., 1.);
            let aggression = (genes.aggression + (self.rng.unit() - 0.5) * 0.12).clamp(0., 1.);
            let mut resistance = genes.toxin_resistance;
            let mut resistance_mutation_attempted = false;
            if self.config.toxin.resistance_enabled {
                self.diagnostics.resistance_births += 1;
                if self.rng.unit() < self.config.toxin.resistance_mutation_probability as f32 {
                    resistance_mutation_attempted = true;
                    resistance = (resistance
                        + (self.rng.unit() * 2. - 1.)
                            * self.config.toxin.resistance_mutation_scale as f32)
                        .clamp(0., 1.);
                    self.diagnostics.resistance_mutations += 1;
                }
            }
            let mut typed_resistance = genes.typed_resistance;
            if self.config.toxin.herbivore_multi_toxin_enabled
                && self.config.toxin.resistance_enabled
            {
                for (toxin_type, level) in typed_resistance
                    .iter_mut()
                    .enumerate()
                    .take(self.config.toxin.plant_toxin_type_count as usize)
                    .skip(1)
                {
                    let draw = crate::toxin::herbivore_type_draw(
                        self.config.seed,
                        self.births.wrapping_add(1),
                        toxin_type as u16,
                        0,
                    );
                    if draw < self.config.toxin.resistance_mutation_probability {
                        let direction = crate::toxin::herbivore_type_draw(
                            self.config.seed,
                            self.births.wrapping_add(1),
                            toxin_type as u16,
                            1,
                        ) * 2.
                            - 1.;
                        *level = (*level
                            + (direction * self.config.toxin.resistance_mutation_scale) as f32)
                            .clamp(0., 1.);
                        self.diagnostics.resistance_mutations += 1;
                    }
                }
            }
            typed_resistance[0] = resistance;
            let child_genes = HerbivoreGenes {
                adult_max_hp: hp,
                speed,
                vision,
                feeding_range: genes.feeding_range,
                body_color: color,
                fear,
                aggression,
                toxin_resistance: resistance,
                typed_resistance,
            };
            let angle = self.rng.unit() * std::f32::consts::TAU;
            let (x, y) = g.place(px + angle.cos() * 6., py + angle.sin() * 6.);
            let child_body = self
                .resources
                .open(0., 0.)
                .map_err(|e| format!("offspring body: {e:?}"))?;
            let child_reserve = self
                .resources
                .open(0., 0.)
                .map_err(|e| format!("offspring reserve: {e:?}"))?;
            let child_stomach = self
                .resources
                .open(0., 0.)
                .map_err(|e| format!("offspring stomach: {e:?}"))?;
            if let Some(trace) = &mut self.health_trace {
                if trace.watches_reproduction(self.tick, parent_id) {
                    trace.record(
                        self.tick,
                        &self.animals.items[i],
                        &self.resources,
                        "parent_before_birth",
                        None,
                        serde_json::Value::Null,
                    );
                }
            }
            self.resources
                .transfer_nutrients(body_src, child_body, h.offspring_body_nutrients)
                .map_err(|e| format!("offspring body N: {e:?}"))?;
            self.resources
                .transfer_nutrients(reserve_src, child_reserve, h.offspring_reserve_nutrients)
                .map_err(|e| format!("offspring reserve N: {e:?}"))?;
            self.diagnostics
                .phase21_reproduction_offspring_e_transferred += h.offspring_energy;
            self.diagnostics.phase21_reproduction_work_e += h.reproduction_work_energy;
            let parent_energy_before = self.resources.energy_balance(reserve_src).unwrap_or(0.);
            self.resources
                .transfer_energy(reserve_src, child_reserve, h.offspring_energy)
                .map_err(|e| format!("offspring E: {e:?}"))?;
            let before_work = self.resources.energy_balance(reserve_src).unwrap_or(0.);
            self.record_energy(
                parent_id,
                "offspring_transfer",
                parent_energy_before,
                before_work,
                -h.offspring_energy,
            );
            self.unified_note_cost(
                parent_id,
                super::unified::COST_OFFSPRING,
                h.offspring_energy,
            );
            self.ledger
                .dissipate_heat(&mut self.resources, reserve_src, h.reproduction_work_energy)
                .map_err(|e| format!("reproduction work: {e:?}"))?;
            self.record_energy(
                parent_id,
                "reproduction_work",
                before_work,
                self.resources.energy_balance(reserve_src).unwrap_or(0.),
                -h.reproduction_work_energy,
            );
            self.unified_note_cost(
                parent_id,
                super::unified::COST_WORK,
                h.reproduction_work_energy,
            );
            self.animals.items[i].reproduction_cooldown = h.reproduction_cooldown_ticks;
            let id = self.entities.spawn()?;
            // Issue #78 (opt-in): the child's diet value; with effects on it decides the body.
            let child_diet = self.diet_child_value(parent_id, false, id);
            let diet_effects = self.diet_effects();
            let child_max_age = ((max_age as f64) * (0.9 + 0.2 * self.rng.unit() as f64))
                .round()
                .max(1.) as u32;
            let exploration_heading = self.rng.unit() * std::f32::consts::TAU;
            // Opt-in: the offspring is born as a carnivore with the herbivore child's
            // resources and inherited body color (Issue 11, simple version), or, with the diet
            // value acting (Issue #78), when its value is at least 0.5.
            // Issue #85 (opt-in): with one body, every child keeps the herbivore body.
            let unified_body = self.unified_settings().is_some();
            let to_carnivore = match child_diet {
                Some(value) if diet_effects => value >= 0.5 && !unified_body,
                _ => {
                    self.config.carnivores.enabled
                        && crate::animals::carnivore::offspring_is_carnivore(
                            h.carnivore_offspring_probability,
                            self.config.seed,
                            self.tick,
                            id.index as u64,
                        )
                }
            };
            if to_carnivore {
                // Issue #78: carnivore genes the herbivore lineage carried, if any.
                let carried = self.diet_dormant_carnivore(parent_id);
                let c = &self.config.carnivores;
                self.carnivores.push(crate::animals::carnivore::Carnivore {
                    id,
                    x,
                    y,
                    age: 0,
                    max_age: c.max_age_ticks,
                    cooldown: c.reproduction_cooldown_ticks,
                    attack_cooldown: 0,
                    satiety_ticks: 0,
                    stomach: child_stomach,
                    feeding_active: true,
                    body: child_body,
                    reserve: child_reserve,
                    color: child_genes.body_color,
                    speed: match carried {
                        Some(g) => g.speed,
                        None if c.speed_evolution_enabled => {
                            crate::animals::carnivore::initial_speed(
                                c.speed,
                                c.initial_speed_spread,
                                self.config.seed,
                                id.index as u64,
                            )
                        }
                        None => c.speed,
                    },
                    vision: c.vision,
                    ambush_gene: match carried {
                        Some(g) => g.ambush_gene,
                        None => {
                            0.15 + 0.70
                                * ((id.index as u64)
                                    .wrapping_mul(0x9e3779b97f4a7c15)
                                    .rotate_left(17) as u32
                                    as f32
                                    / u32::MAX as f32)
                        }
                    },
                    p42: Default::default(),
                    parent_id: None,
                    search_heading: 0.,
                    search_ticks_left: 0,
                    last_prey_heading: 0.,
                    last_prey_ticks_left: 0,
                });
                if diet_effects {
                    // The child carries the herbivore genes it was born with, and the toxin
                    // genes of both bodies are inherited as usual.
                    self.diet_set_dormant_herbivore(id, child_genes);
                    if self.config.animal_toxin.enabled {
                        self.inherit_herbivore_production(parent_id, id);
                        if self.has_predator_toxin(parent_id) {
                            self.inherit_carnivore_toxin(parent_id, id);
                        }
                    }
                }
                self.species_carnivore_birth(self.carnivores.len() - 1, None, Some(i));
                self.diet_record_birth(parent_id, false, id, child_diet, true);
                self.animals.items[i].successful_births += 1;
                self.carnivore_births += 1;
                self.defense.carnivores_born_from_herbivores += 1;
                // Issue #87 stage 0 (observation): where the parent gave birth.
                let role = self.edge_herbivore_role(parent_id);
                self.edge_birth(px, py, role);
                continue;
            }
            if self.config.animal_toxin.enabled {
                self.inherit_herbivore_production(parent_id, id);
            }
            self.animals.items.push(Herbivore {
                id,
                x,
                y,
                hp: hp * 0.75,
                growth: 0.,
                genes: child_genes,
                learned_fear: 0.,
                defense_active: false,
                toxin_load: 0.,
                typed_load: [0.; 16],
                lifetime_toxin_dose: 0.,
                lifetime_typed_dose: [0.; 16],
                lifetime_toxin_damage: 0.,
                lifetime_prevented_damage: 0.,
                lifetime_resistance_cost: 0.,
                reproduction_age_reached: false,
                successful_births: 0,
                body: child_body,
                reserve: child_reserve,
                stomach: child_stomach,
                feeding_active: true,
                well_fed_ticks: 0,
                age: 0,
                max_age: child_max_age,
                reproduction_cooldown: h.reproduction_cooldown_ticks,
                exploration_heading,
                exploration_ticks: 30,
                target: None,
            });
            if diet_effects {
                if let Some(carried) = self.diet_dormant_carnivore(parent_id) {
                    self.diet_set_dormant_carnivore(id, carried);
                }
                if self.config.animal_toxin.enabled && self.has_predator_toxin(parent_id) {
                    self.inherit_carnivore_toxin(parent_id, id);
                }
            }
            self.species_herbivore_birth(self.animals.items.len() - 1, Some(i));
            // Issue #85 (opt-in, stage 1d b): remember the parent for kin recognition.
            self.unified_record_birth(id, parent_id);
            // Issue #91 stage 0 (observation): births by the parent's and the child's class.
            if let (Some(c), Some(p)) = (child_diet, self.diet_value(parent_id, false)) {
                use super::unified::why_class;
                self.unified.debug.births_by_class[why_class(p)][why_class(c)] += 1;
            }
            // Issue #93 stage 0b (observation): births by the parent's generation group, and the
            // newborn's generations at 0.5 or above.
            if let Some(g) = self.hunter_group(parent_id) {
                self.unified.debug.hg_births[g] += 1;
            }
            // Issue #88 stage 0 (observation).
            self.unified_mimic_event(parent_id, super::unified::MB_BORN);
            self.diet_record_birth(parent_id, false, id, child_diet, false);
            // Stage 3 (observation): hunter lineage of the newborn.
            self.unified_record_hunter_lineage(id, parent_id);
            self.unified_record_hunter_gen(id, parent_id);
            self.record_energy(
                id,
                "birth",
                0.,
                self.resources.energy_balance(child_reserve).unwrap_or(0.),
                h.offspring_energy,
            );
            if let Some(trace) = &mut self.health_trace {
                trace.record(
                    self.tick,
                    self.animals.items.last().unwrap(),
                    &self.resources,
                    "birth",
                    None,
                    serde_json::json!({"parent":[parent_id.index,parent_id.generation]}),
                );
            }
            if self.resistance_event_logging {
                self.resistance_birth_events
                    .push(super::ResistanceBirthEvent {
                        tick: self.tick,
                        parent_id,
                        child_id: id,
                        parent_resistance: genes.toxin_resistance,
                        child_resistance: resistance,
                        mutation_attempted: resistance_mutation_attempted,
                    });
            }
            self.animals.items[i].successful_births += 1;
            if let Some(trace) = &mut self.health_trace {
                if trace.watches_reproduction(self.tick, parent_id) {
                    trace.record(
                        self.tick,
                        &self.animals.items[i],
                        &self.resources,
                        "parent_after_birth",
                        None,
                        serde_json::Value::Null,
                    );
                }
            }
            self.births += 1;
            self.diagnostics.herbivore_births += 1;
            self.diagnostics.phase20_repro_success += 1;
            // Issue #87 stage 0 (observation): where the parent gave birth.
            let role = self.edge_herbivore_role(parent_id);
            self.edge_birth(px, py, role);
            self.diagnostics.color_inheritances += 1;
            let changed = color_flags.iter().filter(|&&flag| flag).count() as u64;
            self.diagnostics.color_mutated_channels += changed;
            if changed > 0 {
                self.diagnostics.color_mutated_births += 1;
            }
            if self.color_event_logging {
                self.color_events.push(super::ColorBirthEvent {
                    tick: self.tick,
                    parent_id,
                    child_id: id,
                    parent_rgb: genes.body_color.rgb(),
                    child_rgb: color.rgb(),
                    mutated: color_flags,
                });
            }
        }
        Ok(())
    }
}
