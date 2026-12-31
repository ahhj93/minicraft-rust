//! World generation: diamond-square noise, then random decoration.

use crate::rng::Random;
use crate::tile::Tile;

pub struct Map {
    pub tiles: Vec<Tile>,
    pub data: Vec<u8>,
}

struct Noise {
    w: i32,
    h: i32,
    values: Vec<f64>,
}

impl Noise {
    /// `w` and `h` must be equal powers of two.
    fn generate(rng: &Random, w: i32, h: i32, feature_size: i32) -> Vec<f64> {
        let mut noise = Noise { w, h, values: vec![0.0; (w * h) as usize] };
        // A value in -1..1. Single precision matters for matching the original.
        let jitter = || rng.float() * 2.0 - 1.0;

        for y in (0..w).step_by(feature_size as usize) {
            for x in (0..w).step_by(feature_size as usize) {
                noise.set(x, y, jitter() as f64);
            }
        }

        let mut step = feature_size;
        let mut scale = 1.0 / w as f64;
        let mut scale_mod = 1.0;
        while step > 1 {
            let half = step / 2;
            let offset = || (jitter() * step as f32) as f64 * scale;
            for y in (0..w).step_by(step as usize) {
                for x in (0..w).step_by(step as usize) {
                    let a = noise.get(x, y);
                    let b = noise.get(x + step, y);
                    let c = noise.get(x, y + step);
                    let d = noise.get(x + step, y + step);
                    noise.set(x + half, y + half, (a + b + c + d) / 4.0 + offset());
                }
            }
            for y in (0..w).step_by(step as usize) {
                for x in (0..w).step_by(step as usize) {
                    let a = noise.get(x, y);
                    let b = noise.get(x + step, y);
                    let c = noise.get(x, y + step);
                    let d = noise.get(x + half, y + half);
                    let e = noise.get(x + half, y - half);
                    let f = noise.get(x - half, y + half);
                    let h = (a + b + d + e) / 4.0 + offset() * 0.5;
                    let g = (a + c + d + f) / 4.0 + offset() * 0.5;
                    noise.set(x + half, y, h);
                    noise.set(x, y + half, g);
                }
            }
            step /= 2;
            scale *= scale_mod + 0.8;
            scale_mod *= 0.3;
        }
        noise.values
    }

    fn index(&self, x: i32, y: i32) -> usize {
        ((x & (self.w - 1)) + (y & (self.h - 1)) * self.w) as usize
    }

    fn get(&self, x: i32, y: i32) -> f64 {
        self.values[self.index(x, y)]
    }

    fn set(&mut self, x: i32, y: i32, value: f64) {
        let i = self.index(x, y);
        self.values[i] = value;
    }
}

struct Builder<'a> {
    rng: &'a Random,
    w: i32,
    h: i32,
    map: Map,
}

impl<'a> Builder<'a> {
    fn new(rng: &'a Random, w: i32, h: i32) -> Self {
        let size = (w * h) as usize;
        Builder { rng, w, h, map: Map { tiles: vec![Tile::Grass; size], data: vec![0; size] } }
    }

    fn noise(&self, feature_size: i32) -> Vec<f64> {
        Noise::generate(self.rng, self.w, self.h, feature_size)
    }

    fn noises<const N: usize>(&self, feature_size: i32) -> [Vec<f64>; N] {
        std::array::from_fn(|_| self.noise(feature_size))
    }

    /// Penalty that grows sharply towards the edges of the map.
    fn edge(&self, i: usize) -> f64 {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        let xd = (x as f64 / (self.w as f64 - 1.0) * 2.0 - 1.0).abs();
        let yd = (y as f64 / (self.h as f64 - 1.0) * 2.0 - 1.0).abs();
        let dist = if xd >= yd { xd } else { yd };
        let dist = dist * dist * dist * dist;
        dist * dist * dist * dist * 20.0
    }

