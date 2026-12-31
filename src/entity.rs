use crate::gfx::{color, text, Screen, MIRROR_X, MIRROR_Y};
use crate::item::{Inventory, Item, Resource};
use crate::level::{Event, Level};
use crate::player::Player;
use crate::rng::Random;
use crate::sound::Sound;
use crate::tile::Tile;

/// Directions, as stored in `Mob::dir`. `dir ^ 1` is the opposite one.
pub const DOWN: i32 = 0;
pub const UP: i32 = 1;
pub const LEFT: i32 = 2;
pub const RIGHT: i32 = 3;

#[derive(Debug)]
pub struct Entity {
    pub x: i32,
    pub y: i32,
    /// Half size of the bounding box.
    pub xr: i32,
    pub yr: i32,
    /// Set when the entity must leave the level at the end of its tick.
    pub removed: bool,
    pub kind: Kind,
}

#[derive(Debug)]
pub enum Kind {
    Mob(Mob),
    Furniture(Furniture),
    Item(ItemEntity),
    Spark(Spark),
    Smash { time: i32 },
    Text(TextParticle),
}

#[derive(Debug)]
pub struct Mob {
    pub walk_dist: i32,
    pub dir: i32,
    pub hurt_time: i32,
    pub x_knockback: i32,
    pub y_knockback: i32,
    pub max_health: i32,
    pub health: i32,
    pub swim_timer: i32,
    pub tick_time: i32,
    pub kind: MobKind,
}

#[derive(Debug)]
pub enum MobKind {
    Player(Box<Player>),
    Slime { lvl: i32, xa: i32, ya: i32, jump_time: i32 },
    Zombie { lvl: i32, xa: i32, ya: i32, random_walk_time: i32 },
    AirWizard(AirWizard),
}

#[derive(Clone, Default, Debug)]
pub struct AirWizard {
    xa: i32,
    ya: i32,
    random_walk_time: i32,
    attack_delay: i32,
    attack_time: i32,
    attack_type: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FurnitureKind {
    Anvil,
    Chest,
    Oven,
    Furnace,
    Workbench,
    Lantern,
}

impl FurnitureKind {
    pub fn name(self) -> &'static str {
        match self {
            FurnitureKind::Anvil => "Anvil",
            FurnitureKind::Chest => "Chest",
            FurnitureKind::Oven => "Oven",
            FurnitureKind::Furnace => "Furnace",
            FurnitureKind::Workbench => "Workbench",
            FurnitureKind::Lantern => "Lantern",
        }
    }

    pub fn sprite(self) -> i32 {
        self as i32
    }

    pub fn color(self) -> u32 {
        match self {
            FurnitureKind::Anvil => color(-1, 0, 111, 222),
            FurnitureKind::Chest => color(-1, 110, 331, 552),
            FurnitureKind::Oven => color(-1, 0, 332, 442),
            FurnitureKind::Furnace => color(-1, 0, 222, 333),
            FurnitureKind::Workbench => color(-1, 100, 321, 431),
            FurnitureKind::Lantern => color(-1, 0, 111, 555),
        }
    }

    pub fn light_radius(self) -> i32 {
        if self == FurnitureKind::Lantern { 8 } else { 0 }
    }

    pub fn render(self, screen: &mut Screen, x: i32, y: i32) {
        screen.render_16(x - 8, y - 12, self.sprite() * 2 + 8 * 32, self.color());
    }
}

#[derive(Clone, Debug)]
pub struct Furniture {
    pub kind: FurnitureKind,
    /// Contents; only chests use it.
    pub inventory: Inventory,
    push_time: i32,
    push_dir: Option<i32>,
    /// The player lifted it with the power glove during this tick.
    pub taken: bool,
}

impl Furniture {
    pub fn new(kind: FurnitureKind) -> Self {
        Furniture { kind, inventory: Inventory::default(), push_time: 0, push_dir: None, taken: false }
    }
}

