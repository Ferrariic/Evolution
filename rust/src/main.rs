//! Evolution, the Rust app: a start menu, then the world, with live stats beside it.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod render;
mod settings;

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;
use egui::{Color32, Key, RichText, Sense, TextureHandle, TextureOptions};

use evolution::sim::genetics::{Creature, gene_hex};
use evolution::sim::world::Year;
use evolution::sim::{GenerationStats, Simulation, save};
use render::Canvas;
use settings::{NUMBER_FIELDS, SPEEDS, Settings, WORLD_SIZES};

const EVENT_LINES: usize = 200;
const TURBO_BUDGET: Duration = Duration::from_millis(12);

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Evolution")
            .with_inner_size([980.0, 660.0])
            .with_min_inner_size([640.0, 480.0]),
        ..Default::default()
    };
    // --no-menu skips the menu and runs with the last settings, like the Python version
    let no_menu = std::env::args().any(|a| a == "--no-menu");
    eframe::run_native(
        "Evolution",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            let mut app = App::new();
            if no_menu {
                app.start();
            }
            Ok(Box::new(app))
        }),
    )
}

struct App {
    settings: Settings,
    run: Option<Run>,
    error: Option<String>,
}

struct Run {
    sim: Simulation,
    canvas: Canvas,
    texture: Option<TextureHandle>,
    shown: Option<(usize, usize, Year)>,
    speed: usize,
    paused: bool,
    owed: f64,
    show_icons: bool,
    selected: Option<Arc<str>>,
    history: Vec<GenerationStats>,
    events: VecDeque<String>,
    finished: bool,
    years_done: u64,
    rate_window: (Instant, u64),
    years_per_second: f64,
    /// Where the world was last drawn on screen, and its zoom.
    view: Option<(egui::Rect, f32)>,
}

impl App {
    fn new() -> Self {
        App {
            settings: settings::load(),
            run: None,
            error: None,
        }
    }

