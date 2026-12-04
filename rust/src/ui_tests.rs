//! Drives the app's real frame code headlessly with egui input events: key presses,
//! pointer moves and clicks, the same events a window would deliver.

use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput, Rect, pos2, vec2};
use std::sync::Mutex;

/// The tests share one data folder and environment, so they run one at a time.
static LOCK: Mutex<()> = Mutex::new(());

struct Driver {
    ctx: egui::Context,
    app: App,
    time: f64,
}

impl Driver {
    fn new(settings: Settings) -> Self {
        let dir = std::env::temp_dir().join("evolution-ui-tests");
        let _ = std::fs::remove_dir_all(&dir);
        // SAFETY: tests hold LOCK, so nothing else reads the environment meanwhile
        unsafe { std::env::set_var("EVOLUTION_DATA_DIR", &dir) };
        settings::store(&settings);
        let mut d = Driver {
            ctx: egui::Context::default(),
            app: App::new(),
            time: 0.0,
        };
        d.frame(vec![]);
        d
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 1.0 / 60.0;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(980.0, 660.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let _ = self.ctx.run_ui(raw, |ui| app.show(ui));
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }

    fn key(&mut self, key: Key) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
    }

    fn click(&mut self, pos: egui::Pos2) {
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos)]);
        self.frame(vec![button(true)]);
        self.frame(vec![button(false)]);
    }

    fn run(&self) -> &Run {
        self.app.run.as_ref().expect("a run should be going")
    }
}

fn seeded(speed: &str) -> Settings {
    Settings {
        seed: "ui-test".into(),
        speed: speed.into(),
        ..Settings::default()
    }
}

#[test]
fn enter_starts_a_run_and_escape_returns_to_the_menu() {
    let _guard = LOCK.lock().unwrap();
    let mut d = Driver::new(seeded("Normal"));
    assert!(d.app.run.is_none(), "starts on the menu");
    d.key(Key::Enter);
    assert!(d.app.run.is_some(), "Enter starts the run");
    d.frames(60);
    let (_, year, _) = d.run().shown.as_ref().expect("years have run");
    assert!(
        *year >= 10,
        "about a second at Normal (20 years a second) runs ~20 years, got {year}"
    );
    d.key(Key::Escape);
    assert!(d.app.run.is_none(), "Esc returns to the menu");
}

#[test]
fn clicking_a_creature_selects_it() {
    let _guard = LOCK.lock().unwrap();
    let mut d = Driver::new(seeded("Normal"));
    d.key(Key::Enter);
    d.frames(10);
    d.key(Key::Space);
    assert!(d.run().paused);
    d.frames(2);

    let run = d.run();
    let (rect, scale) = run.view.expect("the world has been drawn");
    let world = &run.shown.as_ref().unwrap().2;
    // pick a creature with nobody else within 12 pixels, so the click is unambiguous
    let alone = world
        .drawn
        .iter()
        .enumerate()
        .find(|(i, (p, _))| {
            world
                .drawn
                .iter()
                .enumerate()
                .all(|(j, (q, _))| j == *i || (p[0] - q[0]).abs() + (p[1] - q[1]).abs() > 12)
        })
        .map(|(i, (p, _))| (i, *p))
        .expect("someone stands alone");
    let (i, p) = alone;
    let half = run.canvas.half as f32;
    // the world's first coordinate runs down the screen, the second across
    let screen = rect.min
        + vec2(
            (p[1] as f32 + half + 0.5) * scale,
            (p[0] as f32 + half + 0.5) * scale,
        );
    let want = world.records[i].name.clone();
    d.click(screen);
    assert_eq!(
        d.run().selected.as_deref(),
        Some(&*want),
        "the clicked creature is selected"
    );

    // clicking the empty margin outside the world changes nothing
    d.click(pos2(2.0, 2.0));
    assert_eq!(d.run().selected.as_deref(), Some(&*want));
}

#[test]
fn plus_minus_change_speed_and_space_pauses() {
    let _guard = LOCK.lock().unwrap();
    let mut d = Driver::new(seeded("Normal"));
    d.key(Key::Enter);
    assert_eq!(SPEEDS[d.run().speed].0, "Normal");
    d.key(Key::Plus);
    assert_eq!(SPEEDS[d.run().speed].0, "Fast");
    d.key(Key::Equals);
    assert_eq!(SPEEDS[d.run().speed].0, "Turbo");
    d.key(Key::Plus);
    assert_eq!(SPEEDS[d.run().speed].0, "Turbo", "stays at the fastest");
    d.key(Key::Minus);
    assert_eq!(SPEEDS[d.run().speed].0, "Fast");

    d.key(Key::Space);
    let before = d.run().shown.as_ref().map(|(g, y, _)| (*g, *y));
    d.frames(30);
    assert_eq!(
        d.run().shown.as_ref().map(|(g, y, _)| (*g, *y)),
        before,
        "nothing moves while paused"
    );
    d.key(Key::Space);
    d.frames(30);
    assert_ne!(
        d.run().shown.as_ref().map(|(g, y, _)| (*g, *y)),
        before,
        "it runs again after Space"
    );
}

#[test]
fn a_finished_generation_is_logged_and_saved() {
    let _guard = LOCK.lock().unwrap();
    let mut d = Driver::new(Settings {
        years: 5,
        generations: 2,
        ..seeded("Turbo")
    });
    d.key(Key::Enter);
    d.frames(5);
    let run = d.run();
    assert!(
        run.finished,
        "two generations of five years finish within a few Turbo frames"
    );
    assert_eq!(run.history.len(), 2, "one stats row per generation");
    let saved = std::fs::read_to_string(settings::save_path()).expect("a save is written");
    let records = save::from_json(&saved).expect("and it loads back");
    assert!(!records.is_empty());

    // the save can be continued from the menu
    d.key(Key::Escape);
    d.app.settings.load_latest = true;
    d.key(Key::Enter);
    assert!(
        d.app.run.is_some() && d.app.error.is_none(),
        "continuing from the save starts a run"
    );
}
