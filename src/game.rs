use std::cell::RefCell;
use std::rc::Rc;

use crate::entity::{Entity, Kind, Mob};
use crate::gfx::{color, palette, Screen, SpriteSheet};
use crate::input::Input;
use crate::level::{Event, Level};
use crate::menu::Menu;
use crate::player::Player;
use crate::rng::{Random, SharedRandom};
use crate::sound::Sound;

pub const NAME: &str = "Minicraft";
pub const WIDTH: usize = 160;
pub const HEIGHT: usize = 120;

const LEVEL_SIZE: i32 = 128;
/// Index of the surface; the sky is above, the caves below.
const SURFACE: usize = 3;

pub struct Game {
    pub input: Input,
    /// Sounds to play, emptied by the front end.
    pub sounds: Vec<Sound>,
    /// Ticks since the start of the game, focused or not.
    tick_count: i32,
    /// Ticks played in the levels; animates water and lava.
    tile_ticks: i32,
    /// Ticks since the character was born.
    pub game_time: i32,

    /// From the deepest cave to the sky.
    levels: Vec<Level>,
    current_level: usize,
    menu: Option<Menu>,
    dead_time: i32,
    pending_level_change: i32,
    won_timer: i32,
    has_won: bool,

    screen: RefCell<Screen>,
    light_screen: RefCell<Screen>,
    palette: [u32; 256],
    rng: SharedRandom,
}

impl Game {
    /// Starts on the title screen. The seed decides everything random.
    pub fn new(seed: i64) -> Self {
        let sheet = Rc::new(SpriteSheet::load());
        let rng = Rc::new(Random::new(seed));
        Game {
            input: Input::default(),
            sounds: vec![],
            tick_count: 0,
            tile_ticks: 0,
            game_time: 0,
            levels: create_world(&rng),
            current_level: SURFACE,
            menu: Some(Menu::title()),
            dead_time: 0,
            pending_level_change: 0,
            won_timer: 0,
            has_won: false,
            screen: RefCell::new(Screen::new(WIDTH as i32, HEIGHT as i32, sheet.clone())),
            light_screen: RefCell::new(Screen::new(WIDTH as i32, HEIGHT as i32, sheet)),
            palette: palette(),
            rng,
        }
    }

    /// Creates a new world and a new character.
    pub fn reset(&mut self) {
        self.dead_time = 0;
        self.won_timer = 0;
        self.game_time = 0;
        self.has_won = false;
        self.levels = create_world(&self.rng);
        self.current_level = SURFACE;
    }

    pub fn in_menu(&self) -> bool {
        self.menu.is_some()
    }

    pub fn level(&self) -> &Level {
        &self.levels[self.current_level]
    }

    pub fn level_mut(&mut self) -> &mut Level {
        &mut self.levels[self.current_level]
    }

    fn player_id(&self) -> usize {
        self.level().player.expect("the player is in the current level")
    }

    pub fn player_entity(&self) -> &Entity {
        self.level().entity(self.player_id())
    }

    pub fn player_entity_mut(&mut self) -> &mut Entity {
        let id = self.player_id();
        self.level_mut().entity_mut(id)
    }

    pub fn player_mob(&self) -> &Mob {
        self.level().mob(self.player_id())
    }

    pub fn player_mob_mut(&mut self) -> &mut Mob {
        match &mut self.player_entity_mut().kind {
            Kind::Mob(mob) => mob,
            _ => unreachable!("the player is a mob"),
        }
    }

    pub fn player(&self) -> &Player {
        self.level().player_ref(self.player_id())
    }

    pub fn player_mut(&mut self) -> &mut Player {
        let id = self.player_id();
        self.level_mut().player_mut(id)
    }

    /// Advances the game by a sixtieth of a second.
    pub fn tick(&mut self, focused: bool) {
        self.tick_count += 1;
        if !focused {
            self.input.release_all();
            return;
        }
        let dead = self.player_entity().removed;
        if !dead && !self.has_won {
            self.game_time += 1;
        }

        self.input.tick();
        if let Some(menu) = self.menu.take() {
            self.menu = menu.tick(self);
            return;
        }

        if dead {
            self.dead_time += 1;
            if self.dead_time > 60 {
                self.menu = Some(Menu::dead());
            }
        } else if self.pending_level_change != 0 {
            let dir = std::mem::take(&mut self.pending_level_change);
            self.menu = Some(Menu::LevelTransition { dir, time: 0 });
        }
        if self.won_timer > 0 {
            self.won_timer -= 1;
            if self.won_timer == 0 {
                self.menu = Some(Menu::won());
            }
        }
        self.levels[self.current_level].tick(&self.input);
        self.tile_ticks += 1;
        self.handle_events();
    }

