//! Draws a year into an RGBA buffer, matching the Python layout (draw_screen.py and
//! assets.py): a square world of 2*half+5 pixels, sprites centred on each creature,
//! action icons 8 pixels above it. Two deliberate differences: only lit pixels are drawn,
//! so sprites and icons no longer stamp black squares over their neighbours, and anything
//! partly off the edge is clipped instead of skipped.

use crate::icons;
use evolution::sim::genetics::SPRITE;
use evolution::sim::world::Year;

pub struct Canvas {
    pub size: usize,
    pub half: i64,
    pub rgba: Vec<u8>,
}

impl Canvas {
    pub fn new(world_half: i64) -> Self {
        let size = (2 * world_half + 5) as usize;
        Canvas {
            size,
            half: world_half,
            rgba: vec![0; size * size * 4],
        }
    }

    fn put(&mut self, row: i64, col: i64, rgb: [u8; 3]) {
        if row < 0 || col < 0 || row >= self.size as i64 || col >= self.size as i64 {
            return;
        }
        let i = (row as usize * self.size + col as usize) * 4;
        self.rgba[i..i + 4].copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
    }

    /// World position to pixel (row, column). The first coordinate runs down the screen.
    pub fn pixel(&self, position: [i64; 2]) -> (i64, i64) {
        (position[0] + self.half, position[1] + self.half)
    }

    /// Pixel (row, column) back to a world position.
    pub fn world(&self, row: f32, col: f32) -> [i64; 2] {
        [row as i64 - self.half, col as i64 - self.half]
    }

    /// Draws the creatures where they stood at the start of the year, as Python does,
    /// so each action icon sits above the creature that took it.
    pub fn draw(&mut self, year: &Year, show_icons: bool, selected: Option<&str>) {
        self.rgba
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|p| p.copy_from_slice(&[0, 0, 0, 255]));
        for (position, image) in &year.drawn {
            let (r, k) = self.pixel(*position);
            let half = (SPRITE / 2) as i64;
            for (i, rgb) in image.iter().enumerate() {
                if *rgb != [0, 0, 0] {
                    self.put(
                        r - half + (i / SPRITE) as i64,
                        k - half + (i % SPRITE) as i64,
                        *rgb,
                    );
                }
            }
        }
        if show_icons {
            for (icon, position) in &year.icons {
                let art = icons::art(*icon);
                let (r, k) = self.pixel(*position);
                let (r, k) = (r - 8, k);
                for (dr, row) in art.mask.iter().enumerate() {
                    for (dk, on) in row.iter().enumerate() {
                        if *on == 1 {
                            self.put(r - 3 + dr as i64, k - 3 + dk as i64, art.colour);
                        }
                    }
                }
            }
        }
        let selected = selected.and_then(|name| year.records.iter().position(|c| &*c.name == name));
        if let Some(position) = selected.and_then(|i| year.drawn.get(i)).map(|(p, _)| *p) {
            let (r, k) = self.pixel(position);
            for d in -6..=6 {
                for (rr, kk) in [
                    (r - 6, k + d),
                    (r + 6, k + d),
                    (r + d, k - 6),
                    (r + d, k + 6),
                ] {
                    self.put(rr, kk, [255, 255, 0]);
                }
            }
        }
    }
}
