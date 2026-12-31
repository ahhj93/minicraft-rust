use crate::entity::{Entity, FurnitureKind, Kind, Mob, MobKind};
use crate::gfx::{text, Screen};
use crate::input::Input;
use crate::item::Resource;
use crate::levelgen::Map;
use crate::player::Player;
use crate::rng::SharedRandom;
use crate::sound::Sound;
use crate::tile::Tile;

/// Something that happened in a level and concerns the rest of the game.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Sound(Sound),
    OpenInventory,
    OpenCrafting(FurnitureKind),
    /// The id of the chest, or none if the player is carrying it.
    OpenChest(Option<usize>),
    ChangeLevel(i32),
    Won,
}

pub struct Level {
    pub w: i32,
    pub h: i32,
    tiles: Vec<Tile>,
    data: Vec<u8>,
    pub grass_color: i32,
    pub dirt_color: i32,
    pub sand_color: i32,
    depth: i32,
    monster_density: i32,
    /// Entities by id. The slots of removed entities are reused.
    slots: Vec<Option<Entity>>,
    free: Vec<usize>,
    /// Ids in the order entities are updated.
    order: Vec<usize>,
    /// Ids of the entities standing on each tile.
    in_tiles: Vec<Vec<usize>>,
    /// The player stays reachable here after their death.
    pub player: Option<usize>,
    pub events: Vec<Event>,
    pub rng: SharedRandom,
}

impl Level {
    /// `depth` is 1 for the sky, 0 for the surface, negative underground.
    pub fn new(rng: SharedRandom, w: i32, h: i32, depth: i32, above: Option<&Level>) -> Self {
        let map = match depth {
            0 => Map::surface(&rng, w, h),
            ..0 => Map::underground(&rng, w, h, -depth),
            _ => Map::sky(&rng, w, h),
        };
        let mut level = Level {
            w,
            h,
            tiles: map.tiles,
            data: map.data,
            grass_color: 141,
            dirt_color: match depth {
                0 => 322,
                ..0 => 222,
                _ => 444,
            },
            sand_color: 550,
            depth,
            monster_density: if depth == 0 { 8 } else { 4 },
            slots: vec![],
            free: vec![],
            order: vec![],
            in_tiles: vec![vec![]; (w * h) as usize],
            player: None,
            events: vec![],
            rng,
        };
        if let Some(above) = above {
            level.connect_stairs(above);
        }
        if depth == 1 {
            // Two unused draws, to stay in step with the original generator.
            level.rng.int(64 * 16);
            level.rng.int(64 * 16);
            level.add(Entity::air_wizard(w * 8, h * 8));
        }
        level
    }

    /// Digs a way up wherever the level above has a way down.
    fn connect_stairs(&mut self, above: &Level) {
        // The stairs to the sky are walled in.
        let wall = if self.depth == 0 { Tile::HardRock } else { Tile::Dirt };
        for y in 0..self.h {
            for x in 0..self.w {
                if above.tile(x, y) == Tile::StairsDown {
                    for yy in y - 1..=y + 1 {
                        for xx in x - 1..=x + 1 {
                            self.set_tile(xx, yy, wall, 0);
                        }
                    }
                    self.set_tile(x, y, Tile::StairsUp, 0);
                }
            }
        }
    }

