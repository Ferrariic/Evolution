//! One simulated year and the generation loop, mirroring World.py, Environment, the
//! sensors (Entity/Sensors/sensors.py), the actions (Entity/Actions/*.py) and the
//! end-of-year status update (Entity/status.py).
//!
//! As in Python, each year has two lists of creatures: `live` (the Entity objects, which
//! think and act) and `records` (environment_json, a snapshot taken at the start of the
//! year). An action that moves or feeds its actor copies the actor into its record;
//! actions on a neighbour edit the neighbour's record only. Next year is rebuilt from the
//! records, so for example a change of direction, which never writes the record, is lost.
//! That is the Python behaviour, kept on purpose so the two versions match.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::brain::{Brain, INPUTS, OUTPUTS};
use super::genetics::{Config, Creature, Death, child_by_mating, child_of};
use super::rng::PyRandom;

/// The action icons drawn above creatures, in the order Python draws them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Mate,
    Healing,
    Attack,
    Up,
    Dn,
    L,
    R,
    Upr,
    Upl,
    Dnr,
    Dnl,
    Random,
    Forward,
    Reverse,
    Plant,
    Halt,
    Hunt,
    ChangingValues,
}

pub const ICON_ORDER: [Icon; 18] = [
    Icon::Mate,
    Icon::Healing,
    Icon::Attack,
    Icon::Up,
    Icon::Dn,
    Icon::L,
    Icon::R,
    Icon::Upr,
    Icon::Upl,
    Icon::Dnr,
    Icon::Dnl,
    Icon::Random,
    Icon::Forward,
    Icon::Reverse,
    Icon::Plant,
    Icon::Halt,
    Icon::Hunt,
    Icon::ChangingValues,
];

impl Icon {
    /// The key Python uses in the environment dict.
    pub fn key(self) -> &'static str {
        match self {
            Icon::Mate => "mate_interactions",
            Icon::Healing => "healing_interactions",
            Icon::Attack => "attack_interactions",
            Icon::Up => "up",
            Icon::Dn => "dn",
            Icon::L => "l",
            Icon::R => "r",
            Icon::Upr => "upr",
            Icon::Upl => "upl",
            Icon::Dnr => "dnr",
            Icon::Dnl => "dnl",
            Icon::Random => "random",
            Icon::Forward => "forward",
            Icon::Reverse => "reverse",
            Icon::Plant => "plant",
            Icon::Halt => "halt",
            Icon::Hunt => "hunt",
            Icon::ChangingValues => "changing_values",
        }
    }
}

/// A year after everyone has acted: what gets drawn, checked and turned into next year.
pub struct Year {
    /// Start-of-year position and sprite of each live creature (what Python draws).
    pub drawn: Vec<([i64; 2], super::genetics::Sprite)>,
    pub records: Vec<Creature>,
    pub icons: Vec<(Icon, [i64; 2])>,
    pub events: Vec<String>,
}

/// The fixed start-of-year view every sensor and action reads (Environment's lists).
struct Env {
    locations: Vec<[i64; 2]>,
    name_index: HashMap<Arc<str>, usize>,
    occupied: HashSet<[i64; 2]>,
    mates_for_male: Vec<[i64; 2]>,
    mates_for_female: Vec<[i64; 2]>,
    /// each axis of `locations`, sorted, so the density sensor can count by binary search
    sorted: [Vec<i64>; 2],
}

impl Env {
    fn new(live: &[Creature]) -> Self {
        let mut name_index = HashMap::with_capacity(live.len());
        for (i, c) in live.iter().enumerate() {
            name_index.entry(c.name.clone()).or_insert(i);
        }
        let sorted_axis = |axis: usize| {
            let mut v: Vec<i64> = live.iter().map(|c| c.position[axis]).collect();
            v.sort_unstable();
            v
        };
        Env {
            locations: live.iter().map(|c| c.position).collect(),
            name_index,
            occupied: live.iter().map(|c| c.position).collect(),
            mates_for_male: live
                .iter()
                .filter(|c| c.can_mate && !c.is_male)
                .map(|c| c.position)
                .collect(),
            mates_for_female: live
                .iter()
                .filter(|c| c.can_mate && c.is_male)
                .map(|c| c.position)
                .collect(),
            sorted: [sorted_axis(0), sorted_axis(1)],
        }
    }

