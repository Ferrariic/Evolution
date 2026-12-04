//! Genomes, traits, sprites and births. Mirrors `Entity/genetics.py` and the creation
//! order in `Entity/entity.py`, including the exact order of every random draw.

use std::sync::Arc;

use super::brain::Brain;
use super::rng::PyRandom;

pub const SPRITE: usize = 8;
pub type Sprite = Arc<[[u8; 3]; SPRITE * SPRITE]>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Death {
    Attacked,
    Hunted,
}

impl Death {
    pub fn as_str(self) -> &'static str {
        match self {
            Death::Attacked => "Attacked",
            Death::Hunted => "Hunted",
        }
    }
}

/// One creature. The simulation keeps two lists of these each year, as the Python code
/// does: the live creatures that think and act, and the year's records
/// (`environment_json`) that actions write to and the next year is rebuilt from.
#[derive(Clone)]
pub struct Creature {
    pub name: Arc<str>,
    pub genome: Arc<Vec<u32>>,
    pub position: [i64; 2],
    pub velocity: i64,
    pub current_velocity: i64,
    pub direction: i64,
    pub is_alive: bool,
    pub is_male: bool,
    pub will_flee: bool,
    pub generation: i64,
    pub age: i64,
    pub size: i64,
    pub strength: i64,
    pub health: i64,
    pub children: i64,
    pub image: Sprite,
    pub food: f64,
    pub is_starving: bool,
    pub liked: i64,
    pub energy: i64,
    pub can_mate: bool,
    pub brain: Option<Arc<Brain>>,
    pub cause_of_death: Option<Death>,
}

/// World-wide start settings that births read (src/World/config.py).
#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub world_half: i64,
    pub start_food: i64,
}

impl Config {
    pub fn spawn_position(&self, rng: &mut PyRandom) -> [i64; 2] {
        let x = rng.randint(-self.world_half, self.world_half);
        let y = rng.randint(-self.world_half, self.world_half);
        [x, y]
    }

    pub fn birth_food(&self, rng: &mut PyRandom) -> f64 {
        rng.randint((self.start_food - 10).max(1), self.start_food + 10) as f64
    }
}

const NAME_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

pub fn random_name(rng: &mut PyRandom) -> Arc<str> {
    let name: String = (0..12)
        .map(|_| NAME_CHARS[rng.choices_index(NAME_CHARS.len())] as char)
        .collect();
    name.into()
}

/// generate_genome_RAND2HEX: each gene is 32 calls to getrandbits(1), most significant bit first.
pub fn generate_genome(length: usize, rng: &mut PyRandom) -> Vec<u32> {
    (0..length)
        .map(|_| (0..32).fold(0u32, |gene, _| (gene << 1) | rng.getrandbits(1)))
        .collect()
}

/// decode_genome_HEX2BIN(mutate=True): every bit flips with probability 1/128,
/// visiting bits most significant first, gene by gene.
pub fn mutate(genome: &[u32], rng: &mut PyRandom) -> Vec<u32> {
    genome
        .iter()
        .map(|&gene| {
            let mut out = gene;
            for bit in (0..32).rev() {
                if rng.randint(1, 128) == 1 {
                    out ^= 1 << bit;
                }
            }
            out
        })
        .collect()
}

/// cross_over_HEX_A_HEX (its cross_over_engine; random_engine is never used).
pub fn crossover(genome1: &[u32], genome2: &[u32], rng: &mut PyRandom) -> Vec<u32> {
    let dna1 = mutate(genome1, rng);
    let dna2 = mutate(genome2, rng);
    let cap = if rng.choice_index(2) == 0 {
        dna1[0]
    } else {
        dna2[0]
    };
    let mean = (dna1.len() + dna2.len()) as f64 / 2.0;
    let objective = ((mean + rng.randint(-1, 1) as f64) as i64).max(1) as usize;
    let (first, second) = if rng.choice_index(2) == 0 {
        (&dna1, &dna2)
    } else {
        (&dna2, &dna1)
    };
    let mut genome = vec![cap];
    genome.extend(first[1..].iter().chain(second[1..].iter()).take(objective));
    genome
}

/// Python's hex(): "0x" plus lowercase digits, no padding.
pub fn gene_hex(gene: u32) -> String {
    format!("0x{gene:x}")
}

