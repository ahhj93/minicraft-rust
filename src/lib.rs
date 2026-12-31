//! Minicraft, ported from Java to Rust.
//!
//! The library holds the whole game and touches neither the window nor the
//! audio device, so it can run headless. `main.rs` plugs it into the desktop.

pub mod crafting;
pub mod entity;
pub mod game;
pub mod gfx;
pub mod input;
pub mod item;
pub mod level;
pub mod levelgen;
pub mod menu;
pub mod player;
pub mod rng;
pub mod sound;
pub mod tile;
