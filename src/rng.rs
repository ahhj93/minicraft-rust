//! `java.util.Random`, reproduced bit for bit so that a given seed yields the
//! same worlds as the original game.

use std::cell::Cell;
use std::rc::Rc;

const MULTIPLIER: i64 = 0x5_DEEC_E66D;
const MASK: i64 = (1 << 48) - 1;

pub struct Random {
    seed: Cell<i64>,
    next_gaussian: Cell<Option<f64>>,
}

/// The generator shared by every part of a running game.
pub type SharedRandom = Rc<Random>;

impl Random {
    pub fn new(seed: i64) -> Self {
        Random {
            seed: Cell::new((seed ^ MULTIPLIER) & MASK),
            next_gaussian: Cell::new(None),
        }
    }

    fn next(&self, bits: u32) -> i32 {
        let seed = self.seed.get().wrapping_mul(MULTIPLIER).wrapping_add(0xB) & MASK;
        self.seed.set(seed);
        (seed >> (48 - bits)) as i32
    }

    /// Uniform integer in `0..bound`. `bound` must be positive.
    pub fn int(&self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        let mut r = self.next(31);
        if bound & (bound - 1) == 0 {
            return ((bound as i64 * r as i64) >> 31) as i32;
        }
        let mut u = r;
        loop {
            r = u % bound;
            if u.wrapping_sub(r).wrapping_add(bound - 1) >= 0 {
                return r;
            }
            u = self.next(31);
        }
    }

    /// True once every `n` calls on average.
    pub fn one_in(&self, n: i32) -> bool {
        self.int(n) == 0
    }

    pub fn bool(&self) -> bool {
        self.next(1) != 0
    }

    pub fn float(&self) -> f32 {
        self.next(24) as f32 / (1 << 24) as f32
    }

    fn double(&self) -> f64 {
        let high = (self.next(26) as i64) << 27;
        (high + self.next(27) as i64) as f64 / (1i64 << 53) as f64
    }

    pub fn gaussian(&self) -> f64 {
        if let Some(g) = self.next_gaussian.take() {
            return g;
        }
        loop {
            let v1 = 2.0 * self.double() - 1.0;
            let v2 = 2.0 * self.double() - 1.0;
            let s = v1 * v1 + v2 * v2;
            if s < 1.0 && s != 0.0 {
                let m = (-2.0 * s.ln() / s).sqrt();
                self.next_gaussian.set(Some(v2 * m));
                return v1 * m;
            }
        }
    }
}