/// Position and speed of something that bounces on the ground.
#[derive(Debug)]
struct Bounce {
    xa: f64,
    ya: f64,
    za: f64,
    xx: f64,
    yy: f64,
    zz: f64,
}

impl Bounce {
    fn new(rng: &Random, x: i32, y: i32, lift: f64) -> Self {
        Bounce {
            xa: rng.gaussian() * 0.3,
            ya: rng.gaussian() * 0.2,
            za: rng.float() as f64 * 0.7 + lift,
            xx: x as f64,
            yy: y as f64,
            zz: 2.0,
        }
    }

    fn tick(&mut self) {
        self.xx += self.xa;
        self.yy += self.ya;
        self.zz += self.za;
        if self.zz < 0.0 {
            self.zz = 0.0;
            self.za *= -0.5;
            self.xa *= 0.6;
            self.ya *= 0.6;
        }
        self.za -= 0.15;
    }
}

#[derive(Debug)]
pub struct ItemEntity {
    pub resource: Resource,
    life_time: i32,
    time: i32,
    motion: Bounce,
}

#[derive(Debug)]
pub struct Spark {
    life_time: i32,
    time: i32,
    xa: f64,
    ya: f64,
    xx: f64,
    yy: f64,
}

#[derive(Debug)]
pub struct TextParticle {
    msg: String,
    col: u32,
    time: i32,
    motion: Bounce,
}

impl Kind {
    pub fn at(self, x: i32, y: i32) -> Entity {
        let (xr, yr) = match &self {
            Kind::Mob(_) => (4, 3),
            Kind::Furniture(f) if f.kind == FurnitureKind::Chest => (3, 3),
            Kind::Furniture(_) => (3, 2),
            Kind::Item(_) => (3, 3),
            Kind::Spark(_) => (0, 0),
            Kind::Smash { .. } | Kind::Text(_) => (6, 6),
        };
        Entity { x, y, xr, yr, removed: false, kind: self }
    }

    pub fn is_player(&self) -> bool {
        matches!(self, Kind::Mob(m) if matches!(m.kind, MobKind::Player(_)))
    }

    /// Whether mobs stand in its way.
    fn is_blockable(&self) -> bool {
        !matches!(self, Kind::Item(_) | Kind::Spark(_))
    }
}

impl Mob {
    pub fn new(kind: MobKind, health: i32) -> Self {
        Mob {
            walk_dist: 0,
            dir: DOWN,
            hurt_time: 0,
            x_knockback: 0,
            y_knockback: 0,
            max_health: health,
            health,
            swim_timer: 0,
            tick_time: 0,
            kind,
        }
    }

    /// Registers a blow: lost health, knockback and a short invulnerability.
    pub fn take_damage(&mut self, damage: i32, attack_dir: i32) {
        self.health -= damage;
        match attack_dir {
            DOWN => self.y_knockback = 6,
            UP => self.y_knockback = -6,
            LEFT => self.x_knockback = -6,
            RIGHT => self.x_knockback = 6,
            _ => {}
        }
        self.hurt_time = 10;
    }

    /// Column of the walking sprite, and mirroring of its two halves.
    pub fn walk_sprite(&self) -> (i32, u8, u8) {
        let step = ((self.walk_dist >> 3) & 1) as u8;
        match self.dir {
            DOWN => (0, step, step),
            UP => (2, step, step),
            dir => {
                let flip1 = if dir == LEFT { MIRROR_X } else { 0 };
                (4 + step as i32 * 2, flip1, ((self.walk_dist >> 4) & 1) as u8)
            }
        }
    }
}

/// Draws a 16x8 strip of two sprites, mirrored as a whole if `flip` is 1.
pub fn render_half(screen: &mut Screen, x: i32, y: i32, tile: i32, col: u32, flip: u8) {
    let f = flip as i32 * 8;
    screen.render(x + f, y, tile, col, flip);
    screen.render(x + 8 - f, y, tile + 1, col, flip);
}