    /// Replaces the tile at a position if it is inside the map, at least
    /// `margin` away from the edge, and currently `from`.
    fn replace(&mut self, x: i32, y: i32, margin: i32, from: Tile, to: Tile) -> Option<usize> {
        if x < margin || y < margin || x >= self.w - margin || y >= self.h - margin {
            return None;
        }
        let i = (x + y * self.w) as usize;
        if self.map.tiles[i] != from {
            return None;
        }
        self.map.tiles[i] = to;
        Some(i)
    }

    /// A random value in `-n+1..n`, denser around zero.
    fn spread(&self, n: i32) -> i32 {
        self.rng.int(n) - self.rng.int(n)
    }

    /// Puts `tile` in random spots surrounded by `ground`, up to `max` times.
    fn scatter(&mut self, tries: i32, margin: i32, ground: Tile, tile: Tile, max: i32) {
        let mut count = 0;
        for _ in 0..tries {
            let x = self.rng.int(self.w - margin * 2) + margin;
            let y = self.rng.int(self.h - margin * 2) + margin;
            let clear = (y - 1..=y + 1).all(|yy| {
                (x - 1..=x + 1).all(|xx| self.map.tiles[(xx + yy * self.w) as usize] == ground)
            });
            if clear {
                self.map.tiles[(x + y * self.w) as usize] = tile;
                count += 1;
                if count == max {
                    break;
                }
            }
        }
    }
}

impl Map {
    fn count(&self, tile: Tile) -> usize {
        self.tiles.iter().filter(|&&t| t == tile).count()
    }

    /// Generates maps until one meets the conditions.
    fn generate(create: impl Fn() -> Map, valid: impl Fn(&Map) -> bool) -> Map {
        loop {
            let map = create();
            if valid(&map) {
                return map;
            }
        }
    }

    pub fn surface(rng: &Random, w: i32, h: i32) -> Map {
        Map::generate(
            || surface(rng, w, h),
            |m| {
                [Tile::Rock, Tile::Sand, Tile::Grass, Tile::Tree].iter().all(|&t| m.count(t) >= 100)
                    && m.count(Tile::StairsDown) >= 2
            },
        )
    }

    /// `depth` goes from 1 to 3.
    pub fn underground(rng: &Random, w: i32, h: i32, depth: i32) -> Map {
        Map::generate(
            || underground(rng, w, h, depth),
            |m| {
                m.count(Tile::Rock) >= 100
                    && m.count(Tile::Dirt) >= 100
                    && m.count(ore(depth)) >= 20
                    && (depth >= 3 || m.count(Tile::StairsDown) >= 2)
            },
        )
    }

    pub fn sky(rng: &Random, w: i32, h: i32) -> Map {
        Map::generate(
            || sky(rng, w, h),
            |m| m.count(Tile::Cloud) >= 2000 && m.count(Tile::StairsDown) >= 2,
        )
    }
}

fn ore(depth: i32) -> Tile {
    match depth {
        1 => Tile::IronOre,
        2 => Tile::GoldOre,
        _ => Tile::GemOre,
    }
}

fn ridge(a: &[f64], b: &[f64], i: usize) -> f64 {
    (a[i] - b[i]).abs() * 3.0 - 2.0
}

fn ridge3(n: &[Vec<f64>; 3], i: usize) -> f64 {
    ((n[0][i] - n[1][i]).abs() - n[2][i]).abs() * 3.0 - 2.0
}

