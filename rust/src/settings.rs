//! The start menu's settings: same fields, defaults and limits as the Python menu
//! (src/World/menu.py), remembered between runs in the data folder.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use evolution::sim::RunSettings;

pub const WORLD_SIZES: [(&str, i64); 4] = [
    ("Small (384 px)", 192),
    ("Medium (512 px)", 256),
    ("Large (640 px)", 320),
    ("Huge (768 px)", 384),
];

/// name, simulated years per second (None: as many as fit in each frame)
pub const SPEEDS: [(&str, Option<f64>); 4] = [
    ("Slow", Some(5.0)),
    ("Normal", Some(20.0)),
    ("Fast", Some(60.0)),
    ("Turbo", None),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub population: usize,
    pub years: usize,
    pub generations: usize,
    pub genome_length: usize,
    pub world_half: i64,
    pub start_food: i64,
    pub collapse_pct: usize,
    pub seed: String,
    pub speed: String,
    pub actions: bool,
    pub load_latest: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            population: 100,
            years: 300,
            generations: 10000,
            genome_length: 10,
            world_half: 256,
            start_food: 90,
            collapse_pct: 33,
            seed: String::new(),
            speed: "Normal".into(),
            actions: true,
            load_latest: false,
        }
    }
}

/// key, label, low, high, hint
pub const NUMBER_FIELDS: [(&str, &str, usize, usize, &str); 6] = [
    (
        "population",
        "Starting population",
        2,
        1000,
        "creatures in each generation",
    ),
    (
        "years",
        "Years per generation",
        1,
        5000,
        "turns before survivors breed",
    ),
    (
        "generations",
        "Generations",
        1,
        1_000_000,
        "how many generations to run",
    ),
    (
        "genome_length",
        "Genes per creature",
        1,
        64,
        "brain size; longer costs more food",
    ),
    (
        "start_food",
        "Food at birth",
        10,
        500,
        "each newborn gets this, +/- 10",
    ),
    (
        "collapse_pct",
        "End generation early at",
        0,
        99,
        "% of population left alive",
    ),
];

impl Settings {
    pub fn number(&mut self, key: &str) -> &mut usize {
        match key {
            "population" => &mut self.population,
            "years" => &mut self.years,
            "generations" => &mut self.generations,
            "genome_length" => &mut self.genome_length,
            "collapse_pct" => &mut self.collapse_pct,
            _ => unreachable!(),
        }
    }

    /// Keeps every value inside its limits and the choices to known names.
    pub fn sanitised(mut self) -> Self {
        for (key, _, low, high, _) in NUMBER_FIELDS {
            if key == "start_food" {
                self.start_food = self.start_food.clamp(low as i64, high as i64);
            } else {
                let v = self.number(key);
                *v = (*v).clamp(low, high);
            }
        }
        if !WORLD_SIZES.iter().any(|(_, h)| *h == self.world_half) {
            self.world_half = 256;
        }
        if !SPEEDS.iter().any(|(n, _)| *n == self.speed) {
            self.speed = "Normal".into();
        }
        self
    }

    pub fn run_settings(&self) -> RunSettings {
        RunSettings {
            population: self.population,
            years: self.years,
            generations: self.generations,
            genome_length: self.genome_length,
            world_half: self.world_half,
            start_food: self.start_food,
            collapse_pct: self.collapse_pct,
            seed: self.seed.trim().to_string(),
        }
    }
}

/// %APPDATA%\Evolution on Windows; elsewhere, a Data folder in the working directory.
pub fn data_dir() -> PathBuf {
    // EVOLUTION_DATA_DIR overrides the location (the tests use it to stay out of APPDATA)
    if let Some(dir) = std::env::var_os("EVOLUTION_DATA_DIR") {
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }
    let dir = std::env::var_os("APPDATA")
        .map(|d| PathBuf::from(d).join("Evolution"))
        .unwrap_or_else(|| PathBuf::from("Data"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

pub fn save_path() -> PathBuf {
    data_dir().join("data.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|t| serde_json::from_str::<Settings>(&t).ok())
        .unwrap_or_default()
        .sanitised()
}

pub fn store(settings: &Settings) {
    if let Ok(text) = serde_json::to_string_pretty(settings) {
        let _ = std::fs::write(settings_path(), text);
    }
}