    /// neighbors.nearest_neighbor_index: closest other creature by start-of-year position.
    fn nearest(&self, who: &Creature) -> Option<(usize, f64)> {
        let me = *self.name_index.get(&who.name)?;
        if self.locations.len() < 2 {
            return None;
        }
        let mut best = (0usize, f64::INFINITY);
        let mut first = true;
        for (i, loc) in self.locations.iter().enumerate() {
            let d = if i == me {
                f64::INFINITY
            } else {
                ((loc[0] - who.position[0]) as f64).hypot((loc[1] - who.position[1]) as f64)
            };
            if first || d < best.1 {
                best = (i, d);
                first = false;
            }
        }
        Some(best)
    }

    /// The closest possible mate (scipy cdist, euclidean; first of equals).
    fn nearest_mate(&self, who: &Creature) -> Option<[i64; 2]> {
        let nodes = if who.is_male {
            &self.mates_for_male
        } else {
            &self.mates_for_female
        };
        let mut best: Option<([i64; 2], f64)> = None;
        for &n in nodes {
            let dx = (who.position[0] - n[0]) as f64;
            let dy = (who.position[1] - n[1]) as f64;
            let d = (dx * dx + dy * dy).sqrt();
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((n, d));
            }
        }
        best.map(|(n, _)| n)
    }
}

fn degrees(x: f64) -> f64 {
    x * (180.0 / std::f64::consts::PI)
}

fn radians(x: f64) -> f64 {
    x * (std::f64::consts::PI / 180.0)
}

/// Brain.__load_neurons: the 34 sensor values, in Python's order.
fn sense(me: &Creature, env: &Env, records: &[Creature], rng: &mut PyRandom) -> [f64; INPUTS] {
    let nearest = env.nearest(me).map(|(i, _)| i);
    let neighbour = nearest.map(|i| &records[i]);
    let neighbour_pos = nearest.map(|i| env.locations[i]);
    let [x0, y0] = me.position;

    let (prox_x, prox_y, dir_neighbour) = match neighbour_pos {
        Some([x1, y1]) => (
            (x0 - x1) as f64 / 1000.0,
            (y0 - y1) as f64 / 1000.0,
            degrees(((y1 - y0) as f64).atan2((x1 - x0) as f64)) / 360.0,
        ),
        None => (0.0, 0.0, 0.0),
    };

    // population_XY: share of others above minus share below, on each axis
    let (density_x, density_y) = {
        let n = env.locations.len();
        if n >= 2 && env.occupied.contains(&me.position) {
            let others = (n - 1) as f64;
            // how many others stand above / below on this axis (same counts as a scan)
            let count = |axis: usize, greater: bool| {
                let sorted = &env.sorted[axis];
                let v = me.position[axis];
                (if greater {
                    sorted.len() - sorted.partition_point(|&a| a <= v)
                } else {
                    sorted.partition_point(|&a| a < v)
                }) as f64
            };
            (
                count(0, true) / others - count(0, false) / others,
                count(1, true) / others - count(1, false) / others,
            )
        } else {
            (0.0, 0.0)
        }
    };

    let (mate_x, mate_y, dir_mate) = match env.nearest_mate(me) {
        Some([x1, y1]) => (
            (x0 - x1) as f64 / 1000.0,
            (y0 - y1) as f64 / 1000.0,
            degrees(((y1 - y0) as f64).atan2((x1 - x0) as f64)) / 360.0,
        ),
        None => (0.0, 0.0, 0.0),
    };

    let nb = |f: &dyn Fn(&Creature) -> f64| neighbour.map_or(0.0, f);
    let starving = if me.is_starving { 1.0 } else { -1.0 };
    let mate = if me.can_mate { 1.0 } else { -1.0 };
    let random = rng.random();

    [
        me.velocity as f64 / 31.0,
        me.current_velocity as f64 / me.velocity as f64,
        me.direction as f64 / 360.0,
        me.age as f64 / 100.0,
        me.size as f64 / 20.0,
        me.strength as f64 / 100.0,
        (me.health - 100) as f64 / 100.0,
        me.children as f64 / 10.0,
        (me.food - 100.0) / 100.0,
        me.liked as f64 / 100.0,
        me.energy as f64 / 100.0,
        starving,
        mate,
        random,
        prox_x,
        prox_y,
        dir_neighbour,
        density_x,
        density_y,
        mate_x,
        mate_y,
        dir_mate,
        nb(&|n| (n.liked as f64).tanh()),
        nb(&|n| ((me.liked - n.liked) as f64).tanh()),
        nb(&|n| n.energy as f64 / 50.0 - 1.0),
        nb(&|n| ((me.energy - n.energy) as f64 / 100.0).tanh()),
        nb(&|n| n.food / 100.0 - 1.0),
        nb(&|n| ((me.food - n.food) / 100.0).tanh()),
        nb(&|n| (n.health - 100) as f64 / 100.0),
        nb(&|n| ((me.health - n.health) as f64 / 100.0).tanh()),
        nb(&|n| n.strength as f64 / 50.0 - 1.0),
        nb(&|n| ((me.strength - n.strength) as f64 / 100.0).tanh()),
        nb(&|n| n.current_velocity as f64 / 50.0),
        nb(&|n| ((me.current_velocity - n.current_velocity) as f64 / 100.0).tanh()),
    ]
}