impl Entity {
    /// A slime or a zombie, placed later by `Level::try_spawn`.
    pub fn monster(slime: bool, lvl: i32) -> Self {
        let mob = if slime {
            Mob::new(MobKind::Slime { lvl, xa: 0, ya: 0, jump_time: 0 }, lvl * lvl * 5)
        } else {
            Mob::new(MobKind::Zombie { lvl, xa: 0, ya: 0, random_walk_time: 0 }, lvl * lvl * 10)
        };
        Kind::Mob(mob).at(0, 0)
    }

    pub fn air_wizard(x: i32, y: i32) -> Self {
        Kind::Mob(Mob::new(MobKind::AirWizard(AirWizard::default()), 2000)).at(x, y)
    }

    pub fn item(rng: &Random, resource: Resource, x: i32, y: i32) -> Self {
        let motion = Bounce::new(rng, x, y, 1.0);
        let life_time = 60 * 10 + rng.int(60);
        Kind::Item(ItemEntity { resource, life_time, time: 0, motion }).at(x, y)
    }

    pub fn text(rng: &Random, msg: String, x: i32, y: i32, col: u32) -> Self {
        let motion = Bounce::new(rng, x, y, 2.0);
        Kind::Text(TextParticle { msg, col, time: 0, motion }).at(x, y)
    }

    fn spark(rng: &Random, x: i32, y: i32, xa: f64, ya: f64) -> Self {
        let life_time = 60 * 10 + rng.int(30);
        Kind::Spark(Spark { life_time, time: 0, xa, ya, xx: x as f64, yy: y as f64 }).at(x, y)
    }

    pub fn intersects(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        self.x + self.xr >= x0
            && self.y + self.yr >= y0
            && self.x - self.xr <= x1
            && self.y - self.yr <= y1
    }

    /// Whether it stops `other` from walking through.
    fn blocks(&self, other: &Entity) -> bool {
        match self.kind {
            Kind::Mob(_) => other.kind.is_blockable(),
            Kind::Furniture(_) => true,
            _ => false,
        }
    }

    pub fn light_radius(&self) -> i32 {
        match &self.kind {
            Kind::Furniture(f) => f.kind.light_radius(),
            Kind::Mob(Mob { kind: MobKind::Player(p), .. }) => match &p.active_item {
                Some(Item::Furniture(f)) => f.kind.light_radius().max(2),
                _ => 2,
            },
            _ => 0,
        }
    }

    pub fn render(&self, screen: &mut Screen, level: &Level) {
        let (x, y) = (self.x, self.y);
        // Things about to vanish blink.
        let blinking = |time: i32, life: i32| time >= life - 6 * 20 && time / 6 % 2 == 0;
        match &self.kind {
            Kind::Mob(mob) => render_mob(screen, level, mob, x, y),
            Kind::Furniture(f) => f.kind.render(screen, x, y),
            Kind::Item(item) => {
                if !blinking(item.time, item.life_time) {
                    let r = item.resource;
                    screen.render(x - 4, y - 4, r.sprite(), text(0), 0);
                    screen.render(x - 4, y - 4 - item.motion.zz as i32, r.sprite(), r.color(), 0);
                }
            }
            Kind::Spark(spark) => {
                if !blinking(spark.time, spark.life_time) {
                    let sprite = 8 + 13 * 32;
                    screen.render(x - 4, y - 6, sprite, text(555), level.rng.int(4) as u8);
                    screen.render(x - 4, y - 2, sprite, text(0), level.rng.int(4) as u8);
                }
            }
            Kind::Smash { .. } => {
                let sprite = 5 + 12 * 32;
                screen.render(x - 8, y - 8, sprite, text(555), MIRROR_Y);
                screen.render(x, y - 8, sprite, text(555), MIRROR_X | MIRROR_Y);
                screen.render(x - 8, y, sprite, text(555), 0);
                screen.render(x, y, sprite, text(555), MIRROR_X);
            }
            Kind::Text(p) => {
                let x = x - p.msg.len() as i32 * 4;
                let y = y - p.motion.zz as i32;
                screen.text(&p.msg, x + 1, y + 1, text(0));
                screen.text(&p.msg, x, y, p.col);
            }
        }
    }
}

