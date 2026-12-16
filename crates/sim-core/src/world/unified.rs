//! Issue #85 (opt-in, stage 1): one body for all animals; the diet value is a gradient of
//! behavior. See `UnifiedBodySettings` for the rules. Nothing here runs unless
//! `diet_gene.unified` is set, and it never draws from the ecology RNG.
use super::plant_color_learning::PlantColorMemory;
use super::World;
use crate::config::UnifiedBodySettings;
use crate::entity::EntityId;
use std::collections::BTreeMap;

/// Salt of the stateless stream for the hunt-or-graze choice.
pub(super) const HUNT_SALT: u64 = 0x6875_6e74_5f63_686f;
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
    /// Energy spent on the upkeep of fangs and muscles (stage 1b).
    pub upkeep_energy: f64,
    /// Stage 2, by the prey's inherited toxic trait [toxic, non-toxic]: nearest eligible prey
    /// seen when choosing, of those skipped for their color, and bites.
    pub prey_seen: [u64; 2],
    pub prey_refused: [u64; 2],
    pub bites_by_toxicity: [u64; 2],
    /// Stage 2: toxin moved to hunters, counterattacks and the energy they cost.
    pub toxin_dose: f64,
    pub counterattacks: u64,
    pub counter_energy: f64,
    /// Stage 2 diagnosis, by the chooser's diet level [herbivore, omnivore, carnivore] and the
    /// nearest eligible prey's toxic trait [toxic, non-toxic]: seen and skipped for color.
    pub seen_by_level: [[u64; 2]; 3],
    pub refused_by_level: [[u64; 2]; 3],
    /// Stage 2 diagnosis: choosers at 0.3 or above whose memory holds harm for the nearest
    /// eligible prey's color, and new chases, by the prey's toxic trait.
    pub harm_known: [u64; 2],
    pub hunts_started: [u64; 2],
    /// Stage 2 diagnosis: toxin moved to hunters by the prey's toxic trait [toxic, non-toxic]
    /// and its source [made by the prey, from plants].
    pub dose_split: [[f64; 2]; 2],
    /// Stage 2 diagnosis, by the prey's strength [strong, weak] (aggression x hp / 60 at or
    /// above herbivores.counterattack_strength_threshold): nearest eligible prey seen and
    /// skipped for color by choosers at 0.3 or above, and bites.
    pub seen_strength: [u64; 2],
    pub refused_strength: [u64; 2],
    pub bites_strength: [u64; 2],
    /// E1 (the Issue #76 ruler with hunters, value 0.3 or above, as predators): bites by the
    /// prey's mimicry group [defended, mimic, other] at the last census, and choice scenes
    /// (a hunter sees both a mimic and an other eligible prey) by the nearest prey's group,
    /// and of those, scenes where its color was refused.
    pub attacks_by_group: [u64; 3],
    pub choice_first: [u64; 3],
    pub choice_skipped: [u64; 3],
    /// G3 (observation): kills by the prey's mimicry group at the last census, by carnivores
    /// (two-body world) or hunters (one-body world).
    pub kills_by_group: [u64; 3],
    /// H1 (observation): bites (with the kill meal) from which the hunter ate but received no
    /// toxin, by the prey's inherited toxic trait [toxic, non-toxic].
    pub safe_bites: [u64; 2],
    /// Issue #90 stage 0 (observation): animal-ticks by diet class (`why_class`) and by why
    /// the animal hunted or did not (`WHY_*`, the first that applies).
    pub why: [[u64; WHY_COUNT]; 4],
    /// Issue #90 stage 0: of those, ticks in which the animal moved to a plant.
    pub why_plant: [[u64; WHY_COUNT]; 4],
    /// Issue #90 stage 0: ticks in which the animal moved to a plant, by diet class and by its
    /// reserve fraction [below 0.3, 0.3 to below 0.6, 0.6 and above].
    pub plant_reserve: [[u64; 3]; 4],
    /// Issue #90 stage 1 (observation): energy kept from plants and from live prey, by diet
    /// class (`why_class`).
    pub plant_energy_by_class: [f64; 4],
    pub meat_energy_by_class: [f64; 4],
    /// Issue #90 stage 3 (observation): energy kept from carcasses, by diet class.
    pub carcass_energy_by_class: [f64; 4],
    /// Issue #91 stage 0 (observation): flee ticks by diet class and by the threat [lower
    /// diet value than the animal's, as high or higher, none in sight (a remembered danger)].
    pub flee_from: [[u64; 3]; 4],
    /// Issue #91 stage 0: flee ticks in which the threat was chasing this animal.
    pub flee_targeted: [u64; 4],
    /// Issue #91 stage 0: chases started and kills, by the hunter's diet class.
    pub chase_starts: [u64; 4],
    pub kills_by_class: [u64; 4],
    /// Issue #91 stage 0: deaths by diet class and by cause [predation, age, other (hunger
    /// or toxin)].
    pub deaths_by_class: [[u64; 3]; 4],
    /// Issue #91 stage 0: births by the parent's diet class (rows) and the child's (columns).
    pub births_by_class: [[u64; 4]; 4],
    /// Issue #91 stage 1 (observation): chase starts in which the hunter is faster than its
    /// prey fleeing (hunter speed > prey speed x `predator_flee_speed_multiplier`), by the
    /// hunter's diet class.
    pub chase_catchable: [u64; 4],
    /// Issue #91 stage 1: chases that ended without a kill, by the hunter's diet class and
    /// why [counterattack, prey gone (dead or removed), prey alive but out of sight].
    pub chase_end: [[u64; 3]; 4],
    /// Issue #91 stage 1: ticks in which an animal fled while it had a chase.
    pub chase_fled: [u64; 4],
    /// Issue #91 stage 3 (observation): kills by the hunter's diet class (rows) and the
    /// prey's (columns).
    pub kills_matrix: [[u64; 4]; 4],
    /// Issue #92 stage 0 (observation): sums of toxin resistance [type 0, type 1] over the
    /// animal-ticks of each diet class (divide by those ticks for the mean).
    pub resistance_sum: [[f64; 2]; 4],
    /// Issue #92 stage 0: plant N eaten by diet class [from toxic plants, from others].
    pub plant_eaten_n: [[f64; 2]; 4],
    /// Issue #92 stage 0: energy kept from live prey by diet class [meals with toxin, without].
    pub meat_toxic_e: [[f64; 2]; 4],
    /// Issue #92 (opt-in toxic food bonus): N and E kept beyond the usual share because the
    /// food was toxic and the eater resistant, by diet class (0 when the bonus is off).
    pub toxic_bonus_n: [f64; 4],
    pub toxic_bonus_e: [f64; 4],
    /// Issue #93 stage 0 (observation): energy spent by diet class and by kind (`COST_*`).
    pub cost_by_class: [[f64; COST_COUNT]; 4],
    /// Issue #93 stage 0: reproduction checks by diet class and by the first gate that stopped
    /// them, or a birth (`GATE_*`).
    pub repro_gate: [[u64; GATE_COUNT]; 4],
    /// Issue #93 stage 0: sum of the local-plant birth chance, and how many times it was drawn,
    /// by diet class.
    pub repro_food_chance: [f64; 4],
    pub repro_food_draws: [u64; 4],
    /// Issue #93 stage 0: sum of the ages at death, by diet class.
    pub death_age_sum: [u64; 4],
    /// Issue #93 stage 0: sums of body and state over the animal-ticks of each diet class
    /// (`STATE_*`; divide by those ticks for the mean).
    pub state_sum: [[f64; STATE_COUNT]; 4],
    /// Issue #93 stage 0b (observation): deaths at zero HP that were not kills, by diet class
    /// and by what took the last HP (`ZERO_*`).
    pub zero_hp_deaths: [[u64; 3]; 4],
    /// Issue #93 stage 0b: hunters by generation group (`HG_*`): animal-ticks, what they did,
    /// body and state sums, energy gained, chases started, kills, births, deaths by cause
    /// (`HG_DEATH_COUNT`), the sum of ages at death and of the toxin damage of their lives.
    pub hg_ticks: [u64; 3],
    pub hg_why: [[u64; WHY_COUNT]; 3],
    pub hg_state: [[f64; HG_STATE_COUNT]; 3],
    pub hg_gain: [f64; 3],
    pub hg_chases: [u64; 3],
    pub hg_kills: [u64; 3],
    pub hg_births: [u64; 3],
    pub hg_deaths: [[u64; HG_DEATH_COUNT]; 3],
    pub hg_death_age: [u64; 3],
    pub hg_death_toxin_damage: [f64; 3],
    /// Issue #88 stage 0 (observation): by mimicry group (`MB_*`): animal-ticks at the
    /// censuses; animal-ticks sampled every `MB_AVOID_TICKS` with at least one other hunter
    /// (diet value 0.3 and above), and the share of those hunters whose memory refuses the
    /// animal's color summed over the same animal-ticks; events by the group at the last census
    /// (`MB_CHASED`, `MB_KILLED`, `MB_BORN`, `MB_DIED`).
    pub mb_ticks: [u64; MB_COUNT],
    pub mb_hunted_ticks: [u64; MB_COUNT],
    pub mb_avoid: [f64; MB_COUNT],
    pub mb_events: [[u64; 4]; MB_COUNT],
}