    fn start(&mut self) {
        self.settings = self.settings.clone().sanitised();
        settings::store(&self.settings);
        let start = if self.settings.load_latest {
            match std::fs::read_to_string(settings::save_path())
                .map_err(|e| e.to_string())
                .and_then(|t| save::from_json(&t))
            {
                Ok(records) => Some(records),
                Err(e) => {
                    self.error = Some(format!("Could not read the last save: {e}"));
                    return;
                }
            }
        } else {
            None
        };
        let speed = SPEEDS
            .iter()
            .position(|(n, _)| *n == self.settings.speed)
            .unwrap_or(1);
        self.error = None;
        self.run = Some(Run {
            sim: Simulation::new(self.settings.run_settings(), start),
            canvas: Canvas::new(self.settings.world_half),
            texture: None,
            shown: None,
            speed,
            paused: false,
            owed: 0.0,
            show_icons: self.settings.actions,
            selected: None,
            history: Vec::new(),
            events: VecDeque::new(),
            finished: false,
            years_done: 0,
            rate_window: (Instant::now(), 0),
            years_per_second: 0.0,
            view: None,
        });
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let mut start = false;
        let mut quit = false;
        egui::CentralPanel::default().show(ui, |ui| {
            const WIDTH: f32 = 700.0;
            let pad = ((ui.available_width() - WIDTH) / 2.0).max(0.0);
            ui.horizontal_top(|ui| {
            ui.add_space(pad);
            ui.vertical(|ui| {
            ui.set_width(WIDTH.min(ui.available_width()));
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.heading(RichText::new("Evolution").size(28.0).strong());
                ui.label("Start settings");
                ui.add_space(12.0);
            });
            let s = &mut self.settings;
            egui::Frame::group(ui.style()).inner_margin(16.0).show(ui, |ui| {
                egui::Grid::new("settings").num_columns(3).spacing([16.0, 10.0]).show(ui, |ui| {
                    for (key, label, low, high, hint) in NUMBER_FIELDS {
                        ui.label(label);
                        if key == "start_food" {
                            ui.add(egui::DragValue::new(&mut s.start_food).range(low as i64..=high as i64));
                        } else {
                            ui.add(egui::DragValue::new(s.number(key)).range(low..=high));
                        }
                        ui.weak(hint);
                        ui.end_row();
                    }

                    ui.label("World size");
                    let current = WORLD_SIZES.iter().find(|(_, h)| *h == s.world_half).map_or("Medium (512 px)", |(n, _)| *n);
                    egui::ComboBox::from_id_salt("world").selected_text(current).show_ui(ui, |ui| {
                        for (name, half) in WORLD_SIZES {
                            ui.selectable_value(&mut s.world_half, half, name);
                        }
                    });
                    ui.weak("the view scales to fit the window");
                    ui.end_row();

                    ui.label("Speed");
                    egui::ComboBox::from_id_salt("speed").selected_text(s.speed.clone()).show_ui(ui, |ui| {
                        for (name, _) in SPEEDS {
                            ui.selectable_value(&mut s.speed, name.to_string(), name);
                        }
                    });
                    ui.weak("Turbo runs as fast as it can; + and - change it while running");
                    ui.end_row();

                    ui.label("Random seed");
                    ui.add(egui::TextEdit::singleline(&mut s.seed).desired_width(120.0));
                    ui.weak("same seed, same run as the Python version; blank = random");
                    ui.end_row();
                });
                ui.add_space(8.0);
                ui.checkbox(&mut s.actions, "Show action icons above creatures");
                let has_save = settings::save_path().exists();
                ui.add_enabled_ui(has_save, |ui| {
                    ui.checkbox(&mut s.load_latest, "Continue from the last saved generation");
                });
                if !has_save {
                    s.load_latest = false;
                }
            });
            ui.add_space(8.0);
            ui.weak("While it runs: click a creature to follow it; + and - change speed; Space pauses; Esc returns here.");
            if let Some(e) = &self.error {
                ui.colored_label(Color32::LIGHT_RED, e);
            }
            ui.add_space(8.0);
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 34.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let go = egui::Button::new(RichText::new("Start").strong().size(16.0)).min_size(egui::vec2(96.0, 30.0)).fill(Color32::from_rgb(40, 110, 60));
                if ui.add(go).clicked() {
                    start = true;
                }
                if ui.button("Quit").clicked() {
                    quit = true;
                }
                if ui.button("Defaults").clicked() {
                    self.settings = Settings::default();
                }
            });
            });
            });
        });
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            start = true;
        }
        if quit {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if start {
            self.start();
        }
    }
}

impl Run {
    /// Runs the years this frame is owed at the current speed.
    fn simulate(&mut self, dt: f64) {
        if self.paused || self.finished {
            return;
        }
        let frame_start = Instant::now();
        let mut budget = match SPEEDS[self.speed].1 {
            Some(rate) => {
                self.owed = (self.owed + dt * rate).min(rate * 0.25 + 1.0);
                let n = self.owed.floor();
                self.owed -= n;
                n as u64
            }
            None => u64::MAX,
        };
        while budget > 0 {
            let Some(step) = self.sim.advance() else {
                self.finished = true;
                break;
            };
            budget -= 1;
            self.years_done += 1;
            for line in &step.world.events {
                if self.events.len() == EVENT_LINES {
                    self.events.pop_front();
                }
                self.events.push_back(line.clone());
            }
            if let Some(stats) = step.generation_end.clone() {
                let _ = std::fs::write(settings::save_path(), save::to_json(&step.world.records));
                self.history.push(stats);
            }
            self.finished = step.finished;
            self.shown = Some((step.generation, step.year, step.world));
            if self.finished || frame_start.elapsed() > TURBO_BUDGET {
                break;
            }
        }
        let (since, done) = self.rate_window;
        let elapsed = since.elapsed().as_secs_f64();
        if elapsed >= 0.5 {
            self.years_per_second = (self.years_done - done) as f64 / elapsed;
            self.rate_window = (Instant::now(), self.years_done);
        }
    }

    fn selected_record(&self) -> Option<&Creature> {
        let name = self.selected.as_ref()?;
        self.shown
            .as_ref()?
            .2
            .records
            .iter()
            .find(|c| &c.name == name)
    }