fn render_mob(screen: &mut Screen, level: &Level, mob: &Mob, x: i32, y: i32) {
    let xo = x - 8;
    let yo = y - 11;
    let hurt = mob.hurt_time > 0;
    let (xt, flip1, flip2) = mob.walk_sprite();
    let mut walker = |sprite: i32, col1: u32, col2: u32| {
        render_half(screen, xo, yo, sprite + xt, col1, flip1);
        render_half(screen, xo, yo + 8, sprite + xt + 32, col2, flip2);
    };

    match &mob.kind {
        MobKind::Player(player) => player.render(screen, level, mob, x, y),
        MobKind::Slime { lvl, jump_time, .. } => {
            let col = match lvl {
                _ if hurt => text(555),
                2 => color(-1, 100, 522, 555),
                3 => color(-1, 111, 444, 555),
                4 => color(-1, 0, 111, 224),
                _ => color(-1, 10, 252, 555),
            };
            if *jump_time > 0 {
                screen.render_16(xo, yo - 4, 2 + 18 * 32, col);
            } else {
                screen.render_16(xo, yo, 18 * 32, col);
            }
        }
        MobKind::Zombie { lvl, .. } => {
            // 40 and 16 were written 050 and 020 in the original, in octal.
            let col = match lvl {
                _ if hurt => text(555),
                2 => color(-1, 100, 522, 40),
                3 => color(-1, 111, 444, 40),
                4 => color(-1, 0, 111, 16),
                _ => color(-1, 10, 252, 40),
            };
            walker(14 * 32, col, col);
        }
        MobKind::AirWizard(_) => {
            let flash = match mob.health {
                ..=199 => mob.tick_time / 3 % 2 == 0,
                200..=999 => mob.tick_time / 5 % 4 == 0,
                _ => false,
            };
            let (col1, col2) = if hurt {
                (text(555), text(555))
            } else if flash {
                (color(-1, 500, 100, 555), color(-1, 500, 100, 532))
            } else {
                (color(-1, 100, 500, 555), color(-1, 100, 500, 532))
            };
            walker(8 + 14 * 32, col1, col2);
        }
    }
}

// ---- Behaviour. Entities act on each other through the level. ----

impl Level {
    /// Advances anything but the player, who also needs the input.
    pub fn tick_entity(&mut self, id: usize) {
        match &self.entity(id).kind {
            Kind::Mob(mob) => match mob.kind {
                MobKind::Player(_) => unreachable!("the player has their own tick"),
                MobKind::Slime { .. } => self.tick_slime(id),
                MobKind::Zombie { .. } => self.tick_zombie(id),
                MobKind::AirWizard(_) => self.tick_air_wizard(id),
            },
            Kind::Furniture(_) => self.tick_furniture(id),
            Kind::Item(_) => self.tick_item(id),
            Kind::Spark(_) => self.tick_spark(id),
            Kind::Smash { .. } | Kind::Text(_) => {
                let e = self.entity_mut(id);
                match &mut e.kind {
                    Kind::Smash { time } => {
                        *time += 1;
                        e.removed |= *time > 10;
                    }
                    Kind::Text(p) => {
                        p.time += 1;
                        e.removed |= p.time > 60;
                        p.motion.tick();
                        e.x = p.motion.xx as i32;
                        e.y = p.motion.yy as i32;
                    }
                    _ => {}
                }
            }
        }
    }

    pub fn tick_mob(&mut self, id: usize) {
        self.mob_mut(id).tick_time += 1;
        if self.tile_under(id) == Tile::Lava {
            let dir = self.mob(id).dir ^ 1;
            self.hurt(id, 4, dir);
        }
        if self.mob(id).health <= 0 {
            self.die(id);
        }
        let mob = self.mob_mut(id);
        if mob.hurt_time > 0 {
            mob.hurt_time -= 1;
        }
    }

