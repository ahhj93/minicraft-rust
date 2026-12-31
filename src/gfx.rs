//! Software renderer: 8x8 sprites with four shades, each mapped to one of the
//! 216 colours of a 6x6x6 cube.

pub const MIRROR_X: u8 = 1;
pub const MIRROR_Y: u8 = 2;

/// Converts a colour written as three decimal digits (0 to 5 each) into a
/// palette index. Negative means transparent.
pub const fn shade(d: i32) -> u32 {
    if d < 0 {
        return 255;
    }
    ((d / 100 % 10) * 36 + (d / 10 % 10) * 6 + d % 10) as u32
}

/// Packs the four colours of a sprite, darkest shade first.
pub const fn color(a: i32, b: i32, c: i32, d: i32) -> u32 {
    (shade(d) << 24) + (shade(c) << 16) + (shade(b) << 8) + shade(a)
}

/// Text of a single colour on a transparent background.
pub const fn text(d: i32) -> u32 {
    color(-1, d, d, d)
}

/// The RGB value of each palette index.
pub fn palette() -> [u32; 256] {
    let mut colors = [0; 256];
    for (i, out) in colors.iter_mut().take(216).enumerate() {
        let i = i as u32;
        let (r, g, b) = (i / 36 * 51, i / 6 % 6 * 51, i % 6 * 51);
        let mid = (r * 30 + g * 59 + b * 11) / 100;
        let mute = |c: u32| (c + mid) / 2 * 230 / 255 + 10;
        *out = mute(r) << 16 | mute(g) << 8 | mute(b);
    }
    colors
}

pub struct SpriteSheet {
    width: usize,
    pixels: Vec<u8>,
}

impl SpriteSheet {
    /// Loads the sprite sheet embedded in the executable.
    pub fn load() -> Self {
        let data: &[u8] = include_bytes!("../res/icons.png");
        let mut decoder = png::Decoder::new(std::io::Cursor::new(data));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().expect("embedded sprite sheet is valid");
        let size = reader.output_buffer_size().expect("embedded sprite sheet is small");
        let mut buf = vec![0; size];
        let info = reader.next_frame(&mut buf).expect("embedded sprite sheet is valid");
        let samples = info.color_type.samples();
        // The sheet is grey; the original reads the blue channel.
        let blue = if samples >= 3 { 2 } else { 0 };
        SpriteSheet {
            width: info.width as usize,
            pixels: buf[..info.buffer_size()]
                .chunks_exact(samples)
                .map(|p| p[blue] / 64)
                .collect(),
        }
    }
}

pub struct Screen {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u8>,
    x_offset: i32,
    y_offset: i32,
    sheet: std::rc::Rc<SpriteSheet>,
}

impl Screen {
    pub fn new(w: i32, h: i32, sheet: std::rc::Rc<SpriteSheet>) -> Self {
        Screen { w, h, pixels: vec![0; (w * h) as usize], x_offset: 0, y_offset: 0, sheet }
    }

    pub fn clear(&mut self, color: u8) {
        self.pixels.fill(color);
    }

    pub fn set_offset(&mut self, x: i32, y: i32) {
        self.x_offset = x;
        self.y_offset = y;
    }

    /// Draws one 8x8 sprite. `tile` is its index in the sheet, 32 per row.
    pub fn render(&mut self, x: i32, y: i32, tile: i32, colors: u32, bits: u8) {
        let xp = x - self.x_offset;
        let yp = y - self.y_offset;
        let sheet_x = (tile % 32 * 8) as usize;
        let sheet_y = (tile / 32 * 8) as usize;

        for y in 0..8 {
            if y + yp < 0 || y + yp >= self.h {
                continue;
            }
            let ys = if bits & MIRROR_Y != 0 { 7 - y } else { y } as usize;
            for x in 0..8 {
                if x + xp < 0 || x + xp >= self.w {
                    continue;
                }
                let xs = if bits & MIRROR_X != 0 { 7 - x } else { x } as usize;
                let shade = self.sheet.pixels[sheet_x + xs + (sheet_y + ys) * self.sheet.width];
                let col = (colors >> (shade * 8)) as u8;
                if col < 255 {
                    self.pixels[((x + xp) + (y + yp) * self.w) as usize] = col;
                }
            }
        }
    }