    fn side_panel(&mut self, ui: &mut egui::Ui) -> bool {
        let mut back = false;
        let s = &self.sim.settings;
        ui.heading("Evolution");
        if let Some((g, y, world)) = &self.shown {
            ui.label(format!(
                "Generation {} of {}   Year {} of {}",
                g + 1,
                s.generations,
                y + 1,
                s.years
            ));
            ui.label(format!("Creatures: {}", world.records.len()));
        }
        ui.label(format!("{:.0} years per second", self.years_per_second));
        if self.finished {
            ui.colored_label(Color32::LIGHT_GREEN, "Run finished");
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Speed");
            egui::ComboBox::from_id_salt("run_speed")
                .selected_text(SPEEDS[self.speed].0)
                .show_ui(ui, |ui| {
                    for (i, (name, _)) in SPEEDS.iter().enumerate() {
                        ui.selectable_value(&mut self.speed, i, *name);
                    }
                });
            if ui
                .button(if self.paused { "Resume" } else { "Pause" })
                .clicked()
            {
                self.paused = !self.paused;
            }
        });
        ui.checkbox(&mut self.show_icons, "Action icons");
        if ui.button("Back to menu").clicked() {
            back = true;
        }
        ui.separator();

        ui.strong("Selected creature");
        match (self.selected.is_some(), self.selected_record()) {
            (_, Some(c)) => {
                egui::Grid::new("creature").num_columns(2).show(ui, |ui| {
                    let rows = [
                        ("Name", c.name.to_string()),
                        ("First gene", gene_hex(c.genome[0])),
                        ("Genes", c.genome.len().to_string()),
                        ("Generation", c.generation.to_string()),
                        ("Age", c.age.to_string()),
                        ("Health", c.health.to_string()),
                        ("Strength", c.strength.to_string()),
                        ("Energy", c.energy.to_string()),
                        ("Food", format!("{:.1}", c.food)),
                        ("Children", c.children.to_string()),
                        ("Liked", c.liked.to_string()),
                        ("Sex", if c.is_male { "male" } else { "female" }.into()),
                        (
                            "Alive",
                            if c.is_alive {
                                "yes".into()
                            } else {
                                format!(
                                    "no ({})",
                                    c.cause_of_death.map_or("unknown", |d| d.as_str())
                                )
                            },
                        ),
                    ];
                    for (k, v) in rows {
                        ui.weak(k);
                        ui.label(v);
                        ui.end_row();
                    }
                });
            }
            (true, None) => {
                ui.weak("It is gone: died, or its generation ended.");
            }
            (false, None) => {
                ui.weak("Click a creature to follow it.");
            }
        }
        ui.separator();

        ui.strong("Generations");
        if self.history.is_empty() {
            ui.weak("Stats appear when the first generation ends.");
        } else {
            ui.weak("Survivors per generation");
            survivors_chart(ui, &self.history);
            egui::Grid::new("history")
                .num_columns(5)
                .striped(true)
                .show(ui, |ui| {
                    for h in ["Gen", "Survived", "Age", "Food", "Genes"] {
                        ui.weak(h);
                    }
                    ui.end_row();
                    for h in self.history.iter().rev().take(6) {
                        ui.label((h.generation + 1).to_string());
                        ui.label(format!("{}/{}", h.survivors, h.population_limit));
                        ui.label(format!("{:.1}", h.age));
                        ui.label(format!("{:.1}", h.food));
                        ui.label(h.unique_genes.to_string());
                        ui.end_row();
                    }
                });
        }
        ui.separator();

        egui::CollapsingHeader::new("Events")
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .max_height(160.0)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for line in &self.events {
                            ui.monospace(line);
                        }
                    });
            });
        back
    }
}

/// Survivors per generation as a small line chart.
fn survivors_chart(ui: &mut egui::Ui, history: &[GenerationStats]) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 60.0), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, ui.visuals().extreme_bg_color);
    let shown = &history[history.len().saturating_sub(200)..];
    let max = shown
        .iter()
        .map(|h| h.population_limit)
        .max()
        .unwrap_or(1)
        .max(1) as f32;
    let plot = rect.shrink(4.0);
    let points: Vec<egui::Pos2> = shown
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let x = if shown.len() == 1 {
                plot.center().x
            } else {
                plot.left() + plot.width() * i as f32 / (shown.len() - 1) as f32
            };
            egui::pos2(x, plot.bottom() - plot.height() * h.survivors as f32 / max)
        })
        .collect();
    if points.len() == 1 {
        painter.circle_filled(points[0], 2.5, Color32::LIGHT_GREEN);
    } else {
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(1.5, Color32::LIGHT_GREEN),
        ));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