    fn die(&mut self, id: usize) {
        let e = self.entity_mut(id);
        e.removed = true;
        let (x, y) = (e.x, e.y);
        let (drop, score) = match self.mob(id).kind {
            MobKind::Player(_) => {
                self.play(Sound::PlayerDeath);
                return;
            }
            MobKind::Slime { lvl, .. } => (Resource::Slime, 25 * lvl),
            MobKind::Zombie { lvl, .. } => (Resource::Cloth, 50 * lvl),
            MobKind::AirWizard(_) => {
                self.win();
                self.play(Sound::BossDeath);
                return;
            }
        };
        for _ in 0..self.rng.int(2) + 1 {
            let x = x + self.rng.int(11) - 5;
            let y = y + self.rng.int(11) - 5;
            let item = Entity::item(&self.rng, drop, x, y);
            self.add(item);
        }
        if let Some(player) = self.player {
            self.player_mut(player).score += score;
        }
    }

    /// Vector from an entity to the player.
    fn to_player(&self, id: usize) -> Option<(i32, i32)> {
        let player = self.entity(self.player?);
        let e = self.entity(id);
        Some((player.x - e.x, player.y - e.y))
    }

    fn tick_slime(&mut self, id: usize) {
        self.tick_mob(id);
        let MobKind::Slime { mut xa, mut ya, mut jump_time, lvl } = self.mob(id).kind else { return };
        if (!self.move_mob(id, xa, ya) || self.rng.one_in(40)) && jump_time <= -10 {
            xa = self.rng.int(3) - 1;
            ya = self.rng.int(3) - 1;
            if let Some((xd, yd)) = self.to_player(id) {
                if xd * xd + yd * yd < 50 * 50 {
                    if xd != 0 {
                        xa = xd.signum();
                    }
                    if yd != 0 {
                        ya = yd.signum();
                    }
                }
            }
            if xa != 0 || ya != 0 {
                jump_time = 10;
            }
        }
        jump_time -= 1;
        if jump_time == 0 {
            (xa, ya) = (0, 0);
        }
        self.mob_mut(id).kind = MobKind::Slime { lvl, xa, ya, jump_time };
    }

    fn tick_zombie(&mut self, id: usize) {
        self.tick_mob(id);
        let MobKind::Zombie { mut xa, mut ya, mut random_walk_time, lvl } = self.mob(id).kind else {
            return;
        };
        if random_walk_time == 0 {
            if let Some((xd, yd)) = self.to_player(id) {
                if xd * xd + yd * yd < 50 * 50 {
                    (xa, ya) = (xd.signum(), yd.signum());
                }
            }
        }
        let speed = self.mob(id).tick_time & 1;
        if !self.move_mob(id, xa * speed, ya * speed) || self.rng.one_in(200) {
            random_walk_time = 60;
            xa = (self.rng.int(3) - 1) * self.rng.int(2);
            ya = (self.rng.int(3) - 1) * self.rng.int(2);
        }
        if random_walk_time > 0 {
            random_walk_time -= 1;
        }
        self.mob_mut(id).kind = MobKind::Zombie { lvl, xa, ya, random_walk_time };
    }

    fn wizard_mut(&mut self, id: usize) -> &mut AirWizard {
        match &mut self.mob_mut(id).kind {
            MobKind::AirWizard(w) => w,
            _ => unreachable!("not an air wizard"),
        }
    }

