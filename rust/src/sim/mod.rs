//! The simulation, ported from the Python version in src/World.

pub mod brain;
pub mod genetics;
pub mod rng;
pub mod save;
pub mod world;

use genetics::{Config, Creature, child_of, new_creature};
use rng::PyRandom;
use world::{Year, act_year, update_status};

/// What a run starts from (the start menu's settings that the simulation reads).
#[derive(Clone, Debug)]
pub struct RunSettings {
    pub population: usize,
    pub years: usize,
    pub generations: usize,
    pub genome_length: usize,
    pub world_half: i64,
    pub start_food: i64,
    pub collapse_pct: usize,
    /// Empty means a random seed.
    pub seed: String,
}

/// End-of-generation numbers (Generation.statistics).
#[derive(Clone, Debug)]
pub struct GenerationStats {
    pub generation: usize,
    pub survivors: usize,
    pub population_limit: usize,
    pub unique_genes: usize,
    pub age: f64,
    pub strength: f64,
    pub children: f64,
    pub food: f64,
    pub current_velocity: f64,
}

impl GenerationStats {
    /// The text Python prints, line for line.
    pub fn python_lines(&self) -> String {
        format!(
            "Survivors: {}/{}\nGenes: {}\nAge: {}\nStrength: {}\nChildren {}\nFood: {}\nCurrent Velocity: {}",
            self.survivors,
            self.population_limit,
            self.unique_genes,
            py_float(self.age),
            py_float(self.strength),
            py_float(self.children),
            py_float(self.food),
            py_float(self.current_velocity)
        )
    }
}

/// str() of a Python float, for the values statistics prints.
pub fn py_float(x: f64) -> String {
    if x.is_nan() {
        "nan".into()
    } else if x.fract() == 0.0 && x.abs() < 1e16 {
        format!("{x:.1}")
    } else {
        format!("{x}")
    }
}

/// numpy's pairwise summation (used by np.mean on float arrays).
fn pairwise_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        a.iter().fold(0.0, |s, v| s + v)
    } else if n <= 128 {
        let mut r = [0.0f64; 8];
        r.copy_from_slice(&a[..8]);
        let mut i = 8;
        while i < n - n % 8 {
            for k in 0..8 {
                r[k] += a[i + k];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for v in &a[i..] {
            res += v;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_sum(&a[..n2]) + pairwise_sum(&a[n2..])
    }
}

/// round(np.mean(values), 2), as numpy computes it.
fn mean_2dp(values: &[f64]) -> f64 {
    let mean = pairwise_sum(values) / values.len() as f64;
    (mean * 100.0).round_ties_even() / 100.0
}

/// What one call to `Simulation::advance` produced.
pub struct Advance {
    pub generation: usize,
    pub year: usize,
    pub world: Year,
    /// Set when this year ended a generation.
    pub generation_end: Option<GenerationStats>,
    /// Set when the run is over: all generations done, or nobody left to breed.
    pub finished: bool,
}

/// The World.py run loop, one year per `advance` call.
pub struct Simulation {
    pub settings: RunSettings,
    pub cfg: Config,
    pub rng: PyRandom,
    pub live: Vec<Creature>,
    pub generation: usize,
    pub year: usize,
    pub finished: bool,
    threshold: usize,
}

impl Simulation {
    pub fn new(settings: RunSettings, start: Option<Vec<Creature>>) -> Self {
        let mut rng = if settings.seed.is_empty() {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos() as u64);
            PyRandom::from_u64(nanos)
        } else {
            PyRandom::from_str_seed(&settings.seed)
        };
        let cfg = Config {
            world_half: settings.world_half,
            start_food: settings.start_food,
        };
        let world_half = settings.world_half;
        let live = match start {
            // Continuing from a save: Python runs the status update on the saved records.
            Some(records) => records
                .into_iter()
                .filter_map(|c| update_status(c, world_half))
                .collect(),
            None => (0..settings.population)
                .map(|_| new_creature(settings.genome_length, &cfg, &mut rng))
                .collect(),
        };
        let threshold = settings.population * settings.collapse_pct / 100;
        let finished = settings.generations == 0;
        Simulation {
            settings,
            cfg,
            rng,
            live,
            generation: 0,
            year: 0,
            finished,
            threshold,
        }
    }

    pub fn advance(&mut self) -> Option<Advance> {
        if self.finished {
            return None;
        }
        let (generation, year) = (self.generation, self.year);
        let world = act_year(&mut self.live, &self.cfg, &mut self.rng);
        let collapsed = world.records.len() <= self.threshold;
        if !collapsed {
            self.live = world
                .records
                .iter()
                .cloned()
                .filter_map(|c| update_status(c, self.cfg.world_half))
                .collect();
        }
        let mut generation_end = None;
        if collapsed || year + 1 == self.settings.years {
            let stats = self.statistics();
            generation_end = Some(stats);
            match self.rebuild() {
                Some(next) => self.live = next,
                None => self.finished = true,
            }
            self.generation += 1;
            self.year = 0;
            if self.generation == self.settings.generations {
                self.finished = true;
            }
        } else {
            self.year += 1;
        }
        Some(Advance {
            generation,
            year,
            world,
            generation_end,
            finished: self.finished,
        })
    }

    fn statistics(&self) -> GenerationStats {
        let column =
            |f: &dyn Fn(&Creature) -> f64| mean_2dp(&self.live.iter().map(f).collect::<Vec<_>>());
        let genes: std::collections::HashSet<u32> = self
            .live
            .iter()
            .flat_map(|c| c.genome.iter().copied())
            .collect();
        GenerationStats {
            generation: self.generation,
            survivors: self.live.len(),
            population_limit: self.settings.population,
            unique_genes: genes.len(),
            age: column(&|c| c.age as f64),
            strength: column(&|c| c.strength as f64),
            children: column(&|c| c.children as f64),
            food: column(&|c| c.food),
            current_velocity: column(&|c| c.current_velocity as f64),
        }
    }

    /// Generation.rebuild_population: the next generation is all new children of
    /// random pairs of survivors. None if there are no survivors.
    fn rebuild(&mut self) -> Option<Vec<Creature>> {
        if self.live.is_empty() {
            return None;
        }
        let mut next = Vec::with_capacity(self.settings.population);
        while next.len() < self.settings.population {
            let a = self.rng.choices_index(self.live.len());
            let b = self.rng.choices_index(self.live.len());
            next.push(child_of(
                &self.live[a],
                &self.live[b],
                &self.cfg,
                &mut self.rng,
            ));
        }
        Some(next)
    }
}

#[cfg(test)]
mod tests;
