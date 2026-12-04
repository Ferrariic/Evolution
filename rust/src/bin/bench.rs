//! Simulation speed without drawing. args: <population> <years> [seed]
use std::time::Instant;

use evolution::sim::{RunSettings, Simulation};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let population = args.get(1).map_or(100, |s| s.parse().unwrap());
    let years: usize = args.get(2).map_or(300, |s| s.parse().unwrap());
    let seed = args.get(3).cloned().unwrap_or_else(|| "bench".into());
    let settings = RunSettings {
        population,
        years,
        generations: 1,
        genome_length: 10,
        world_half: 256,
        start_food: 90,
        // never end early, so every run simulates the full number of years
        collapse_pct: 0,
        seed,
    };
    let mut sim = Simulation::new(settings, None);
    let started = Instant::now();
    let mut done = 0;
    while sim.advance().is_some() {
        done += 1;
    }
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "{population} creatures: {done} years in {seconds:.3}s, {:.3} ms per year",
        1000.0 * seconds / done as f64
    );
}