    fn tick_air_wizard(&mut self, id: usize) {
        self.tick_mob(id);
        let mut w = self.wizard_mut(id).clone();

        // Spins on the spot before attacking.
        if w.attack_delay > 0 {
            let dir = (w.attack_delay - 45) / 4 % 4;
            let dir = if w.attack_delay < 45 { DOWN } else { dir * 2 % 4 + dir / 2 };
            w.attack_delay -= 1;
            let mob = self.mob_mut(id);
            mob.dir = dir;
            if w.attack_delay == 0 {
                w.attack_type = match mob.health {
                    ..=199 => 2,
                    200..=999 => 1,
                    _ => 0,
                };
                w.attack_time = 60 * 2;
            }
            *self.wizard_mut(id) = w;
            return;
        }

        if w.attack_time > 0 {
            w.attack_time -= 1;
            let dir = w.attack_time as f64 * 0.25 * (w.attack_time % 2 * 2 - 1) as f64;
            let speed = 0.7 + w.attack_type as f64 * 0.2;
            let (x, y) = (self.entity(id).x, self.entity(id).y);
            let spark = Entity::spark(&self.rng, x, y, dir.cos() * speed, dir.sin() * speed);
            self.add(spark);
            *self.wizard_mut(id) = w;
            return;
        }

        if w.random_walk_time == 0 {
            if let Some((xd, yd)) = self.to_player(id) {
                let dist = xd * xd + yd * yd;
                if dist < 32 * 32 {
                    (w.xa, w.ya) = (-xd.signum(), -yd.signum());
                } else if dist > 80 * 80 {
                    (w.xa, w.ya) = (xd.signum(), yd.signum());
                }
            }
        }

        let speed = if self.mob(id).tick_time % 4 == 0 { 0 } else { 1 };
        if !self.move_mob(id, w.xa * speed, w.ya * speed) || self.rng.one_in(100) {
            w.random_walk_time = 30;
            w.xa = self.rng.int(3) - 1;
            w.ya = self.rng.int(3) - 1;
        }
        if w.random_walk_time > 0 {
            w.random_walk_time -= 1;
            if w.random_walk_time == 0 {
                if let Some((xd, yd)) = self.to_player(id) {
                    if self.rng.one_in(4) && xd * xd + yd * yd < 50 * 50 {
                        w.attack_delay = 60 * 2;
                    }
                }
            }
        }
        // Bumping into something may have hurt the wizard, and angered it.
        w.attack_delay = w.attack_delay.max(self.wizard_mut(id).attack_delay);
        *self.wizard_mut(id) = w;
    }

    fn furniture_mut(&mut self, id: usize) -> &mut Furniture {
        match &mut self.entity_mut(id).kind {
            Kind::Furniture(f) => f,
            _ => unreachable!("not a piece of furniture"),
        }
    }

    fn tick_furniture(&mut self, id: usize) {
        if std::mem::take(&mut self.furniture_mut(id).taken) {
            if let Some(player) = self.player {
                if matches!(self.player_mut(player).active_item, Some(Item::PowerGlove)) {
                    self.entity_mut(id).removed = true;
                    let mut lifted = self.furniture_mut(id).clone();
                    lifted.push_dir = None;
                    lifted.push_time = (lifted.push_time - 1).max(0);
                    let p = self.player_mut(player);
                    p.inventory.insert(0, Item::PowerGlove);
                    p.active_item = Some(Item::Furniture(lifted));
                    // The player may lift a chest and open it in one tick.
                    for event in &mut self.events {
                        if *event == Event::OpenChest(Some(id)) {
                            *event = Event::OpenChest(None);
                        }
                    }
                }
            }
        }
        match self.furniture_mut(id).push_dir.take() {
            Some(DOWN) => self.move_entity(id, 0, 1),
            Some(UP) => self.move_entity(id, 0, -1),
            Some(LEFT) => self.move_entity(id, -1, 0),
            Some(RIGHT) => self.move_entity(id, 1, 0),
            _ => true,
        };
        let f = self.furniture_mut(id);
        if f.push_time > 0 {
            f.push_time -= 1;
        }
    }

    fn item_mut(&mut self, id: usize) -> &mut ItemEntity {
        match &mut self.entity_mut(id).kind {
            Kind::Item(i) => i,
            _ => unreachable!("not an item"),
        }
    }