struct Turn<'a> {
    env: &'a Env,
    records: &'a mut Vec<Creature>,
    icons: &'a mut Vec<(Icon, [i64; 2])>,
    events: &'a mut Vec<String>,
    rng: &'a mut PyRandom,
    cfg: &'a Config,
}

impl Turn<'_> {
    /// update_environment: copy the actor into its record.
    fn save(&mut self, me: &Creature) {
        let i = self.env.name_index[&me.name];
        self.records[i] = me.clone();
    }

    /// interactions.closest_node: the nearest creature's record index, if within reach.
    fn reach(&self, me: &Creature, threshold: f64) -> Option<usize> {
        match self.env.nearest(me) {
            Some((i, d)) if d <= threshold => Some(i),
            _ => None,
        }
    }

    fn step(&mut self, me: &mut Creature, icon: Icon, goal: [i64; 2], costs_energy: bool) {
        self.icons.push((icon, me.position));
        if costs_energy {
            me.energy -= 1;
        }
        if self.env.occupied.contains(&goal) {
            return;
        }
        me.position = goal;
        self.save(me);
    }

    fn act(&mut self, me: &mut Creature, option: &str) {
        if !(me.energy > 1 && me.is_alive) {
            return;
        }
        let [x, y] = me.position;
        let v = me.current_velocity;
        match option {
            "DIR_RIGHT" | "DIR_LEFT" | "DIR_REVERSE" | "VEL_REDUCE" | "VEL_INCREASE" => {
                self.icons.push((Icon::ChangingValues, me.position));
                match option {
                    "DIR_RIGHT" => me.direction = (me.direction - 45).rem_euclid(360),
                    "DIR_LEFT" => me.direction = (me.direction + 45).rem_euclid(360),
                    "DIR_REVERSE" => me.direction = (me.direction - 180).rem_euclid(360),
                    "VEL_REDUCE" => me.current_velocity = (me.current_velocity - 1).max(0),
                    _ => me.current_velocity = (me.current_velocity + 1).min(me.velocity),
                }
            }
            "UP" => self.step(me, Icon::Up, [x - v, y], true),
            "DN" => self.step(me, Icon::Dn, [x + v, y], true),
            "L" => self.step(me, Icon::L, [x, y - v], true),
            "R" => self.step(me, Icon::R, [x, y + v], true),
            "UPR" => self.step(me, Icon::Upr, [x - v, y + v], true),
            "UPL" => self.step(me, Icon::Upl, [x - v, y - v], true),
            "DNR" => self.step(me, Icon::Dnr, [x + v, y + v], true),
            "DNL" => self.step(me, Icon::Dnl, [x + v, y - v], true),
            "RANDOM" => {
                let sx = if self.rng.choice_index(2) == 0 {
                    -1.0
                } else {
                    1.0
                };
                let dx = (sx * self.rng.random() * v as f64) as i64;
                let sy = if self.rng.choice_index(2) == 0 {
                    -1.0
                } else {
                    1.0
                };
                let dy = (sy * self.rng.random() * v as f64) as i64;
                self.step(me, Icon::Random, [x + dx, y + dy], true)
            }
            "FORWARD" | "REVERSE" => {
                let speed = if option == "FORWARD" {
                    v as f64
                } else {
                    -(v as f64)
                };
                let a = radians(me.direction as f64);
                let dx = (a.cos() * speed) as i64;
                let dy = (a.sin() * speed) as i64;
                let icon = if option == "FORWARD" {
                    Icon::Forward
                } else {
                    Icon::Reverse
                };
                self.step(me, icon, [x + dx, y + dy], true)
            }
            "HALT" => self.step(me, Icon::Halt, [x, y], false),
            "ATTACK" => self.attack(me),
            "MATE" => self.mate(me),
            "SHARE_FOOD" => self.share_food(me),
            "HUNT" => self.hunt(me),
            "HEAL_OTHER" => self.heal(me),
            "REST" => {
                self.icons.push((Icon::Plant, me.position));
                me.food += 2.0;
                self.save(me);
            }
            "SELF_REPLICATE" => self.self_replicate(me),
            _ => unreachable!("unknown action {option}"),
        }
    }

    fn attack(&mut self, me: &mut Creature) {
        let Some(t) = self.reach(me, 16.0) else {
            return;
        };
        if !self.records[t].is_alive || !(me.energy > 5) {
            return;
        }
        self.icons.push((Icon::Attack, me.position));
        self.icons.push((Icon::Attack, self.records[t].position));
        me.energy -= 5;
        me.liked -= 20;
        let target = &mut self.records[t];
        target.health -= me.strength * me.size;
        self.events
            .push(format!("{} -ATTACKED-> {}", me.name, target.name));
        if target.health < 0 {
            self.events
                .push(format!("{} -KILLED-> {}", me.name, target.name));
            target.cause_of_death = Some(Death::Attacked);
            me.food += target.food;
        }
        self.save(me);
    }

    fn mate(&mut self, me: &mut Creature) {
        let Some(t) = self.reach(me, 16.0) else {
            return;
        };
        let target = &self.records[t];
        if !(target.is_alive && target.can_mate && me.can_mate && me.is_male != target.is_male) {
            return;
        }
        if !(me.energy > 10 && target.energy > 10) {
            return;
        }
        self.icons.push((Icon::Mate, me.position));
        self.icons.push((Icon::Mate, target.position));
        me.energy -= 10;
        me.children += 1;
        me.liked += 5;
        let target = &mut self.records[t];
        target.energy -= 10;
        target.children += 1;
        let child = child_by_mating(me, &self.records[t], self.cfg, self.rng);
        self.events.push(format!(
            "{} -MATED-> {} | CHILD: {}",
            self.records[t].name, me.name, child.name
        ));
        self.save(me);
        self.records.push(child);
    }

    fn share_food(&mut self, me: &mut Creature) {
        let Some(t) = self.reach(me, 16.0) else {
            return;
        };
        if !self.records[t].is_alive || !(me.energy > 5 && me.food > 10.0) {
            return;
        }
        me.energy -= 2;
        me.food -= 10.0;
        me.liked += 20;
        self.records[t].food += 10.0;
        self.events.push(format!(
            "{} -SHARING FOOD-> {}",
            me.name, self.records[t].name
        ));
        self.save(me);
    }

    fn heal(&mut self, me: &mut Creature) {
        let Some(t) = self.reach(me, 16.0) else {
            return;
        };
        if !self.records[t].is_alive || !(me.energy > 5) {
            return;
        }
        self.icons.push((Icon::Healing, me.position));
        self.icons.push((Icon::Healing, self.records[t].position));
        me.energy -= 5;
        me.food -= 2.0;
        me.liked += 20;
        self.records[t].health += 20;
        self.events
            .push(format!("{} -HEALING-> {}", me.name, self.records[t].name));
        self.save(me);
    }

    fn hunt(&mut self, me: &mut Creature) {
        let Some(t) = self.reach(me, 20.0) else {
            return;
        };
        if !self.records[t].is_alive || !(me.energy > 5) {
            return;
        }
        self.icons.push((Icon::Hunt, me.position));
        self.icons.push((Icon::Hunt, self.records[t].position));
        me.energy -= 5;
        let target = &mut self.records[t];
        me.liked -= target.liked + 100;
        me.position = target.position;
        me.food += target.food + (target.health.max(0) * target.size) as f64;
        target.health = 0;
        target.is_alive = false;
        target.cause_of_death = Some(Death::Hunted);
        self.events
            .push(format!("{} -HUNTED-> {}", me.name, target.name));
        self.save(me);
    }

    fn self_replicate(&mut self, me: &mut Creature) {
        if !(me.food >= 150.0 && me.energy >= 100 && !me.is_male && me.can_mate) {
            return;
        }
        me.energy -= 100;
        me.food -= 100.0;
        me.children += 1;
        let child = child_of(me, me, self.cfg, self.rng);
        self.events.push(format!(
            "{} -SELF-REPLICATE-> {} | CHILD: {}",
            me.name, me.name, child.name
        ));
        self.save(me);
        self.icons.push((Icon::Mate, me.position));
        self.records.push(child);
    }
}