    /// Draws a 16x16 sprite made of four consecutive cells of the sheet.
    pub fn render_16(&mut self, x: i32, y: i32, tile: i32, colors: u32) {
        for (i, (dx, dy)) in QUADRANTS.into_iter().enumerate() {
            let cell = i as i32 % 2 + i as i32 / 2 * 32;
            self.render(x + dx, y + dy, tile + cell, colors, 0);
        }
    }

    /// Blacks out what `light` leaves in the dark, with a dithered edge.
    pub fn overlay(&mut self, light: &Screen, xa: i32, ya: i32) {
        const DITHER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
        for (i, (pixel, light)) in self.pixels.iter_mut().zip(&light.pixels).enumerate() {
            let (x, y) = (i as i32 % self.w, i as i32 / self.w);
            if light / 10 <= DITHER[(((x + xa) & 3) + ((y + ya) & 3) * 4) as usize] {
                *pixel = 0;
            }
        }
    }

    pub fn render_light(&mut self, x: i32, y: i32, r: i32) {
        let x = x - self.x_offset;
        let y = y - self.y_offset;
        for yy in (y - r).max(0)..(y + r).min(self.h) {
            for xx in (x - r).max(0)..(x + r).min(self.w) {
                let dist = (xx - x) * (xx - x) + (yy - y) * (yy - y);
                if dist <= r * r {
                    let brightness = (255 - dist * 255 / (r * r)) as u8;
                    let pixel = &mut self.pixels[(xx + yy * self.w) as usize];
                    *pixel = (*pixel).max(brightness);
                }
            }
        }
    }

    pub fn text(&mut self, msg: &str, x: i32, y: i32, col: u32) {
        const CHARS: &str = concat!(
            "ABCDEFGHIJKLMNOPQRSTUVWXYZ      ",
            "0123456789.,!?'\"-+=/\\%()<>:;     ",
        );
        for (i, c) in msg.chars().enumerate() {
            if let Some(ix) = CHARS.find(c.to_ascii_uppercase()) {
                self.render(x + i as i32 * 8, y, ix as i32 + 30 * 32, col, 0);
            }
        }
    }

    /// Draws a titled menu frame; coordinates are in 8x8 cells, inclusive.
    pub fn frame(&mut self, title: &str, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.border(x0 * 8, y0 * 8, x1 - x0, y1 - y0);
        for y in y0 + 1..y1 {
            for x in x0 + 1..x1 {
                self.render(x * 8, y * 8, 2 + 13 * 32, color(5, 5, 5, 5), 1);
            }
        }
        self.text(title, x0 * 8 + 8, y0 * 8, color(5, 5, 5, 550));
    }

    /// Draws a hollow frame `w` cells wide and `h` cells tall, plus one.
    pub fn border(&mut self, x: i32, y: i32, w: i32, h: i32) {
        const COL: u32 = color(-1, 1, 5, 445);
        const CORNER: i32 = 13 * 32;
        let (x1, y1) = (x + w * 8, y + h * 8);
        self.render(x, y, CORNER, COL, 0);
        self.render(x1, y, CORNER, COL, MIRROR_X);
        self.render(x, y1, CORNER, COL, MIRROR_Y);
        self.render(x1, y1, CORNER, COL, MIRROR_X | MIRROR_Y);
        for i in 1..w {
            self.render(x + i * 8, y, CORNER + 1, COL, 0);
            self.render(x + i * 8, y1, CORNER + 1, COL, MIRROR_Y);
        }
        for i in 1..h {
            self.render(x, y + i * 8, CORNER + 2, COL, 0);
            self.render(x1, y + i * 8, CORNER + 2, COL, MIRROR_X);
        }
    }
}

/// Offsets of the four 8x8 cells of a 16x16 tile, in drawing order.
pub const QUADRANTS: [(i32, i32); 4] = [(0, 0), (8, 0), (0, 8), (8, 8)];
