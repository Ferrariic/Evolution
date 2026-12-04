//! Saves in the Python version's data.json format ({"environment_json": [records]}), so a
//! run saved by either version can be continued by the other.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::brain::Brain;
use super::genetics::{Creature, Death, genome_hex, parse_genome, sprite};

fn record(c: &Creature) -> Value {
    let image: Vec<Vec<[u8; 3]>> = c.image.chunks(8).map(|row| row.to_vec()).collect();
    let brain = c.brain.as_ref().map(|b| {
        b.connections
            .iter()
            .map(|k| {
                json!([
                    if k.from_input { "input" } else { "inner" },
                    k.source,
                    if k.to_output { "output" } else { "inner" },
                    k.sink,
                    k.weight
                ])
            })
            .collect::<Vec<_>>()
    });
    json!({
        "name": &*c.name,
        "position": c.position,
        "velocity": c.velocity,
        "current_velocity": c.current_velocity,
        "direction": c.direction,
        "is_Alive": c.is_alive,
        "is_Male": c.is_male,
        "will_Flee": c.will_flee,
        "genome": genome_hex(&c.genome),
        "generation": c.generation,
        "age": c.age,
        "size": c.size,
        "strength": c.strength,
        "health": c.health,
        "children": c.children,
        "image": image,
        "food": c.food,
        "is_starving": c.is_starving,
        "liked": c.liked,
        "energy": c.energy,
        "inventory": [],
        "can_mate": c.can_mate,
        "brain": brain,
        "cause_of_death": c.cause_of_death.map(Death::as_str),
    })
}

pub fn to_json(records: &[Creature]) -> String {
    let mut root = Map::new();
    root.insert(
        "environment_json".into(),
        Value::Array(records.iter().map(record).collect()),
    );
    Value::Object(root).to_string()
}

fn int(v: &Value, key: &str) -> Result<i64, String> {
    match &v[key] {
        Value::Number(n) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .ok_or(format!("{key} is not a number")),
        _ => Err(format!("{key} is missing")),
    }
}

fn float(v: &Value, key: &str) -> Result<f64, String> {
    v[key].as_f64().ok_or(format!("{key} is missing"))
}

fn boolean(v: &Value, key: &str) -> Result<bool, String> {
    v[key].as_bool().ok_or(format!("{key} is missing"))
}

fn creature(v: &Value) -> Result<Creature, String> {
    let genome = v["genome"]
        .as_str()
        .and_then(parse_genome)
        .ok_or("genome is missing or unreadable")?;
    if genome.is_empty() {
        return Err("empty genome".into());
    }
    let position = v["position"]
        .as_array()
        .filter(|p| p.len() == 2)
        .ok_or("position is missing")?;
    let coord = |i: usize| {
        position[i]
            .as_i64()
            .or_else(|| position[i].as_f64().map(|f| f as i64))
            .ok_or("bad position")
    };
    Ok(Creature {
        name: v["name"].as_str().ok_or("name is missing")?.into(),
        position: [coord(0)?, coord(1)?],
        velocity: int(v, "velocity")?,
        current_velocity: int(v, "current_velocity")?,
        direction: int(v, "direction")?,
        is_alive: boolean(v, "is_Alive")?,
        is_male: boolean(v, "is_Male")?,
        will_flee: boolean(v, "will_Flee")?,
        generation: int(v, "generation")?,
        age: int(v, "age")?,
        size: int(v, "size")?,
        strength: int(v, "strength")?,
        health: int(v, "health")?,
        children: int(v, "children")?,
        // the sprite and brain follow from the genome, so they are rebuilt rather than read
        image: sprite(genome[0]),
        food: float(v, "food")?,
        is_starving: boolean(v, "is_starving")?,
        liked: int(v, "liked")?,
        energy: int(v, "energy")?,
        can_mate: boolean(v, "can_mate")?,
        brain: if v["brain"].is_null() {
            None
        } else {
            Some(Arc::new(Brain::from_genome(&genome)))
        },
        cause_of_death: match v["cause_of_death"].as_str() {
            Some("Attacked") => Some(Death::Attacked),
            Some("Hunted") => Some(Death::Hunted),
            _ => None,
        },
        genome: Arc::new(genome),
    })
}

pub fn from_json(text: &str) -> Result<Vec<Creature>, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let records = root["environment_json"]
        .as_array()
        .ok_or("no environment_json in the save")?;
    records
        .iter()
        .enumerate()
        .map(|(i, r)| creature(r).map_err(|e| format!("creature {i}: {e}")))
        .collect()
}