/// Every creature thinks and acts once (Environment export plus entity.next for each).
pub fn act_year(live: &mut [Creature], cfg: &Config, rng: &mut PyRandom) -> Year {
    let env = Env::new(live);
    let drawn = live.iter().map(|c| (c.position, c.image.clone())).collect();
    let mut records: Vec<Creature> = live.to_vec();
    let mut icons = Vec::new();
    let mut events = Vec::new();
    for i in 0..live.len() {
        let me = &mut live[i];
        let inputs = sense(me, &env, &records, rng);
        if me.brain.is_none() {
            me.brain = Some(Arc::new(Brain::from_genome(&me.genome)));
        }
        let choice = me.brain.as_ref().unwrap().decide(&inputs);
        if let Some(choice) = choice {
            let mut turn = Turn {
                env: &env,
                records: &mut records,
                icons: &mut icons,
                events: &mut events,
                rng,
                cfg,
            };
            turn.act(me, OUTPUTS[choice]);
        }
    }
    Year {
        drawn,
        records,
        icons,
        events,
    }
}

/// Status.update_status for one record: None if it died this year.
pub fn update_status(mut c: Creature, world_half: i64) -> Option<Creature> {
    // world decay
    c.food -= 1.0
        + 0.01 * c.genome.len() as f64
        + 0.025 * c.size as f64
        + 0.02 * c.current_velocity as f64;
    c.age += 1;
    // stat upkeep
    if c.energy < 10 && c.food > 5.0 {
        c.food -= 2.0;
        c.energy += 50;
    }
    if c.is_starving {
        c.health -= 5;
        c.energy -= 5;
    }
    if (c.health < 50 && c.food > 2.0 && c.energy > 5) && !c.is_starving {
        c.food -= 2.0;
        c.energy -= 5;
        c.health += 5;
    }
    if c.health < 0 {
        return None;
    }
    c.can_mate = c.age > 20 && c.food > 0.0 && c.energy > 0;
    c.is_starving = !(c.food > 0.0);
    c.energy = c.energy.clamp(0, 100);
    c.liked = c.liked.clamp(-100, 100);
    c.food = c.food.clamp(0.0, 200.0);
    c.health = c.health.clamp(0, 200);
    c.strength = c.strength.clamp(0, 100);
    // the world wraps: past one edge, you come back at the other
    let [x, y] = c.position;
    if x > world_half {
        c.position[0] = -world_half;
    }
    if x < -world_half {
        c.position[0] = world_half;
    }
    if y > world_half {
        c.position[1] = -world_half;
    }
    if y < -world_half {
        c.position[1] = world_half;
    }
    Some(c)
}