/// Issue #90 stage 0 (observation): why an animal hunted or did not, in the order checked.
/// Full stomach (not looking for food).
pub const WHY_FULL: usize = 0;
/// Fleeing or standing its ground.
pub const WHY_FLEE: usize = 1;
/// Going for a carcass (Issue #89).
pub const WHY_CARCASS: usize = 2;
/// Hunting (still chasing, or a new chase).
pub const WHY_HUNT: usize = 3;
/// No animal it may hunt in sight.
pub const WHY_NO_PREY: usize = 4;
/// Animals it may hunt in sight, but its memory refuses every one of their colors.
pub const WHY_REFUSED: usize = 5;
/// With `optimal_foraging`: the hunt would not pay more per tick than grazing.
pub const WHY_GRAZE: usize = 6;
/// Without `optimal_foraging`: the draw against the diet value said no.
pub const WHY_DRAW: usize = 7;
pub const WHY_COUNT: usize = 8;

/// Issue #93 stage 0 (observation): kinds of energy an animal spends.
/// Basal metabolism.
pub const COST_BASAL: usize = 0;
/// Movement.
pub const COST_MOVE: usize = 1;
/// Upkeep of fangs and muscles (`attack_upkeep_per_tick`).
pub const COST_ATTACK: usize = 2;
/// Upkeep of toxin resistance.
pub const COST_RESIST: usize = 3;
/// Making toxin.
pub const COST_TOXIN: usize = 4;
/// Injury from a counterattacking prey.
pub const COST_INJURY: usize = 5;
/// Energy given to an offspring.
pub const COST_OFFSPRING: usize = 6;
/// Work of giving birth.
pub const COST_WORK: usize = 7;
pub const COST_COUNT: usize = 8;

/// Issue #93 stage 0 (observation): the first reproduction gate that stopped an animal, in
/// the order checked, or a birth.
/// The world holds as many living things as it may.
pub const GATE_CAPACITY: usize = 0;
pub const GATE_AGE: usize = 1;
pub const GATE_COOLDOWN: usize = 2;
pub const GATE_HP: usize = 3;
/// Reserve energy below the reproduction fraction.
pub const GATE_ENERGY: usize = 4;
/// Not well fed for long enough.
pub const GATE_SATIETY: usize = 5;
/// The draw against the local-plant chance failed.
pub const GATE_FOOD: usize = 6;
pub const GATE_BODY_N: usize = 7;
pub const GATE_RESERVE_N: usize = 8;
/// Too little energy to give the offspring and do the work.
pub const GATE_TRANSFER_E: usize = 9;
pub const GATE_BORN: usize = 10;
pub const GATE_COUNT: usize = 11;

/// Issue #88 stage 0 (observation): animals at each mimicry census, by the inherited toxic
/// trait and color: defended (toxin stock at least the mimicry `DEFENDED_STOCK`), toxic trait
/// but not defended, and without the toxic trait by the color distance to the nearest defended
/// animal (below 0.1, 0.1 to 0.25, 0.25 to 0.5, 0.5 and more, no defended animal).
pub const MB_DEFENDED: usize = 0;
pub const MB_TOXIC_TRAIT: usize = 1;
pub const MB_NEAR0: usize = 2;
pub const MB_NEAR1: usize = 3;
pub const MB_FAR0: usize = 4;
pub const MB_FAR1: usize = 5;
pub const MB_NONE: usize = 6;
pub const MB_COUNT: usize = 7;
/// Events counted by the group at the last census: a chase aimed at the animal, its kill, a
/// birth (as parent), its death.
pub const MB_CHASED: usize = 0;
pub const MB_KILLED: usize = 1;
pub const MB_BORN: usize = 2;
pub const MB_DIED: usize = 3;
/// Ticks between samples of the hunters' color avoidance (a multiple of the census ticks).
const MB_AVOID_TICKS: u64 = 500;

/// Issue #93 stage 0b (observation): what took the last HP of an animal that died at zero HP
/// without being killed: hunger, toxin, or no record (another source).
pub const ZERO_HUNGER: usize = 0;
pub const ZERO_TOXIN: usize = 1;
pub const ZERO_UNKNOWN: usize = 2;

/// Issue #93 stage 0b (observation): hunters (diet value 0.5 and above) by how many generations
/// in a row their line has been at 0.5 or above: one (the parent was below 0.5, or an animal of
/// the start), two to four, five and more.
pub const HG_NEW: usize = 0;
pub const HG_MID: usize = 1;
pub const HG_OLD: usize = 2;
/// Hunter deaths by cause, in this order: killed by an animal below 0.5, killed by a hunter,
/// age, hunger, toxin, zero HP of no record.
pub const HG_DEATH_COUNT: usize = 6;
/// Hunter body and state summed over animal-ticks, in this order: diet value, speed, vision,
/// adult maximum HP, aggression, fear, toxin resistance, reserve fraction, age.
pub const HG_STATE_COUNT: usize = 9;

/// Issue #93 stage 0 (observation): body and state summed over animal-ticks, in this order:
/// the genes adult maximum HP, speed, vision, aggression and fear, then age, reserve fraction,
/// stomach fullness (N over capacity) and HP fraction.
pub const STATE_COUNT: usize = 9;

/// Issue #93 stage 0 (observation): whether this world keeps the one-body counters.
pub(super) fn observing(config: &crate::config::SimulationConfig) -> bool {
    config
        .diet_gene
        .as_ref()
        .is_some_and(|d| d.effects && d.unified.is_some())
}

/// Issue #93 stage 0: count a reproduction check of diet class `class` stopped at `gate`.
pub(super) fn note_gate(debug: &mut UnifiedDebug, class: Option<usize>, gate: usize) {
    if let Some(c) = class {
        debug.repro_gate[c][gate] += 1;
    }
}