    fn handle_events(&mut self) {
        for event in std::mem::take(&mut self.level_mut().events) {
            match event {
                Event::Sound(sound) => self.sounds.push(sound),
                Event::OpenInventory => self.menu = Some(Menu::Inventory { selected: 0 }),
                Event::OpenCrafting(station) => {
                    self.menu = Some(Menu::crafting(station, &self.player().inventory))
                }
                Event::OpenChest(chest) => self.menu = Some(Menu::chest(chest)),
                Event::ChangeLevel(dir) => self.pending_level_change = dir,
                Event::Won => {
                    self.won_timer = 60 * 3;
                    self.has_won = true;
                }
            }
        }
    }

    pub fn change_level(&mut self, dir: i32) {
        let Some(mut player) = self.level_mut().remove_player() else { return };
        self.current_level = (self.current_level as i32 + dir) as usize;
        player.x = (player.x >> 4) * 16 + 8;
        player.y = (player.y >> 4) * 16 + 8;
        self.level_mut().add(player);
    }

    /// Draws a frame of `WIDTH` x `HEIGHT` pixels, as 0RGB.
    pub fn render(&self, focused: bool, frame: &mut [u32]) {
        let level = &self.levels[self.current_level];
        let screen = &mut *self.screen.borrow_mut();
        let player = level.entity(level.player.expect("the player is in the current level"));

        let xs = (player.x - screen.w / 2).max(16).min(level.w * 16 - screen.w - 16);
        let ys = (player.y - (screen.h - 8) / 2).max(16).min(level.h * 16 - screen.h - 16);

        if self.current_level > SURFACE {
            for y in 0..14 {
                for x in 0..24 {
                    let xx = x * 8 - ((xs / 4) & 7);
                    let yy = y * 8 - ((ys / 4) & 7);
                    screen.render(xx, yy, 0, color(20, 20, 121, 121), 0);
                }
            }
        }
        level.render_background(screen, xs, ys, self.tile_ticks);
        level.render_sprites(screen, xs, ys);
        if self.current_level < SURFACE {
            let light = &mut *self.light_screen.borrow_mut();
            light.clear(0);
            level.render_light(light, xs, ys);
            screen.overlay(light, xs, ys);
        }

        self.render_gui(screen);
        if !focused {
            self.render_focus_nagger(screen);
        }

        for (out, &pixel) in frame.iter_mut().zip(&screen.pixels) {
            *out = self.palette[pixel as usize];
        }
    }

    fn render_gui(&self, screen: &mut Screen) {
        const HEART: i32 = 12 * 32;
        const BOLT: i32 = 1 + 12 * 32;
        let top = screen.h - 16;
        for y in 0..2 {
            for x in 0..20 {
                screen.render(x * 8, top + y * 8, HEART, color(0, 0, 0, 0), 0);
            }
        }

        let health = self.player_mob().health;
        let player = self.player();
        let delay = player.stamina_recharge_delay;
        for i in 0..10 {
            let heart = if i < health { color(0, 200, 500, 533) } else { color(0, 100, 0, 0) };
            screen.render(i * 8, top, HEART, heart, 0);

            let bolt = if delay > 0 && delay / 4 % 2 == 0 {
                color(0, 555, 0, 0)
            } else if delay == 0 && i < player.stamina {
                color(0, 220, 550, 553)
            } else {
                color(0, 110, 0, 0)
            };
            screen.render(i * 8, top + 8, BOLT, bolt, 0);
        }
        if let Some(item) = &player.active_item {
            item.render_inventory(screen, 10 * 8, top);
        }
        if let Some(menu) = &self.menu {
            menu.render(screen, self);
        }
    }

    fn render_focus_nagger(&self, screen: &mut Screen) {
        let msg = "Click to focus!";
        let w = msg.len() as i32;
        let x = (screen.w - w * 8) / 2;
        let y = (screen.h - 8) / 2;
        screen.border(x - 8, y - 8, w + 1, 2);
        let col = if self.tick_count / 20 % 2 == 0 { 333 } else { 555 };
        screen.text(msg, x, y, color(5, col, col, col));
    }
}

fn create_world(rng: &SharedRandom) -> Vec<Level> {
    // Dug from top to bottom, so that each level finds the stairs above it.
    let mut levels: Vec<Level> = vec![];
    for depth in [1, 0, -1, -2, -3] {
        levels.push(Level::new(rng.clone(), LEVEL_SIZE, LEVEL_SIZE, depth, levels.last()));
    }
    levels.reverse();

    let mut player = Player::entity();
    (player.x, player.y) = levels[SURFACE].find_player_start();
    levels[SURFACE].add(player);

    for level in &mut levels {
        level.try_spawn(5000);
    }
    levels
}