fn surface(rng: &Random, w: i32, h: i32) -> Map {
    let mut b = Builder::new(rng, w, h);
    let mnoise = b.noises::<3>(16);
    let noise = b.noises::<2>(32);

    for i in 0..b.map.tiles.len() {
        let val = ridge(&noise[0], &noise[1], i) + 1.0 - b.edge(i);
        b.map.tiles[i] = if val < -0.5 {
            Tile::Water
        } else if val > 0.5 && ridge3(&mnoise, i) < -1.5 {
            Tile::Rock
        } else {
            Tile::Grass
        };
    }

    // Deserts.
    for _ in 0..w * h / 2800 {
        let (xs, ys) = (rng.int(w), rng.int(h));
        for _ in 0..10 {
            let x = xs + rng.int(21) - 10;
            let y = ys + rng.int(21) - 10;
            for _ in 0..100 {
                let xo = x + b.spread(5);
                let yo = y + b.spread(5);
                for yy in yo - 1..=yo + 1 {
                    for xx in xo - 1..=xo + 1 {
                        b.replace(xx, yy, 0, Tile::Grass, Tile::Sand);
                    }
                }
            }
        }
    }

    // Forests.
    for _ in 0..w * h / 400 {
        let (x, y) = (rng.int(w), rng.int(h));
        for _ in 0..200 {
            let xx = x + b.spread(15);
            let yy = y + b.spread(15);
            b.replace(xx, yy, 0, Tile::Grass, Tile::Tree);
        }
    }

    // Flower beds.
    for _ in 0..w * h / 400 {
        let (x, y) = (rng.int(w), rng.int(h));
        let col = rng.int(4);
        for _ in 0..30 {
            let xx = x + b.spread(5);
            let yy = y + b.spread(5);
            if let Some(i) = b.replace(xx, yy, 0, Tile::Grass, Tile::Flower) {
                b.map.data[i] = (col + rng.int(4) * 16) as u8;
            }
        }
    }

    for _ in 0..w * h / 100 {
        let (x, y) = (rng.int(w), rng.int(h));
        b.replace(x, y, 0, Tile::Sand, Tile::Cactus);
    }

    b.scatter(w * h / 100, 1, Tile::Rock, Tile::StairsDown, 4);
    b.map
}

fn underground(rng: &Random, w: i32, h: i32, depth: i32) -> Map {
    let mut b = Builder::new(rng, w, h);
    let mnoise = b.noises::<3>(16);
    let nnoise = b.noises::<3>(16);
    let wnoise = b.noises::<3>(16);
    let noise = b.noises::<2>(32);
    let liquid = if depth > 2 { Tile::Lava } else { Tile::Water };

    for i in 0..b.map.tiles.len() {
        let val = ridge(&noise[0], &noise[1], i) + 1.0 - b.edge(i);
        let mval = ridge3(&mnoise, i);
        let nval = ridge3(&nnoise, i);
        // Based on nval, not on the first two wnoise maps: the original has
        // this slip, and it shapes the lakes.
        let wval = (nval - wnoise[2][i]).abs() * 3.0 - 2.0;

        b.map.tiles[i] = if val > -2.0 && wval < -2.0 + (depth / 2 * 3) as f64 {
            liquid
        } else if val > -2.0 && (mval < -1.7 || nval < -1.4) {
            Tile::Dirt
        } else {
            Tile::Rock
        };
    }

    for _ in 0..w * h / 400 {
        let (x, y) = (rng.int(w), rng.int(h));
        for _ in 0..30 {
            let xx = x + b.spread(5);
            let yy = y + b.spread(5);
            b.replace(xx, yy, 2, Tile::Rock, ore(depth));
        }
    }

    if depth < 3 {
        b.scatter(w * h / 100, 10, Tile::Rock, Tile::StairsDown, 4);
    }
    b.map
}

fn sky(rng: &Random, w: i32, h: i32) -> Map {
    let mut b = Builder::new(rng, w, h);
    let noise = b.noises::<2>(8);

    for i in 0..b.map.tiles.len() {
        let val = -ridge(&noise[0], &noise[1], i) - 2.2 + 1.0 - b.edge(i);
        b.map.tiles[i] = if val < -0.25 { Tile::InfiniteFall } else { Tile::Cloud };
    }

    b.scatter(w * h / 50, 1, Tile::Cloud, Tile::CloudCactus, i32::MAX);
    b.scatter(w * h, 1, Tile::Cloud, Tile::StairsDown, 2);
    b.map
}