/// Issue #90 stage 0 (observation): diet class [below 0.3, 0.3 to below 0.5, 0.5 to below
/// 0.7, 0.7 and above].
pub fn why_class(value: f64) -> usize {
    if value < 0.3 {
        0
    } else if value < 0.5 {
        1
    } else if value < 0.7 {
        2
    } else {
        3
    }
}

/// E1 (observation): the Issue #76 mimicry indicators with the predators of this world:
/// carnivores in the two-body world, hunters (diet value 0.3 or above) in the one-body world.
#[derive(Debug, Default, Clone)]
pub struct PredatorMimicry {
    pub predators: usize,
    pub counts: [u64; 3],
    /// Per group, the mean over its members of the share of predators whose color memory
    /// refuses that member's color.
    pub avoided: [Option<f64>; 3],
    pub attacks: [u64; 3],
    pub exposure: [u64; 3],
    pub mimic_share: Option<f64>,
    pub mean_distance: Option<f64>,
    pub choice_first: [u64; 3],
    pub choice_skipped: [u64; 3],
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
    /// Species and whether it was hunting, per animal index at the start of the update
    /// (stage 1c).
    species: Vec<Option<u32>>,
    hunting: Vec<bool>,
    /// Parent of each animal index (stage 1d b; empty unless `prey_non_kin`).
    parents: Vec<Option<EntityId>>,
    /// Parent of every living animal born while `prey_non_kin` is set.
    parent: BTreeMap<EntityId, EntityId>,
    /// Animal indices by grid cell (positions at the start of the update).
    cells: Vec<Vec<usize>>,
    columns: usize,
    rows: usize,
    /// Issue #87 stage 1: with `world.wrap` the cells divide the world evenly (`cell_w` by
    /// `cell_h`, at most `CELL`) and the search goes across the seams.
    wrap: bool,
    cell_w: f32,
    cell_h: f32,
    /// The prey each hunter is chasing.
    chasing: BTreeMap<EntityId, EntityId>,
    /// Ticks until each hunter may bite again.
    pub(super) cooldown: BTreeMap<EntityId, u32>,
    /// Stage 2 (B): each hunter's memory of prey colors, when kept apart from plant colors.
    pub(super) prey_memory: BTreeMap<EntityId, PlantColorMemory>,
    /// G3 (observation): the founder (an animal present at the start, or born from a
    /// carnivore) each living animal descends from; absent = itself.
    pub(super) founder: BTreeMap<EntityId, EntityId>,
    /// Stage 3 (observation): for each living hunter (diet value 0.3 or above), the tick its
    /// hunter lineage was founded (birth of a hunter to a non-hunter parent); absent = 0.
    pub(super) hunter_lineage: BTreeMap<EntityId, u64>,
    /// Issue #93 stage 0b (observation): generations in a row at diet value 0.5 or above, for
    /// living animals at 0.5 or above born in the run (absent: one).
    pub(super) hunter_gen: BTreeMap<EntityId, u32>,
    /// Issue #88 stage 0 (observation): mimicry group (`MB_*`) of each animal at the last
    /// census.
    pub(super) mimic_group: BTreeMap<EntityId, u8>,
    /// Issue #90 stage 0 (observation): why the last `unified_choose_prey` call did or did
    /// not hunt (`WHY_*`).
    pub(super) why: usize,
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
        let wrap = self.config.world.wrap;
        let (cell_w, cell_h) = if wrap {
            (w / columns as f32, h / rows as f32)
        } else {
            (CELL, CELL)
        };
        let mut cells = vec![Vec::new(); columns * rows];
        let mut values = Vec::with_capacity(self.animals.items.len());
        let mut species = Vec::with_capacity(self.animals.items.len());
        let mut hunting = Vec::with_capacity(self.animals.items.len());
        let kin = self.unified_settings().is_some_and(|u| u.prey_non_kin);
        let mut parents = Vec::new();
        if kin && self.tick.is_multiple_of(1000) {
            // Keep the parents of living animals only.
            let living: std::collections::BTreeSet<EntityId> =
                self.animals.items.iter().map(|a| a.id).collect();
            self.unified
                .parent
                .retain(|child, _| living.contains(child));
        }
        for (i, a) in self.animals.items.iter().enumerate() {
            values.push(self.diet_value(a.id, false).unwrap_or(0.));
            species.push(self.species.species_of(a.id));
            hunting.push(self.unified.chasing.contains_key(&a.id));
            if kin {
                parents.push(self.unified.parent.get(&a.id).copied());
            }
            cells[cell_of(a.x, a.y, columns, rows, cell_w, cell_h)].push(i);
        }
        for left in self.unified.cooldown.values_mut() {
            *left = left.saturating_sub(1);
        }
        let book = &mut self.unified;
        book.values = values;
        book.species = species;
        book.hunting = hunting;
        book.parents = parents;
        book.cells = cells;
        book.columns = columns;
        book.rows = rows;
        book.wrap = wrap;
        book.cell_w = cell_w;
        book.cell_h = cell_h;
    }

    /// Test helper: make `hunter` chase `prey`.
    #[cfg(test)]
    pub(super) fn unified_set_chase_for_test(&mut self, hunter: EntityId, prey: EntityId) {
        self.unified.chasing.insert(hunter, prey);
    }

    /// Test helper: record a parent directly.
    #[cfg(test)]
    pub(super) fn unified_set_parent_for_test(&mut self, child: EntityId, parent: EntityId) {
        self.unified.parent.insert(child, parent);
    }

    /// Record a birth for kin recognition (stage 1d b; no-op unless `prey_non_kin`).
    pub(super) fn unified_record_birth(&mut self, child: EntityId, parent: EntityId) {
        if self.unified_settings().is_some_and(|u| u.prey_non_kin) {
            self.unified.parent.insert(child, parent);
        }
        // G3 (observation): lineage of founders.
        let founder = self.unified.founder.get(&parent).copied().unwrap_or(parent);
        self.unified.founder.insert(child, founder);
    }

    /// Stage 3 (observation): record the hunter lineage of a newborn (after its diet value
    /// is set). A hunter born to a hunter keeps the parent's founding tick; a hunter born to a
    /// non-hunter founds a lineage now.
    pub(super) fn unified_record_hunter_lineage(&mut self, child: EntityId, parent: EntityId) {
        let value = |w: &World, id| w.diet_value(id, false).unwrap_or(0.);
        if value(self, child) < 0.3 {
            return;
        }
        let founded = if value(self, parent) >= 0.3 {
            self.unified
                .hunter_lineage
                .get(&parent)
                .copied()
                .unwrap_or(0)
        } else {
            self.tick
        };
        self.unified.hunter_lineage.insert(child, founded);
    }

    /// Issue #88 stage 0 (observation): at the mimicry census, put every animal in its group
    /// (`MB_*`) and add its animal-ticks; every `MB_AVOID_TICKS`, also the share of the other
    /// hunters (diet value 0.3 and above) whose memory refuses its color.
    pub(super) fn unified_mimic_census(&mut self) {
        use super::animal_toxin::visible_color;
        use super::plant_color_learning::color_distance;
        let Some(u) = self.unified_settings().filter(|_| observing(&self.config)) else {
            return;
        };
        let defended = self.defended_colors();
        let ticks = super::species::CENSUS_TICKS;
        let sample = self.tick.is_multiple_of(MB_AVOID_TICKS);
        let n = self.animals.items.len();
        let hunters: Vec<usize> = (0..n)
            .filter(|&i| {
                diet_level(
                    self.diet_value(self.animals.items[i].id, false)
                        .unwrap_or(0.),
                ) > 0
            })
            .collect();
        let mut groups = BTreeMap::new();
        for j in 0..n {
            let id = self.animals.items[j].id;
            let color = visible_color(self.animals.items[j].genes.body_color);
            let nearest = defended
                .iter()
                .map(|&d| color_distance(color, d))
                .min_by(f64::total_cmp);
            let g = if self.herbivore_toxin_stock(id) >= super::mimicry::DEFENDED_STOCK {
                MB_DEFENDED
            } else if self.herbivore_is_toxic(id) {
                MB_TOXIC_TRAIT
            } else {
                match nearest {
                    None => MB_NONE,
                    Some(d) if d < 0.1 => MB_NEAR0,
                    Some(d) if d < 0.25 => MB_NEAR1,
                    Some(d) if d < 0.5 => MB_FAR0,
                    Some(_) => MB_FAR1,
                }
            };
            self.unified.debug.mb_ticks[g] += ticks;
            let others = hunters.iter().filter(|&&i| i != j).count();
            if sample && others > 0 {
                let refusing = if u.prey_color_learning {
                    let refuses = |&&i: &&usize| {
                        i != j && !self.unified_allows_color(i, color, u.prey_memory_separate)
                    };
                    hunters.iter().filter(refuses).count()
                } else {
                    0
                };
                let d = &mut self.unified.debug;
                d.mb_hunted_ticks[g] += MB_AVOID_TICKS;
                d.mb_avoid[g] += refusing as f64 / others as f64 * MB_AVOID_TICKS as f64;
            }
            groups.insert(id, g as u8);
        }
        self.unified.mimic_group = groups;
    }

    /// Issue #88 stage 0 (observation): count `event` (`MB_CHASED` and so on) for animal `id`
    /// by its group at the last census (none if it was born since).
    pub(super) fn unified_mimic_event(&mut self, id: EntityId, event: usize) {
        if let Some(&g) = self.unified.mimic_group.get(&id) {
            self.unified.debug.mb_events[usize::from(g)][event] += 1;
        }
    }

    /// Issue #93 stage 0b (observation): record the generations in a row at diet value 0.5 or
    /// above of a newborn (after its diet value is set).
    pub(super) fn unified_record_hunter_gen(&mut self, child: EntityId, parent: EntityId) {
        if !observing(&self.config) {
            return;
        }
        let value = |w: &World, id| w.diet_value(id, false).unwrap_or(0.);
        if value(self, child) < 0.5 {
            return;
        }
        let gen = if value(self, parent) >= 0.5 {
            self.unified.hunter_gen.get(&parent).copied().unwrap_or(1) + 1
        } else {
            1
        };
        self.unified.hunter_gen.insert(child, gen);
    }

    /// Issue #93 stage 0b (observation): the generation group (`HG_*`) of animal `id`, or None
    /// below diet value 0.5.
    pub(super) fn hunter_group(&self, id: EntityId) -> Option<usize> {
        if !observing(&self.config) || self.diet_value(id, false).unwrap_or(0.) < 0.5 {
            return None;
        }
        Some(
            match self.unified.hunter_gen.get(&id).copied().unwrap_or(1) {
                0 | 1 => HG_NEW,
                2..=4 => HG_MID,
                _ => HG_OLD,
            },
        )
    }

    /// Stage 3 (observation): living hunters (diet value 0.3 or above) by the founding tick of
    /// their lineage, in 1000-Tick bins (the last bin holds 30000 and later).
    pub fn hunter_lineage_histogram(&self) -> [u64; 31] {
        let mut bins = [0u64; 31];
        if self.config.diet_gene.is_none() {
            return bins;
        }
        for a in &self.animals.items {
            if self.diet_value(a.id, false).unwrap_or(0.) >= 0.3 {
                let founded = self.unified.hunter_lineage.get(&a.id).copied().unwrap_or(0);
                bins[((founded / 1000) as usize).min(30)] += 1;
            }
        }
        bins
    }

    /// Web display (Issue #85, observation): each animal's diet value in storage order, in the
    /// one-body world only (empty otherwise, where the value does not decide hunting).
    pub fn animal_diet_values(&self) -> Vec<f64> {
        if self.unified_settings().is_none() {
            return Vec::new();
        }
        self.animals
            .items
            .iter()
            .map(|a| self.diet_value(a.id, false).unwrap_or(0.))
            .collect()
    }

    /// Web display (Issue #85, observation): living members of each animal species by diet level
    /// [herbivore < 0.3, omnivore 0.3-0.7, carnivore 0.7+], in the one-body world only.
    pub fn species_diet_levels(&self) -> BTreeMap<u32, [u32; 3]> {
        let mut out = BTreeMap::new();
        if self.unified_settings().is_none() {
            return out;
        }
        for a in &self.animals.items {
            if let Some(sp) = self.species.species_of(a.id) {
                let level = diet_level(self.diet_value(a.id, false).unwrap_or(0.));
                out.entry(sp).or_insert([0u32; 3])[level] += 1;
            }
        }
        out
    }

    /// Web display (Issue #85, observation): diet value of animal `id` in the one-body world.
    pub fn animal_diet_value(&self, id: EntityId) -> Option<f64> {
        self.unified_settings()?;
        self.diet_value(id, false)
    }

    /// G3 (observation): number of founder lineages among living animals.
    pub fn founder_lineages(&self) -> usize {
        self.animals
            .items
            .iter()
            .map(|a| self.unified.founder.get(&a.id).copied().unwrap_or(a.id))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }

    /// G3 (observation): share of the variance of living animals' visible colors (summed over
    /// the three channels) explained by the toxic trait.
    pub fn color_toxicity_r2(&self) -> Option<f64> {
        let rgb = |c: u32| [24, 16, 8].map(|shift| f64::from((c >> shift) & 255) / 255.);
        let mut groups: [Vec<[f64; 3]>; 2] = [Vec::new(), Vec::new()];
        for a in &self.animals.items {
            let c = rgb(super::animal_toxin::visible_color(a.genes.body_color));
            groups[usize::from(!self.herbivore_is_toxic(a.id))].push(c);
        }
        let n = (groups[0].len() + groups[1].len()) as f64;
        if groups[0].is_empty() || groups[1].is_empty() {
            return None;
        }
        let mean = |v: &[[f64; 3]]| {
            let k = v.len() as f64;
            [0, 1, 2].map(|c| v.iter().map(|x| x[c]).sum::<f64>() / k)
        };
        let all: Vec<[f64; 3]> = groups.concat();
        let m = mean(&all[..]);
        let sq = |a: [f64; 3], b: [f64; 3]| (0..3).map(|c| (a[c] - b[c]).powi(2)).sum::<f64>();
        let total: f64 = all.iter().map(|&x| sq(x, m)).sum();
        let between: f64 = groups
            .iter()
            .map(|g| g.len() as f64 * sq(mean(&g[..]), m))
            .sum();
        (total > 0. && n > 0.).then(|| between / total)
    }

    /// Whether animals `i` and `j` may be hunter and prey of each other by the rule in use
    /// (other than the direction, which the margin rule decides by value).
    fn unified_strangers(&self, i: usize, j: usize, u: &UnifiedBodySettings) -> bool {
        let b = &self.unified;
        if u.prey_non_kin {
            let (a, c) = (self.animals.items[i].id, self.animals.items[j].id);
            let (pa, pc) = (b.parents[i], b.parents[j]);
            !(pa == Some(c) || pc == Some(a) || (pa.is_some() && pa == pc))
        } else {
            b.species[j] != b.species[i]
                || (u.species_diet_gap > 0.
                    && (b.values[j] - b.values[i]).abs() >= u.species_diet_gap)
        }
    }

    /// Diet value of animal `i` at the start of this tick's herbivore update.
    pub(super) fn unified_value(&self, i: usize) -> f64 {
        self.unified.values.get(i).copied().unwrap_or(0.)
    }

    /// Indices of animals in the 3 x 3 cells around (x, y).
    fn unified_near(&self, x: f32, y: f32) -> impl Iterator<Item = usize> + '_ {
        let b = &self.unified;
        // The cells to search, in the order rows then columns. Without wrap: the 3 x 3 cells
        // of CELL around (x, y) inside the grid. With wrap (Issue #87): the cells within CELL
        // of (x, y) across the seams; at most 4 x 4 since the cells are at least 80 wide.
        let mut ids = [0usize; 25];
        let mut n = 0;
        if b.wrap {
            let cols = crate::spatial::axis_cells(x - CELL, x + CELL, b.cell_w, b.columns, true);
            for r in crate::spatial::axis_cells(y - CELL, y + CELL, b.cell_h, b.rows, true) {
                for c in cols.clone() {
                    ids[n] = r * b.columns + c;
                    n += 1;
                }
            }
        } else {
            let (cx, cy) = (
                ((x / CELL) as isize).clamp(0, b.columns as isize - 1),
                ((y / CELL) as isize).clamp(0, b.rows as isize - 1),
            );
            for r in cy - 1..=cy + 1 {
                for c in cx - 1..=cx + 1 {
                    if c >= 0 && r >= 0 && c < b.columns as isize && r < b.rows as isize {
                        ids[n] = r as usize * b.columns + c as usize;
                        n += 1;
                    }
                }
            }
        }
        (0..n).flat_map(move |k| b.cells[ids[k]].iter().copied())
    }

    /// Issue #92 (opt-in): how strongly animal `i` exploits food carrying `loads` (by toxin
    /// type): the load-weighted strength of its resistance to each type; 0 without toxin.
    pub(super) fn toxic_food_strength_of(&self, i: usize, loads: &[f64; 16]) -> f64 {
        let from = self.config.toxin.toxic_food_bonus_from;
        let genes = &self.animals.items[i].genes;
        let (mut sum, mut weight) = (0., 0.);
        for (kind, &load) in loads.iter().enumerate() {
            if load > 0. {
                let r = if kind == 0 {
                    genes.toxin_resistance
                } else {
                    genes.typed_resistance[kind]
                };
                sum += load * crate::toxin::toxic_food_strength(f64::from(r), from);
                weight += load;
            }
        }
        if weight > 0. {
            sum / weight
        } else {
            0.
        }
    }

    /// Issue #91 stage 1 (observation): whether animal `i` has a chase.
    pub(super) fn unified_has_chase(&self, i: usize) -> bool {
        self.unified.chasing.contains_key(&self.animals.items[i].id)
    }

    /// Issue #91 stage 0 (observation): whether threat `j` has a lower diet value than animal
    /// `i` (0) or not (1), and whether it is chasing `i`.
    pub(super) fn unified_flee_from(&self, i: usize, j: usize) -> (usize, bool) {
        let weaker = self.unified.values[j] < self.unified_value(i);
        let me = self.animals.items[i].id;
        let targeted = self.unified.chasing.get(&self.animals.items[j].id) == Some(&me);
        (usize::from(!weaker), targeted)
    }

    /// Nearest living animal at least `prey_margin` higher than animal `i` within `radius`,
    /// as (distance^2, dx, dy) pointing away from it, like the carnivore threat, and its index
    /// (Issue #91 stage 0, observation). With `prey_non_kin` or `prey_other_species`: the
    /// nearest hunting stranger instead (with `fear_only_stronger`, one at least as high).
    pub(super) fn unified_threat(
        &self,
        i: usize,
        x: f32,
        y: f32,
        radius: f32,
        u: &UnifiedBodySettings,
    ) -> Option<(f32, f32, f32, usize)> {
        let own = *self.unified.values.get(i)?;
        let b = &self.unified;
        let geo = self.geometry();
        self.unified_near(x, y)
            .filter(|&j| {
                j != i
                    && if u.prey_other_species || u.prey_non_kin {
                        b.hunting[j]
                            && self.unified_strangers(i, j, u)
                            // Issue #91 (opt-in): not those with a lower diet value.
                            && (!u.fear_only_stronger || b.values[j] >= own)
                    } else {
                        b.values[j] >= own + u.prey_margin
                    }
            })
            .filter_map(|j| {
                let p = &self.animals.items[j];
                if p.hp <= 0. {
                    return None;
                }
                let (dx, dy) = geo.delta(p.x, p.y, x, y);
                let d2 = dx * dx + dy * dy;
                (d2 < radius * radius).then_some((d2, dx, dy, j))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Prey animal `i` hunts this tick, if any: the prey it is chasing while still in sight,
    /// otherwise the nearest eligible animal in sight, chosen with probability = its value or,
    /// with `optimal_foraging`, when hunting it pays more per tick than grazing.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn unified_choose_prey(
        &mut self,
        i: usize,
        x: f32,
        y: f32,
        vision: f32,
        speed: f32,
        plant_visible: bool,
        u: &UnifiedBodySettings,
    ) -> Option<usize> {
        let margin = u.prey_margin;
        // Issue #90 stage 0 (observation): set before each way out.
        self.unified.why = WHY_NO_PREY;
        let own = *self.unified.values.get(i)?;
        // Issue #93 (opt-in): below `hunt_min_diet` an animal never starts a chase (counted as
        // finding no prey).
        if own < u.hunt_min_diet {
            return None;
        }
        let id = self.animals.items[i].id;
        let other = u.prey_other_species || u.prey_non_kin;
        let eligible = |w: &World, j: usize| {
            let p = &w.animals.items[j];
            j != i
                && p.hp > 0.
                && if other {
                    w.unified_strangers(i, j, u)
                } else {
                    w.unified.values[j] <= own - margin
                }
                && w.geometry().dist2(x, y, p.x, p.y) <= vision * vision
        };
        if let Some(&prey) = self.unified.chasing.get(&id) {
            let found = self
                .unified_near(x, y)
                .find(|&j| self.animals.items[j].id == prey);
            if let Some(j) = found.filter(|&j| eligible(self, j)) {
                self.unified.debug.hunt_ticks += 1;
                self.unified.why = WHY_HUNT;
                return Some(j);
            }
            // Issue #91 stage 1 (observation): why the chase ended.
            let alive = self.animals.items.iter().any(|p| p.id == prey && p.hp > 0.);
            self.unified.debug.chase_end[why_class(own)][if alive { 2 } else { 1 }] += 1;
            self.unified.chasing.remove(&id);
        }
        // Issue #87 stage 1: a copy, so that the closure borrows only the animals.
        let geo = self.geometry();
        let by_distance = |a: &usize, b: &usize| {
            let d = |j: usize| {
                let p = &self.animals.items[j];
                geo.dist2(x, y, p.x, p.y)
            };
            d(*a).total_cmp(&d(*b)).then(a.cmp(b))
        };
        let first = self
            .unified_near(x, y)
            .filter(|&j| eligible(self, j))
            .min_by(by_distance)?;
        // E1 (observation): choice scenes for hunters at 0.3 or above.
        if diet_level(own) > 0 {
            let mut seen = [false; 3];
            for j in self.unified_near(x, y).filter(|&j| eligible(self, j)) {
                if let Some(g) = self.mimicry_census_group(self.animals.items[j].id) {
                    seen[g] = true;
                }
            }
            if seen[1] && seen[2] {
                if let Some(g) = self.mimicry_census_group(self.animals.items[first].id) {
                    self.unified.debug.choice_first[g] += 1;
                    if u.prey_color_learning
                        && !self.unified_allows(i, first, u.prey_memory_separate)
                    {
                        self.unified.debug.choice_skipped[g] += 1;
                    }
                }
            }
        }
        // Stage 2: the nearest prey whose color the hunter's memory allows.
        let mut nearest = first;
        if u.prey_toxins || u.prey_color_learning {
            let class = self.unified_toxic_class(first);
            let level = diet_level(own);
            let strength = self.unified_strength_class(first);
            self.unified.debug.prey_seen[class] += 1;
            self.unified.debug.seen_by_level[level][class] += 1;
            if level > 0 {
                self.unified.debug.seen_strength[strength] += 1;
            }
            let color =
                super::animal_toxin::visible_color(self.animals.items[first].genes.body_color);
            if level > 0
                && self
                    .unified_prey_memory(id, u.prey_memory_separate)
                    .is_some_and(|m| m.has_harm_for_color(color))
            {
                self.unified.debug.harm_known[class] += 1;
            }
            if u.prey_color_learning && !self.unified_allows(i, first, u.prey_memory_separate) {
                self.unified.debug.prey_refused[class] += 1;
                self.unified.debug.refused_by_level[level][class] += 1;
                if level > 0 {
                    self.unified.debug.refused_strength[strength] += 1;
                }
                self.unified.why = WHY_REFUSED;
                nearest = self
                    .unified_near(x, y)
                    .filter(|&j| {
                        eligible(self, j) && self.unified_allows(i, j, u.prey_memory_separate)
                    })
                    .min_by(by_distance)?;
            }
        }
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
            let p = &self.animals.items[nearest];
            let damage = bite_damage(u, own, false);
            let bites = (f64::from(p.hp) / damage).ceil().max(1.);
            let distance = self.geometry().dist2(x, y, p.x, p.y).sqrt();
            let approach = f64::from((distance - c.attack_range).max(0.) / speed.max(0.01));
            let meal = (bites * c.bite_energy + c.kill_bonus_energy)
                .min(self.resources.energy_balance(p.reserve).unwrap_or(0.));
            let hunt = own.powf(k) * meal / (approach + bites * f64::from(u.bite_cooldown_ticks));
            if hunt <= graze {
                self.unified.why = WHY_GRAZE;
                return None;
            }
        } else {
            let draw = crate::toxin::herbivore_type_draw(
                self.config.seed ^ HUNT_SALT,
                (u64::from(id.index) << 32) | u64::from(id.generation),
                0,
                self.tick,
            );
            if draw >= own {
                self.unified.why = WHY_DRAW;
                return None;
            }
        }
        let prey_id = self.animals.items[nearest].id;
        self.unified.chasing.insert(id, prey_id);
        // Issue #88 stage 0 (observation).
        self.unified_mimic_event(prey_id, MB_CHASED);
        self.unified.debug.hunt_ticks += 1;
        self.unified.why = WHY_HUNT;
        // Issue #91 stage 0 (observation).
        self.unified.debug.chase_starts[why_class(own)] += 1;
        // Issue #93 stage 0b (observation).
        if let Some(g) = self.hunter_group(id) {
            self.unified.debug.hg_chases[g] += 1;
        }
        // Issue #91 stage 1 (observation): could the hunter catch the prey fleeing? With
        // `chase_speed_multiplier`, at its chase speed.
        let flee = self.config.herbivores.predator_flee_speed_multiplier;
        let chase = if u.chase_speed_multiplier > 0. {
            u.chase_speed_multiplier as f32
        } else {
            1.
        };
        if speed * chase > self.animals.items[nearest].genes.speed * flee {
            self.unified.debug.chase_catchable[why_class(own)] += 1;
        }
        if u.prey_toxins || u.prey_color_learning {
            let class = self.unified_toxic_class(nearest);
            self.unified.debug.hunts_started[class] += 1;
        }
        Some(nearest)
    }

    /// Number of living animals with the inherited toxic trait (observation).
    pub fn toxic_animal_count(&self) -> usize {
        self.animals
            .items
            .iter()
            .filter(|a| self.herbivore_is_toxic(a.id))
            .count()
    }

    /// 0 if animal `j` is strong enough to counterattack, else 1 (stage 2 observation).
    fn unified_strength_class(&self, j: usize) -> usize {
        let p = &self.animals.items[j];
        let strength = f64::from(p.genes.aggression) * f64::from(p.genes.adult_max_hp) / 60.;
        usize::from(strength < self.config.herbivores.counterattack_strength_threshold)
    }

    /// Observation (stage 2): how far apart the visible colors of living animals with and
    /// without the toxic trait are. Returns the share of non-toxic animals whose color is within
    /// `radius` of some toxic animal's color, the mean distance from a non-toxic animal's color
    /// to the nearest toxic one, and the share of toxic animals within `radius` of some
    /// non-toxic animal's color (distances as in the color memory, 0..sqrt(3)).
    pub fn toxic_color_overlap(&self, radius: f64) -> [Option<f64>; 3] {
        use super::animal_toxin::visible_color;
        use super::plant_color_learning::color_distance;
        let (mut toxic, mut other) = (Vec::new(), Vec::new());
        for a in &self.animals.items {
            let color = visible_color(a.genes.body_color);
            if self.herbivore_is_toxic(a.id) {
                toxic.push(color);
            } else {
                other.push(color);
            }
        }
        let nearest = |c: u32, set: &[u32]| {
            set.iter()
                .map(|&d| color_distance(c, d))
                .fold(f64::INFINITY, f64::min)
        };
        let share = |from: &[u32], to: &[u32]| {
            (!from.is_empty() && !to.is_empty()).then(|| {
                from.iter().filter(|&&c| nearest(c, to) < radius).count() as f64 / from.len() as f64
            })
        };
        let mean = (!other.is_empty() && !toxic.is_empty())
            .then(|| other.iter().map(|&c| nearest(c, &toxic)).sum::<f64>() / other.len() as f64);
        [share(&other, &toxic), mean, share(&toxic, &other)]
    }

    /// Observation (stage 2, C1): the mean distance of living animals' visible colors from
    /// their mean color, and the distance between the mean colors of the animals with and
    /// without the toxic trait (same units as the color memory).
    pub fn color_spread(&self) -> [Option<f64>; 2] {
        let rgb = |c: u32| [24, 16, 8].map(|shift| f64::from((c >> shift) & 255) / 255.);
        let centroid = |colors: &[[f64; 3]]| {
            (!colors.is_empty()).then(|| {
                let n = colors.len() as f64;
                [0, 1, 2].map(|k| colors.iter().map(|c| c[k]).sum::<f64>() / n)
            })
        };
        let distance =
            |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
        let (mut all, mut toxic, mut other) = (Vec::new(), Vec::new(), Vec::new());
        for a in &self.animals.items {
            let c = rgb(super::animal_toxin::visible_color(a.genes.body_color));
            all.push(c);
            if self.herbivore_is_toxic(a.id) {
                toxic.push(c);
            } else {
                other.push(c);
            }
        }
        let spread = centroid(&all[..])
            .map(|m| all.iter().map(|&c| distance(c, m)).sum::<f64>() / all.len() as f64);
        let split = centroid(&toxic[..])
            .zip(centroid(&other[..]))
            .map(|(a, b)| distance(a, b));
        [spread, split]
    }

    /// 0 if animal `j` has the inherited toxic trait, else 1 (stage 2 observation).
    fn unified_toxic_class(&self, j: usize) -> usize {
        usize::from(!self.herbivore_is_toxic(self.animals.items[j].id))
    }

    /// The memory animal `id` keeps prey colors in: its own prey memory when `separate`
    /// (stage 2 B), else the plant-color memory.
    fn unified_prey_memory(&self, id: EntityId, separate: bool) -> Option<&PlantColorMemory> {
        if separate {
            self.unified.prey_memory.get(&id)
        } else {
            self.plant_color_learning.get(&id)
        }
    }

    /// As `unified_prey_memory`, created when missing.
    pub(super) fn unified_prey_memory_mut(
        &mut self,
        id: EntityId,
        separate: bool,
    ) -> &mut PlantColorMemory {
        if separate {
            self.unified.prey_memory.entry(id).or_default()
        } else {
            self.plant_color_learning.entry(id).or_default()
        }
    }

    /// Whether hunter `i`'s color memory allows prey `j` at its current hunger (stage 2).
    fn unified_allows(&self, i: usize, j: usize, separate: bool) -> bool {
        let color = super::animal_toxin::visible_color(self.animals.items[j].genes.body_color);
        self.unified_allows_color(i, color, separate)
    }

    /// Whether hunter `i`'s color memory allows a prey of visible color `color` at its
    /// current hunger.
    pub(super) fn unified_allows_color(&self, i: usize, color: u32, separate: bool) -> bool {
        let h = &self.config.herbivores;
        let hunter = &self.animals.items[i];
        let Some(memory) = self.unified_prey_memory(hunter.id, separate) else {
            return true;
        };
        let capacity = f64::from(hunter.genes.adult_max_hp) * h.max_energy_per_hp;
        let fraction = self.resources.energy_balance(hunter.reserve).unwrap_or(0.) / capacity;
        memory.allows(color, fraction)
    }

    /// E1 (observation): the Issue #76 mimicry indicators with this world's predators.
    /// Groups, exposure, mimic share and distance come from the Issue #72 census; in the
    /// one-body world the avoidance, attacks and choice scenes are those of hunters (diet value
    /// 0.3 or above; a hunter never counts itself), and hunters without prey color learning
    /// avoid nothing.
    pub fn predator_mimicry(&self) -> PredatorMimicry {
        let m = self.mimicry_value();
        let u64s = |k: &str| {
            let v = &m[k];
            [0, 1, 2].map(|g| v[super::mimicry::GROUPS[g]].as_u64().unwrap_or(0))
        };
        let mut out = PredatorMimicry {
            counts: u64s("counts"),
            exposure: u64s("individual_ticks"),
            mimic_share: m["mimic_share_of_undefended"].as_f64(),
            mean_distance: m["mean_distance_to_defended"].as_f64(),
            ..Default::default()
        };
        let Some(u) = self.unified_settings() else {
            out.predators = self.carnivores.len();
            out.attacks = u64s("attacks");
            out.avoided =
                [0, 1, 2].map(|g| m["avoided_by_carnivores"][super::mimicry::GROUPS[g]].as_f64());
            (out.choice_first, out.choice_skipped) = self.mimicry_choice_counts();
            return out;
        };
        let hunters: Vec<usize> = (0..self.animals.items.len())
            .filter(|&i| {
                diet_level(
                    self.diet_value(self.animals.items[i].id, false)
                        .unwrap_or(0.),
                ) > 0
            })
            .collect();
        out.predators = hunters.len();
        out.attacks = self.unified.debug.attacks_by_group;
        out.choice_first = self.unified.debug.choice_first;
        out.choice_skipped = self.unified.debug.choice_skipped;
        let groups = self.mimicry_groups(&self.defended_colors());
        let mut avoided = [0f64; 3];
        for (j, &g) in groups.iter().enumerate() {
            let others = hunters.iter().filter(|&&i| i != j).count();
            if others == 0 {
                continue;
            }
            let refusing = if u.prey_color_learning {
                let color =
                    super::animal_toxin::visible_color(self.animals.items[j].genes.body_color);
                hunters
                    .iter()
                    .filter(|&&i| {
                        i != j && !self.unified_allows_color(i, color, u.prey_memory_separate)
                    })
                    .count()
            } else {
                0
            };
            avoided[g] += refusing as f64 / others as f64;
        }
        out.avoided = [0, 1, 2].map(|g| {
            (out.counts[g] > 0 && !hunters.is_empty()).then(|| avoided[g] / out.counts[g] as f64)
        });
        out
    }

    /// Issue #93 stage 0 (observation): count `energy` spent by animal `id` as `kind`.
    pub(super) fn unified_note_cost(&mut self, id: EntityId, kind: usize, energy: f64) {
        if energy > 0. && observing(&self.config) {
            let class = why_class(self.diet_value(id, false).unwrap_or(0.));
            self.unified.debug.cost_by_class[class][kind] += energy;
        }
    }

    /// Pay animal `i`'s upkeep of fangs and muscles for this tick (stage 1b).
    pub(super) fn unified_upkeep(
        &mut self,
        i: usize,
        u: &UnifiedBodySettings,
    ) -> Result<(), String> {
        if u.attack_upkeep_per_tick <= 0. {
            return Ok(());
        }
        let reserve = self.animals.items[i].reserve;
        let cost = u.attack_upkeep_per_tick * self.unified_value(i);
        let paid = cost.min(self.resources.energy_balance(reserve).unwrap_or(0.));
        if paid > 0. {
            self.ledger
                .dissipate_heat(&mut self.resources, reserve, paid)
                .map_err(|e| format!("unified upkeep: {e:?}"))?;
            self.unified.debug.upkeep_energy += paid;
            self.unified_note_cost(self.animals.items[i].id, COST_ATTACK, paid);
        }
        Ok(())
    }

    /// Animal `i` bites prey `j` if it is within reach and may bite (carnivore bite settings).
    pub(super) fn unified_bite(
        &mut self,
        i: usize,
        j: usize,
        u: &UnifiedBodySettings,
    ) -> Result<(), String> {
        let cooldown = u.bite_cooldown_ticks;
        let c = &self.config.carnivores;
        let h = &self.config.herbivores;
        let (hunter, prey) = (&self.animals.items[i], &self.animals.items[j]);
        if prey.hp <= 0.
            || self.geometry().dist2(prey.x, prey.y, hunter.x, hunter.y)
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
        let base_factor = value.powf(k);
        // Issue #92 (opt-in): a resistant hunter keeps more of a prey that carries toxin.
        let tox = &self.config.toxin;
        let factor = if tox.enabled && tox.toxic_meat_bonus > 0. {
            let mut loads = prey.typed_load;
            loads[0] = prey.toxin_load;
            let s = self.toxic_food_strength_of(i, &loads);
            (base_factor * (1. + tox.toxic_meat_bonus * s)).min(1.)
        } else {
            base_factor
        };
        let level = diet_level(value);
        let class = why_class(value);
        // Issue #93 stage 0b (observation): the hunter's generation group.
        let hunter_group = self.hunter_group(hunter.id);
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
            // Issue #92: what the toxic food bonus added (0 when it is off).
            w.unified.debug.toxic_bonus_n[class] += kept_n - (n * base_factor).min(free_n);
            w.unified.debug.toxic_bonus_e[class] += kept_e - (e * base_factor).min(free_e);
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
            w.unified.debug.meat_energy_by_class[class] += kept_e;
            if let Some(g) = hunter_group {
                w.unified.debug.hg_gain[g] += kept_e;
            }
            Ok((n, e))
        };
        let (bite_n, bite_e) = (c.bite_nutrients, c.bite_energy);
        let (bonus_n, bonus_e) = (c.kill_bonus_nutrients, c.kill_bonus_energy);
        let (learn, separate) = (u.prey_color_learning, u.prey_memory_separate);
        let body_before = self.resources.nutrient_balance(source).unwrap_or(0.);
        // Issue #92 stage 0 (observation): energy kept from this meal.
        let meat_e_before = self.unified.debug.meat_energy;
        let (eaten, _) = take(self, bite_n, bite_e)?;
        let (mut meal_eaten, mut meal_dose) = (eaten, 0.);
        if u.prey_toxins {
            let dose = self.unified_transfer_toxin(j, i, body_before, eaten, learn, separate);
            self.unified.debug.toxin_dose += dose;
            meal_dose += dose;
        }
        let hunter_id = self.animals.items[i].id;
        self.unified.cooldown.insert(hunter_id, cooldown);
        self.unified.debug.bites += 1;
        let group = self.mimicry_attack_group(j);
        self.unified.debug.attacks_by_group[group] += 1;
        if u.prey_toxins || u.prey_color_learning {
            let class = self.unified_toxic_class(j);
            self.unified.debug.bites_by_toxicity[class] += 1;
            let strength = self.unified_strength_class(j);
            self.unified.debug.bites_strength[strength] += 1;
        }
        let prey = &mut self.animals.items[j];
        let damage = bite_damage(u, value, prey.defense_active) as f32;
        let before = prey.hp;
        prey.hp = (before - damage).max(0.);
        let (aggression, prey_hp_max, prey_color) = (
            prey.genes.aggression,
            prey.genes.adult_max_hp,
            prey.genes.body_color,
        );
        // Issue #87 stage 0 (observation): where the prey was bitten.
        let (prey_x, prey_y, killed) = (prey.x, prey.y, before > 0. && prey.hp <= 0.);
        self.edge_attack(prey_x, prey_y, killed);
        if killed {
            // Issue #89 stage 0 (observation): the death's cause.
            self.death_mark_killed(self.animals.items[j].id);
            self.unified.debug.kills += 1;
            self.unified.debug.kills_by_group[group] += 1;
            self.unified.debug.kills_by_class[why_class(value)] += 1;
            // Issue #91 stage 3 (observation): who killed whom.
            let prey_value = self.diet_value(self.animals.items[j].id, false);
            self.unified.debug.kills_matrix[why_class(value)]
                [why_class(prey_value.unwrap_or(0.))] += 1;
            // Issue #93 stage 0b (observation): hunters killed, by the killer's diet value,
            // and kills by the hunter's generation group.
            if let Some(g) = self.hunter_group(self.animals.items[j].id) {
                self.unified.debug.hg_deaths[g][usize::from(value >= 0.5)] += 1;
            }
            if let Some(g) = hunter_group {
                self.unified.debug.hg_kills[g] += 1;
            }
            // Issue #88 stage 0 (observation).
            self.unified_mimic_event(self.animals.items[j].id, MB_KILLED);
            self.unified.chasing.remove(&hunter_id);
            if bonus_n > 0. || bonus_e > 0. {
                let body_before = self.resources.nutrient_balance(source).unwrap_or(0.);
                let (eaten, _) = take(self, bonus_n, bonus_e)?;
                meal_eaten += eaten;
                if u.prey_toxins {
                    let dose =
                        self.unified_transfer_toxin(j, i, body_before, eaten, learn, separate);
                    self.unified.debug.toxin_dose += dose;
                    meal_dose += dose;
                }
            }
        }
        // Issue #92 stage 0 (observation): energy kept, by whether the meal carried toxin.
        let meal_e = self.unified.debug.meat_energy - meat_e_before;
        self.unified.debug.meat_toxic_e[class][usize::from(meal_dose <= 0.)] += meal_e;
        // H1 (observation): a meal without toxin.
        if u.prey_toxins && meal_eaten > 0. && meal_dose <= 0. {
            let class = self.unified_toxic_class(j);
            self.unified.debug.safe_bites[class] += 1;
            // H1: safe evidence for the prey's color (the plant rule).
            if u.prey_safe_meal_relief > 0. {
                let memory = if separate {
                    self.unified.prey_memory.get_mut(&hunter_id)
                } else {
                    self.plant_color_learning.get_mut(&hunter_id)
                };
                if let Some(memory) = memory {
                    memory.relieve_safe_meal(
                        super::animal_toxin::visible_color(prey_color),
                        u.prey_safe_meal_relief,
                    );
                }
            }
        }
        // Stage 2: a strong prey counterattacks (herbivore counterattack settings).
        let hs = &self.config.herbivores;
        let strength = f64::from(aggression) * f64::from(prey_hp_max) / 60.;
        if u.prey_toxins
            && hs.counterattack_energy > 0.
            && strength >= hs.counterattack_strength_threshold
        {
            let requested = hs.counterattack_energy * strength;
            let learn_injury = learn && hs.counterattack_learning_enabled && requested > 0.;
            let injury = requested.min(self.resources.energy_balance(reserve).unwrap_or(0.));
            if injury > 0. {
                self.ledger
                    .dissipate_heat(&mut self.resources, reserve, injury)
                    .map_err(|e| format!("unified counterattack: {e:?}"))?;
            }
            self.unified.debug.counterattacks += 1;
            self.unified.debug.counter_energy += injury;
            // Issue #93 stage 0 (observation): the injury by the hunter's diet class.
            self.unified.debug.cost_by_class[why_class(value)][COST_INJURY] += injury;
            // Issue #91 stage 1 (observation): the counterattack ended the chase.
            if self.unified.chasing.remove(&hunter_id).is_some() {
                self.unified.debug.chase_end[why_class(value)][0] += 1;
            }
            if learn_injury {
                self.unified_prey_memory_mut(hunter_id, separate)
                    .observe_injury(
                        super::animal_toxin::visible_color(prey_color),
                        requested / 60.,
                    );
            }
        }
        Ok(())
    }
}

/// HP a bite takes: `max_bite_damage` x value (or the fixed 5), halved against a prey that
/// stands its ground.
fn bite_damage(u: &UnifiedBodySettings, value: f64, defended: bool) -> f64 {
    let full = if u.max_bite_damage > 0. {
        (u.max_bite_damage * value).max(0.01)
    } else {
        5.
    };
    if defended {
        full / 2.
    } else {
        full
    }
}

fn cell_of(x: f32, y: f32, columns: usize, rows: usize, cell_w: f32, cell_h: f32) -> usize {
    let c = ((x / cell_w) as usize).min(columns - 1);
    let r = ((y / cell_h) as usize).min(rows - 1);
    r * columns + c
}