    fn tick_item(&mut self, id: usize) {
        let (ox, oy) = (self.entity(id).x, self.entity(id).y);
        let item = self.item_mut(id);
        item.time += 1;
        if item.time >= item.life_time {
            self.entity_mut(id).removed = true;
            return;
        }
        item.motion.tick();
        let dx = item.motion.xx as i32 - ox;
        let dy = item.motion.yy as i32 - oy;
        self.move_entity(id, dx, dy);
        // If something stopped it, do not let the exact position drift away.
        let (x, y) = (self.entity(id).x, self.entity(id).y);
        let motion = &mut self.item_mut(id).motion;
        motion.xx += (x - ox - dx) as f64;
        motion.yy += (y - oy - dy) as f64;
    }

    fn tick_spark(&mut self, id: usize) {
        let e = self.entity_mut(id);
        let Kind::Spark(spark) = &mut e.kind else { return };
        spark.time += 1;
        if spark.time >= spark.life_time {
            e.removed = true;
            return;
        }
        spark.xx += spark.xa;
        spark.yy += spark.ya;
        e.x = spark.xx as i32;
        e.y = spark.yy as i32;
        let (x, y) = (e.x, e.y);
        for hit in self.entities_in(x, y, x, y) {
            if let Kind::Mob(mob) = &self.entity(hit).kind {
                if !matches!(mob.kind, MobKind::AirWizard(_)) {
                    let dir = mob.dir ^ 1;
                    self.hurt(hit, 1, dir);
                }
            }
        }
    }

    // ---- Movement ----

    pub fn is_swimming(&self, id: usize) -> bool {
        self.tile_under(id).is_liquid()
    }

    /// Moves a mob, which may be slowed by water or knocked back. Returns
    /// false if it is stuck.
    pub fn move_mob(&mut self, id: usize, xa: i32, ya: i32) -> bool {
        if self.is_swimming(id) {
            let mob = self.mob_mut(id);
            mob.swim_timer += 1;
            if mob.swim_timer % 2 == 1 {
                return true;
            }
        }
        let xk = self.mob(id).x_knockback;
        if xk != 0 {
            self.move_axis(id, xk.signum(), 0);
            self.mob_mut(id).x_knockback -= xk.signum();
        }
        let yk = self.mob(id).y_knockback;
        if yk != 0 {
            self.move_axis(id, 0, yk.signum());
            self.mob_mut(id).y_knockback -= yk.signum();
        }
        let mob = self.mob_mut(id);
        if mob.hurt_time > 0 {
            return true;
        }
        if xa != 0 || ya != 0 {
            mob.walk_dist += 1;
            mob.dir = match (xa, ya) {
                (_, ..=-1) => UP,
                (_, 1..) => DOWN,
                (..=-1, _) => LEFT,
                _ => RIGHT,
            };
        }
        self.move_entity(id, xa, ya)
    }

    /// Moves along each axis in turn. Returns false if both are blocked.
    pub fn move_entity(&mut self, id: usize, xa: i32, ya: i32) -> bool {
        if xa == 0 && ya == 0 {
            return true;
        }
        let moved_x = xa != 0 && self.move_axis(id, xa, 0);
        let moved_y = ya != 0 && self.move_axis(id, 0, ya);
        if moved_x || moved_y {
            let (xt, yt) = (self.entity(id).x >> 4, self.entity(id).y >> 4);
            self.tile(xt, yt).stepped_on(self, xt, yt, id);
        }
        moved_x || moved_y
    }