pub fn genome_hex(genome: &[u32]) -> String {
    genome
        .iter()
        .map(|&g| gene_hex(g))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn parse_genome(text: &str) -> Option<Vec<u32>> {
    text.split(' ')
        .map(|g| u32::from_str_radix(g.trim_start_matches("0x"), 16).ok())
        .collect()
}

/// Bits a..b of a gene, counted from the most significant bit (Python's string slice [a:b]).
fn field(gene: u32, a: u32, b: u32) -> i64 {
    ((gene >> (32 - b)) & ((1u32 << (b - a)) - 1)) as i64
}

pub struct Traits {
    pub velocity: i64,
    pub is_male: bool,
    pub will_flee: bool,
    pub size: i64,
    pub strength: i64,
    pub health: i64,
    pub image: Sprite,
}

pub fn traits(genome: &[u32]) -> Traits {
    let g = genome[0];
    Traits {
        velocity: field(g, 0, 5) + 1,
        is_male: field(g, 0, 1) == 1,
        will_flee: field(g, 1, 2) == 1,
        size: field(g, 24, 27) + 1,
        strength: field(g, 12, 18) + 1,
        health: field(g, 5, 12) + 1,
        image: sprite(g),
    }
}

/// assign_image_8X8: the gene's 32 bits as an 8x4 half, mirrored to 8x8, in the gene's colour.
pub fn sprite(gene: u32) -> Sprite {
    let colour = [
        field(gene, 0, 8) as u8,
        field(gene, 8, 16) as u8,
        field(gene, 16, 24) as u8,
    ];
    let mut img = [[0u8; 3]; SPRITE * SPRITE];
    for row in 0..8u32 {
        for col in 0..4u32 {
            if field(gene, row * 4 + col, row * 4 + col + 1) == 1 {
                img[(row * 8 + col) as usize] = colour;
                img[(row * 8 + 7 - col) as usize] = colour;
            }
        }
    }
    Arc::new(img)
}

fn born(
    name: Arc<str>,
    genome: Vec<u32>,
    position: [i64; 2],
    direction: i64,
    food: f64,
    generation: i64,
) -> Creature {
    let t = traits(&genome);
    Creature {
        name,
        genome: Arc::new(genome),
        position,
        velocity: t.velocity,
        current_velocity: t.velocity,
        direction,
        is_alive: true,
        is_male: t.is_male,
        will_flee: t.will_flee,
        generation,
        age: 0,
        size: t.size,
        strength: t.strength,
        health: t.health,
        children: 0,
        image: t.image,
        food,
        is_starving: false,
        liked: 0,
        energy: 100,
        can_mate: false,
        brain: None,
        cause_of_death: None,
    }
}

/// Entity(genome_length=...): name, genome, position, direction, food, in that order.
pub fn new_creature(genome_length: usize, cfg: &Config, rng: &mut PyRandom) -> Creature {
    let name = random_name(rng);
    let genome = generate_genome(genome_length, rng);
    let position = cfg.spawn_position(rng);
    let direction = rng.randint(0, 359);
    let food = cfg.birth_food(rng);
    born(name, genome, position, direction, food, 0)
}

/// mate_parents_OBJ_DICT: a child from mating in the world. It starts on the parent's spot.
pub fn child_by_mating(
    parent: &Creature,
    partner: &Creature,
    cfg: &Config,
    rng: &mut PyRandom,
) -> Creature {
    let name = random_name(rng);
    let genome = crossover(&parent.genome, &partner.genome, rng);
    let food = cfg.birth_food(rng);
    let direction = rng.randint(0, 359);
    let generation = parent.generation.max(partner.generation) + 1;
    born(name, genome, parent.position, direction, food, generation)
}

/// mate_parents_OBJ_OBJ: a child for the next generation, or from self-replication.
pub fn child_of(
    parent1: &Creature,
    parent2: &Creature,
    cfg: &Config,
    rng: &mut PyRandom,
) -> Creature {
    let name = random_name(rng);
    let genome = crossover(&parent1.genome, &parent2.genome, rng);
    let food = cfg.birth_food(rng);
    let generation = parent1.generation.max(parent2.generation) + 1;
    let direction = rng.randint(0, 359);
    let position = cfg.spawn_position(rng);
    born(name, genome, position, direction, food, generation)
}