    // ---- Tiles ----

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (x + y * self.w) as usize)
    }

    pub fn tile(&self, x: i32, y: i32) -> Tile {
        self.index(x, y).map_or(Tile::Rock, |i| self.tiles[i])
    }

    pub fn set_tile(&mut self, x: i32, y: i32, tile: Tile, data: i32) {
        if let Some(i) = self.index(x, y) {
            self.tiles[i] = tile;
            self.data[i] = data as u8;
        }
    }

    /// Extra state of a tile: age, damage or variant.
    pub fn data(&self, x: i32, y: i32) -> i32 {
        self.index(x, y).map_or(0, |i| self.data[i] as i32)
    }

    pub fn set_data(&mut self, x: i32, y: i32, data: i32) {
        if let Some(i) = self.index(x, y) {
            self.data[i] = data as u8;
        }
    }

    pub fn tile_under(&self, id: usize) -> Tile {
        let e = self.entity(id);
        self.tile(e.x >> 4, e.y >> 4)
    }

    // ---- Entities ----

    pub fn entity(&self, id: usize) -> &Entity {
        self.slots[id].as_ref().expect("entity id is live")
    }

    pub fn entity_mut(&mut self, id: usize) -> &mut Entity {
        self.slots[id].as_mut().expect("entity id is live")
    }

    /// The mob behind an id known to be one.
    pub fn mob(&self, id: usize) -> &Mob {
        match &self.entity(id).kind {
            Kind::Mob(mob) => mob,
            _ => unreachable!("not a mob"),
        }
    }

    pub fn mob_mut(&mut self, id: usize) -> &mut Mob {
        match &mut self.entity_mut(id).kind {
            Kind::Mob(mob) => mob,
            _ => unreachable!("not a mob"),
        }
    }

    pub fn player_ref(&self, id: usize) -> &Player {
        match &self.mob(id).kind {
            MobKind::Player(player) => player,
            _ => unreachable!("not the player"),
        }
    }

    pub fn player_mut(&mut self, id: usize) -> &mut Player {
        match &mut self.mob_mut(id).kind {
            MobKind::Player(player) => player,
            _ => unreachable!("not the player"),
        }
    }

    pub fn add(&mut self, mut entity: Entity) -> usize {
        entity.removed = false;
        let (xt, yt) = (entity.x >> 4, entity.y >> 4);
        let is_player = entity.kind.is_player();
        let id = match self.free.pop() {
            Some(id) => {
                self.slots[id] = Some(entity);
                id
            }
            None => {
                self.slots.push(Some(entity));
                self.slots.len() - 1
            }
        };
        if is_player {
            self.player = Some(id);
        }
        self.order.push(id);
        self.enter_tile(xt, yt, id);
        id
    }

    /// Takes the player out of the level, to move them to another one.
    pub fn remove_player(&mut self) -> Option<Entity> {
        let id = self.player.take()?;
        let entity = self.slots[id].take()?;
        self.free.push(id);
        self.order.retain(|&e| e != id);
        self.leave_tile(entity.x >> 4, entity.y >> 4, id);
        Some(entity)
    }

    fn enter_tile(&mut self, x: i32, y: i32, id: usize) {
        if let Some(i) = self.index(x, y) {
            self.in_tiles[i].push(id);
        }
    }

    fn leave_tile(&mut self, x: i32, y: i32, id: usize) {
        if let Some(i) = self.index(x, y) {
            self.in_tiles[i].retain(|&e| e != id);
        }
    }

    /// Ids of the entities touching a rectangle, bounds included.
    pub fn entities_in(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<usize> {
        let mut result = vec![];
        for y in (y0 >> 4) - 1..=(y1 >> 4) + 1 {
            for x in (x0 >> 4) - 1..=(x1 >> 4) + 1 {
                if let Some(i) = self.index(x, y) {
                    let here = self.in_tiles[i].iter().copied();
                    result.extend(here.filter(|&e| self.entity(e).intersects(x0, y0, x1, y1)));
                }
            }
        }
        result
    }

    pub fn play(&mut self, sound: Sound) {
        self.events.push(Event::Sound(sound));
    }

    pub fn add_text(&mut self, msg: String, x: i32, y: i32, col: u32) {
        let particle = Entity::text(&self.rng, msg, x, y, col);
        self.add(particle);
    }

    /// The visible and audible effect of a blow on a tile.
    pub fn add_hit_particles(&mut self, xt: i32, yt: i32, damage: i32) {
        let (x, y) = (xt * 16 + 8, yt * 16 + 8);
        self.play(Sound::MonsterHurt);
        self.add(Kind::Smash { time: 0 }.at(x, y));
        self.add_text(damage.to_string(), x, y, text(500));
    }

    pub fn drop_items(&mut self, resource: Resource, count: i32, xt: i32, yt: i32) {
        for _ in 0..count {
            let x = xt * 16 + self.rng.int(10) + 3;
            let y = yt * 16 + self.rng.int(10) + 3;
            let item = Entity::item(&self.rng, resource, x, y);
            self.add(item);
        }
    }

    // ---- Simulation ----

    pub fn try_spawn(&mut self, count: i32) {
        for _ in 0..count {
            let (min, max) = match self.depth {
                1.. => (4, 4),
                depth => (1, 1 - depth),
            };
            let lvl = self.rng.int(max - min + 1) + min;
            let slime = self.rng.one_in(2);
            let mut monster = Entity::monster(slime, lvl);
            // Two unused draws, to stay in step with the original generator.
            self.rng.int(64 * 16);
            self.rng.int(64 * 16);
            if let Some((x, y)) = self.find_spawn(&monster) {
                (monster.x, monster.y) = (x, y);
                self.add(monster);
            }
        }
    }

    /// Picks a random spot, rejected if occupied or too close to the player.
    fn find_spawn(&self, monster: &Entity) -> Option<(i32, i32)> {
        let xt = self.rng.int(self.w);
        let yt = self.rng.int(self.h);
        let (x, y) = (xt * 16 + 8, yt * 16 + 8);
        if let Some(player) = self.player {
            let xd = self.entity(player).x - x;
            let yd = self.entity(player).y - y;
            if xd * xd + yd * yd < 80 * 80 {
                return None;
            }
        }
        let r = self.monster_density * 16;
        let free = self.entities_in(x - r, y - r, x + r, y + r).is_empty();
        (free && self.tile(xt, yt).may_pass(&monster.kind)).then_some((x, y))
    }

    /// A random grass tile for the player to start on.
    pub fn find_player_start(&self) -> (i32, i32) {
        loop {
            let x = self.rng.int(self.w);
            let y = self.rng.int(self.h);
            if self.tile(x, y) == Tile::Grass {
                return (x * 16 + 8, y * 16 + 8);
            }
        }
    }

    pub fn tick(&mut self, input: &Input) {
        self.try_spawn(1);

        for _ in 0..self.w * self.h / 50 {
            let x = self.rng.int(self.w);
            let y = self.rng.int(self.w);
            self.tile(x, y).tick(self, x, y);
        }

        // Entities added along the way are updated in the same tick.
        let mut i = 0;
        while i < self.order.len() {
            let id = self.order[i];
            let (xto, yto) = (self.entity(id).x >> 4, self.entity(id).y >> 4);
            if self.entity(id).kind.is_player() {
                self.tick_player(id, input);
            } else {
                self.tick_entity(id);
            }
            let e = self.entity(id);
            let (xt, yt) = (e.x >> 4, e.y >> 4);
            if e.removed {
                self.order.remove(i);
                self.leave_tile(xto, yto, id);
                if self.player != Some(id) {
                    self.slots[id] = None;
                    self.free.push(id);
                }
            } else {
                if (xto, yto) != (xt, yt) {
                    self.leave_tile(xto, yto, id);
                    self.enter_tile(xt, yt, id);
                }
                i += 1;
            }
        }
    }

    // ---- Rendering ----

    /// Number of tiles to draw in each direction beyond the first.
    fn visible(screen: &Screen) -> (i32, i32) {
        ((screen.w + 15) >> 4, (screen.h + 15) >> 4)
    }

    pub fn render_background(&self, screen: &mut Screen, xs: i32, ys: i32, ticks: i32) {
        let (w, h) = Self::visible(screen);
        screen.set_offset(xs, ys);
        for y in ys >> 4..=(ys >> 4) + h {
            for x in xs >> 4..=(xs >> 4) + w {
                self.tile(x, y).render(screen, self, x, y, ticks);
            }
        }
        screen.set_offset(0, 0);
    }

    pub fn render_sprites(&self, screen: &mut Screen, xs: i32, ys: i32) {
        let (w, h) = Self::visible(screen);
        screen.set_offset(xs, ys);
        for y in ys >> 4..=(ys >> 4) + h {
            let mut row: Vec<&Entity> = (xs >> 4..=(xs >> 4) + w)
                .filter_map(|x| self.index(x, y))
                .flat_map(|i| &self.in_tiles[i])
                .map(|&id| self.entity(id))
                .collect();
            row.sort_by_key(|e| e.y);
            for entity in row {
                entity.render(screen, self);
            }
        }
        screen.set_offset(0, 0);
    }

    pub fn render_light(&self, screen: &mut Screen, xs: i32, ys: i32) {
        // Lights reach the screen from up to this many tiles away.
        const MARGIN: i32 = 4;
        let (w, h) = Self::visible(screen);
        screen.set_offset(xs, ys);
        for y in (ys >> 4) - MARGIN..=(ys >> 4) + h + MARGIN {
            for x in (xs >> 4) - MARGIN..=(xs >> 4) + w + MARGIN {
                let Some(i) = self.index(x, y) else { continue };
                for &id in &self.in_tiles[i] {
                    let e = self.entity(id);
                    let r = e.light_radius();
                    if r > 0 {
                        screen.render_light(e.x - 1, e.y - 4, r * 8);
                    }
                }
                let r = self.tiles[i].light_radius();
                if r > 0 {
                    screen.render_light(x * 16 + 8, y * 16 + 8, r * 8);
                }
            }
        }
        screen.set_offset(0, 0);
    }
}