impl App {
    /// One frame of the app. Separate from `eframe::App::ui` so tests can drive it.
    fn show(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let Some(run) = self.run.as_mut() else {
            self.menu(ui);
            return;
        };

        let (escape, faster, slower, pause, dt) = ctx.input(|i| {
            (
                i.key_pressed(Key::Escape),
                i.key_pressed(Key::Plus) || i.key_pressed(Key::Equals),
                i.key_pressed(Key::Minus),
                i.key_pressed(Key::Space),
                i.unstable_dt.min(0.1) as f64,
            )
        });
        if faster {
            run.speed = (run.speed + 1).min(SPEEDS.len() - 1);
        }
        if slower {
            run.speed = run.speed.saturating_sub(1);
        }
        if pause {
            run.paused = !run.paused;
        }
        run.simulate(dt);

        if let Some((_, _, world)) = &run.shown {
            run.canvas
                .draw(world, run.show_icons, run.selected.as_deref());
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [run.canvas.size, run.canvas.size],
                &run.canvas.rgba,
            );
            match &mut run.texture {
                Some(t) => t.set(image, TextureOptions::NEAREST),
                None => {
                    run.texture = Some(ctx.load_texture("world", image, TextureOptions::NEAREST))
                }
            }
        }

        let mut back = escape;
        egui::Panel::right("side")
            .resizable(false)
            .exact_size(300.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    back |= run.side_panel(ui);
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_gray(12)))
            .show(ui, |ui| {
                let (panel, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
                let Some(texture) = &run.texture else { return };
                let size = run.canvas.size as f32;
                // whole-number zoom keeps pixels crisp; shrink smoothly only if the window is too small
                let fit = (panel.width().min(panel.height()) / size).max(0.1);
                let scale = if fit >= 1.0 { fit.floor() } else { fit };
                let world_rect = egui::Rect::from_center_size(
                    panel.center(),
                    egui::vec2(size * scale, size * scale),
                );
                run.view = Some((world_rect, scale));
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter()
                    .image(texture.id(), world_rect, uv, Color32::WHITE);

                let banner = if run.finished {
                    Some("Run finished")
                } else if run.paused {
                    Some("Paused (Space to resume)")
                } else {
                    None
                };
                if let Some(text) = banner {
                    let at = world_rect.center_top() + egui::vec2(0.0, 10.0);
                    let galley = ui.painter().layout_no_wrap(
                        text.into(),
                        egui::FontId::proportional(18.0),
                        Color32::WHITE,
                    );
                    let backing = egui::Align2::CENTER_TOP
                        .anchor_size(at, galley.size())
                        .expand(6.0);
                    ui.painter()
                        .rect_filled(backing, 4.0, Color32::from_black_alpha(190));
                    ui.painter()
                        .galley(backing.min + egui::vec2(6.0, 6.0), galley, Color32::WHITE);
                }
                if response.clicked()
                    && let Some(pos) = response.interact_pointer_pos()
                    && world_rect.contains(pos)
                {
                    run.select_at(pos);
                }
            });

        if back {
            self.run = None;
            return;
        }
        ctx.request_repaint();
    }
}

impl Run {
    /// Selects the creature drawn nearest to a point in the window.
    fn select_at(&mut self, pos: egui::Pos2) {
        let (Some((rect, scale)), Some((_, _, world))) = (self.view, &self.shown) else {
            return;
        };
        let local = (pos - rect.min) / scale;
        let target = self.canvas.world(local.y, local.x);
        let nearest = world
            .drawn
            .iter()
            .enumerate()
            .min_by_key(|(_, (p, _))| (p[0] - target[0]).pow(2) + (p[1] - target[1]).pow(2));
        self.selected = nearest.map(|(i, _)| world.records[i].name.clone());
    }
}

#[cfg(test)]
mod ui_tests;
