//! Fingerprint the Rust simulation year by year, in the same text format as the Python
//! harness, so the two can be compared exactly. Also used for benchmarking.
//! args: <population> <years> <generations> <seed> <out.json> [world_half start_food collapse_pct genome_length] [dump "[g,y]"]

use std::time::Instant;

use evolution::sim::genetics::{Creature, genome_hex};
use evolution::sim::world::ICON_ORDER;
use evolution::sim::{RunSettings, Simulation};
use sha2::{Digest, Sha256};

fn fbits(x: f64) -> String {
    x.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn tf(v: bool) -> &'static str {
    if v { "T" } else { "F" }
}

fn brain_text(c: &Creature) -> String {
    match &c.brain {
        None => "None".into(),
        Some(b) => b
            .connections
            .iter()
            .map(|k| {
                format!(
                    "{},{},{},{},{}",
                    if k.from_input { "input" } else { "inner" },
                    k.source,
                    if k.to_output { "output" } else { "inner" },
                    k.sink,
                    fbits(k.weight)
                )
            })
            .collect::<Vec<_>>()
            .join(";"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let num = |i: usize, default: i64| args.get(i).map_or(default, |s| s.parse().unwrap());
    let settings = RunSettings {
        population: num(1, 100) as usize,
        years: num(2, 300) as usize,
        generations: num(3, 1) as usize,
        seed: args.get(4).cloned().unwrap_or_default(),
        world_half: num(6, 256),
        start_food: num(7, 90),
        collapse_pct: num(8, 33) as usize,
        genome_length: num(9, 10) as usize,
    };
    let out = args
        .get(5)
        .cloned()
        .unwrap_or_else(|| "rust_fp.json".into());
    let dump: Option<(usize, usize)> = args.get(10).map(|s| {
        let v: Vec<usize> = serde_json::from_str(s).unwrap();
        (v[0], v[1])
    });

    let started = Instant::now();
    // EVO_LOAD=<data.json> continues from a save, like the menu's "Continue" option
    let start = std::env::var("EVO_LOAD").ok().map(|path| {
        evolution::sim::save::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
    });
    let mut sim = Simulation::new(settings, start);
    let mut years = Vec::new();
    let mut stats: Vec<String> = Vec::new();
    while let Some(step) = sim.advance() {
        let recs = &step.world.records;
        let mut text = vec![format!("{} {} {}", step.generation, step.year, recs.len())];
        for r in recs {
            text.push(
                [
                    r.name.to_string(),
                    genome_hex(&r.genome),
                    r.position[0].to_string(),
                    r.position[1].to_string(),
                    r.velocity.to_string(),
                    r.current_velocity.to_string(),
                    r.direction.to_string(),
                    tf(r.is_alive).into(),
                    tf(r.is_male).into(),
                    tf(r.will_flee).into(),
                    r.generation.to_string(),
                    r.age.to_string(),
                    r.size.to_string(),
                    r.strength.to_string(),
                    r.health.to_string(),
                    r.children.to_string(),
                    fbits(r.food),
                    tf(r.is_starving).into(),
                    r.liked.to_string(),
                    r.energy.to_string(),
                    tf(r.can_mate).into(),
                    r.cause_of_death
                        .map_or("None".into(), |d| d.as_str().to_string()),
                    brain_text(r),
                ]
                .join("|"),
            );
        }
        for icon in ICON_ORDER {
            let points: Vec<String> = step
                .world
                .icons
                .iter()
                .filter(|(k, _)| *k == icon)
                .map(|(_, p)| format!("{},{}", p[0], p[1]))
                .collect();
            text.push(format!("{}:{}", icon.key(), points.join(";")));
        }
        text.extend(step.world.events.iter().cloned());
        let joined = text.join("\n");
        let digest: String = Sha256::digest(joined.as_bytes())
            .iter()
            .take(8)
            .map(|b| format!("{b:02x}"))
            .collect();
        years.push(serde_json::json!([
            step.generation,
            step.year,
            recs.len(),
            digest
        ]));
        if dump == Some((step.generation, step.year)) {
            std::fs::write(format!("{out}.dump.txt"), &joined).unwrap();
        }
        if step.generation_end.is_some() {
            // EVO_SAVE=<path> writes the save the app writes at the end of each generation
            if let Ok(path) = std::env::var("EVO_SAVE") {
                std::fs::write(path, evolution::sim::save::to_json(&step.world.records)).unwrap();
            }
        }
        if let Some(s) = &step.generation_end {
            stats.push(s.python_lines());
            if s.survivors == 0 {
                stats.push("Population could not be rebuilt.".into());
                stats.push("Simulation Complete.".into());
                stats.push("The population died out.".into());
            }
        }
    }
    let seconds = started.elapsed().as_secs_f64();
    std::fs::write(
        &out,
        serde_json::json!({"years": years, "stats": stats, "seconds": seconds}).to_string(),
    )
    .unwrap();
    println!(
        "rust: {} years, {} stats/other lines, {:.3}s ({:.3} ms/year)",
        years.len(),
        stats.len(),
        seconds,
        1000.0 * seconds / years.len() as f64
    );
}