    fn move_axis(&mut self, id: usize, xa: i32, ya: i32) -> bool {
        debug_assert!(xa == 0 || ya == 0);
        let &Entity { x, y, xr, yr, .. } = self.entity(id);

        for yt in (y + ya - yr) >> 4..=(y + ya + yr) >> 4 {
            for xt in (x + xa - xr) >> 4..=(x + xa + xr) >> 4 {
                let already_there = ((x - xr) >> 4..=(x + xr) >> 4).contains(&xt)
                    && ((y - yr) >> 4..=(y + yr) >> 4).contains(&yt);
                if already_there {
                    continue;
                }
                self.tile(xt, yt).bumped_into(self, id);
                if !self.tile(xt, yt).may_pass(&self.entity(id).kind) {
                    return false;
                }
            }
        }

        let was_inside = self.entities_in(x - xr, y - yr, x + xr, y + yr);
        let is_inside = self.entities_in(x + xa - xr, y + ya - yr, x + xa + xr, y + ya + yr);
        for &other in &is_inside {
            if other != id {
                self.touch(other, id);
            }
        }
        for other in is_inside {
            if other != id
                && !was_inside.contains(&other)
                && self.entity(other).blocks(self.entity(id))
            {
                return false;
            }
        }

        let e = self.entity_mut(id);
        e.x += xa;
        e.y += ya;
        true
    }

    /// `by` moves against `id`.
    fn touch(&mut self, id: usize, by: usize) {
        let by_player = self.entity(by).kind.is_player();
        match &self.entity(id).kind {
            Kind::Mob(mob) => {
                let dir = mob.dir;
                let damage = match mob.kind {
                    // Whatever touches the player reacts as if they had moved.
                    MobKind::Player(_) if by_player => return,
                    MobKind::Player(_) => return self.touch(by, id),
                    MobKind::Slime { lvl, .. } => lvl,
                    MobKind::Zombie { lvl, .. } => lvl + 1,
                    MobKind::AirWizard(_) => 3,
                };
                if by_player {
                    self.hurt(by, damage, dir);
                }
            }
            Kind::Furniture(f) => {
                if by_player && f.push_time == 0 {
                    let dir = self.mob(by).dir;
                    let f = self.furniture_mut(id);
                    f.push_dir = Some(dir);
                    f.push_time = 10;
                }
            }
            Kind::Item(item) if by_player && item.time > 30 => {
                let resource = item.resource;
                self.entity_mut(id).removed = true;
                self.play(Sound::Pickup);
                let player = self.player_mut(by);
                player.score += 1;
                player.inventory.push(Item::Resource(resource, 1));
            }
            _ => {}
        }
    }

    // ---- Health ----

    /// Hurts an entity; does nothing unless it is a mob.
    pub fn hurt(&mut self, id: usize, damage: i32, attack_dir: i32) {
        let Entity { x, y, kind: Kind::Mob(mob), .. } = self.entity(id) else { return };
        let (x, y, protected) = (*x, *y, mob.hurt_time > 0);

        if let MobKind::Player(player) = &mob.kind {
            if protected || player.invulnerable_time > 0 {
                return;
            }
            self.play(Sound::PlayerHurt);
            self.add_text(damage.to_string(), x, y, text(504));
            self.mob_mut(id).take_damage(damage, attack_dir);
            self.player_mut(id).invulnerable_time = 30;
            return;
        }

        if !protected {
            if self.to_player(id).is_some_and(|(xd, yd)| xd * xd + yd * yd < 80 * 80) {
                self.play(Sound::MonsterHurt);
            }
            self.add_text(damage.to_string(), x, y, text(500));
            self.mob_mut(id).take_damage(damage, attack_dir);
        }
        if let MobKind::AirWizard(w) = &mut self.mob_mut(id).kind {
            if w.attack_delay == 0 && w.attack_time == 0 {
                w.attack_delay = 60 * 2;
            }
        }
    }

    pub fn hurt_by_tile(&mut self, id: usize, damage: i32) {
        if let Kind::Mob(mob) = &self.entity(id).kind {
            let dir = mob.dir ^ 1;
            self.hurt(id, damage, dir);
        }
    }

    pub fn heal(&mut self, id: usize, heal: i32) {
        if self.mob(id).hurt_time > 0 {
            return;
        }
        let (x, y) = (self.entity(id).x, self.entity(id).y);
        self.add_text(heal.to_string(), x, y, text(50));
        let mob = self.mob_mut(id);
        mob.health = (mob.health + heal).min(mob.max_health);
    }
}
