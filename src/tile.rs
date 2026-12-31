use crate::entity::{Kind, MobKind};
use crate::gfx::{color, shade, Screen, MIRROR_X, MIRROR_Y, QUADRANTS};
use crate::item::{Resource, Tool, ToolKind};
use crate::level::Level;
use crate::rng::Random;
use crate::sound::Sound;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Grass,
    Rock,
    Water,
    Flower,
    Tree,
    Dirt,
    Sand,
    Cactus,
    Hole,
    TreeSapling,
    CactusSapling,
    Farmland,
    Wheat,
    Lava,
    StairsDown,
    StairsUp,
    InfiniteFall,
    Cloud,
    HardRock,
    IronOre,
    GoldOre,
    GemOre,
    CloudCactus,
}

/// Which sides of a tile touch a different kind of terrain.
#[derive(Clone, Copy)]
struct Sides {
    u: bool,
    d: bool,
    l: bool,
    r: bool,
}

impl Sides {
    fn of(level: &Level, x: i32, y: i32, open: impl Fn(Tile) -> bool) -> Self {
        Sides {
            u: open(level.tile(x, y - 1)),
            d: open(level.tile(x, y + 1)),
            l: open(level.tile(x - 1, y)),
            r: open(level.tile(x + 1, y)),
        }
    }

    /// For each quadrant, whether its vertical and horizontal sides are open.
    fn quadrants(self) -> [(bool, bool); 4] {
        [(self.u, self.l), (self.u, self.r), (self.d, self.l), (self.d, self.r)]
    }
}

impl Tile {
    pub fn connects_to_grass(self) -> bool {
        matches!(self, Tile::Grass | Tile::Flower | Tile::Tree | Tile::TreeSapling)
    }

    pub fn connects_to_sand(self) -> bool {
        use Tile::*;
        matches!(self, Sand | Cactus | CactusSapling | Hole | Water | Lava)
    }

    fn connects_to_water(self) -> bool {
        matches!(self, Tile::Water | Tile::Hole)
    }

    fn connects_to_lava(self) -> bool {
        matches!(self, Tile::Lava | Tile::Hole)
    }

    pub fn is_liquid(self) -> bool {
        matches!(self, Tile::Water | Tile::Lava)
    }

    /// The resource hidden in an ore.
    fn ore(self) -> Option<Resource> {
        match self {
            Tile::IronOre => Some(Resource::IronOre),
            Tile::GoldOre => Some(Resource::GoldOre),
            Tile::GemOre => Some(Resource::Gem),
            _ => None,
        }
    }

    pub fn light_radius(self) -> i32 {
        if self == Tile::Lava { 6 } else { 0 }
    }

    pub fn may_pass(self, entity: &Kind) -> bool {
        use Tile::*;
        match self {
            Rock | HardRock | Tree | Cactus | IronOre | GoldOre | GemOre => false,
            Water | Lava | Hole => entity.is_player(),
            InfiniteFall | CloudCactus => {
                matches!(entity, Kind::Mob(m) if matches!(m.kind, MobKind::AirWizard { .. }))
            }
            _ => true,
        }
    }

    // ---- Rendering ----

    pub fn render(self, screen: &mut Screen, level: &Level, x: i32, y: i32, ticks: i32) {
        let (px, py) = (x * 16, y * 16);
        let (dirt, sand, grass) = (level.dirt_color, level.sand_color, level.grass_color);
        match self {
            Tile::Grass => {
                let col = color(grass, grass, grass + 111, grass + 111);
                let edge = color(grass - 111, grass, grass + 111, dirt);
                let sides = Sides::of(level, x, y, |t| !t.connects_to_grass());
                render_patch(screen, x, y, 11, sides, [edge; 4], col, |i| (i, 0));
            }
            Tile::Flower => {
                Tile::Grass.render(screen, level, x, y, ticks);
                let col = color(10, grass, 555, 440);
                let cells = if level.data(x, y) / 16 % 2 == 0 { [0, 3] } else { [1, 2] };
                for i in cells {
                    let (dx, dy) = QUADRANTS[i];
                    screen.render(px + dx, py + dy, 1 + 32, col, 0);
                }
            }
            Tile::Sand => {
                let col = color(sand + 2, sand, sand - 110, sand - 110);
                let edge = color(sand - 110, sand, sand - 110, dirt);
                let sides = Sides::of(level, x, y, |t| !t.connects_to_sand());
                let stepped_on = level.data(x, y) > 0;
                render_patch(screen, x, y, 11, sides, [edge; 4], col, |i| {
                    (if stepped_on && (i == 0 || i == 3) { 3 + 32 } else { i }, 0)
                });
            }
            Tile::Dirt => {
                screen_quad(screen, px, py, [0, 1, 2, 3], color(dirt, dirt, dirt - 111, dirt - 111))
            }
            Tile::Rock => {
                let edge = color(111, 444, 555, dirt);
                let fill = ([0, 1, 2, 3], color(444, 444, 333, 333));
                render_blob(screen, level, x, y, fill, edge, |t| t != Tile::Rock);
            }
            Tile::HardRock => {
                let edge = color(1, 334, 445, dirt);
                let fill = ([0, 1, 2, 3], color(334, 334, 223, 223));
                render_blob(screen, level, x, y, fill, edge, |t| t != Tile::HardRock);
            }
            Tile::Cloud => {
                let edge = color(333, 444, 555, -1);
                let fill = ([17, 18, 20, 19], color(444, 444, 555, 555));
                render_blob(screen, level, x, y, fill, edge, |t| t == Tile::InfiniteFall);
            }
            Tile::Water => {
                let rng = ripples(x, y, ticks);
                render_liquid(screen, level, x, y, 5, color(5, 5, 115, 115), Tile::connects_to_water, |_| {
                    (rng.int(4), rng.int(4) as u8)
                });
            }
            Tile::Lava => {
                let rng = ripples(x, y, ticks);
                render_liquid(screen, level, x, y, 500, color(500, 500, 520, 550), Tile::connects_to_lava, |_| {
                    (rng.int(4), rng.int(4) as u8)
                });
            }
            Tile::Hole => {
                let connects = |t: Tile| t.connects_to_water() || t.connects_to_lava();
                let col = color(111, 111, 110, 110);
                render_liquid(screen, level, x, y, 111, col, connects, |i| (i, 0));
            }
            Tile::Tree => {
                let leaves = color(10, 30, 151, grass);
                let bark1 = color(10, 30, 430, grass);
                let bark2 = color(10, 30, 320, grass);
                let tree = |dx, dy| level.tile(x + dx, y + dy) == Tile::Tree;
                // Inside a forest, then at its edge.
                let looks = [
                    ((10 + 32, leaves), (9, leaves)),
                    ((10 + 2 * 32, bark2), (10, leaves)),
                    ((10 + 2 * 32, bark2), (9 + 32, bark1)),
                    ((10 + 32, leaves), (10 + 3 * 32, bark2)),
                ];
                for ((dx, dy), (inside, edge)) in QUADRANTS.into_iter().zip(looks) {
                    let (sx, sy) = (dx / 4 - 1, dy / 4 - 1);
                    let dense = tree(0, sy) && tree(sx, sy) && tree(sx, 0);
                    let (sprite, col) = if dense { inside } else { edge };
                    screen.render(px + dx, py + dy, sprite, col, 0);
                }
            }
            Tile::Cactus => screen.render_16(px, py, 8 + 2 * 32, color(20, 40, 50, sand)),
            Tile::TreeSapling | Tile::CactusSapling => {
                self.sapling().0.render(screen, level, x, y, ticks);
                screen.render(px + 4, py + 4, 11 + 3 * 32, color(10, 40, 50, -1), 0);
            }
            Tile::Farmland => {
                let col = color(dirt - 121, dirt - 11, dirt, dirt + 111);
                for ((dx, dy), bits) in QUADRANTS.into_iter().zip([1, 0, 0, 1]) {
                    screen.render(px + dx, py + dy, 2 + 32, col, bits);
                }
            }
            Tile::Wheat => {
                let age = level.data(x, y);
                let icon = age / 10;
                let ripe = 40 + (icon - 3) * 200;
                let col = match icon {
                    0..=2 => color(dirt - 121, dirt - 11, dirt, 50),
                    _ if age == 50 => color(0, 0, 50 + icon * 100, ripe),
                    _ => color(dirt - 121, dirt - 11, 50 + icon * 100, ripe),
                };
                for ((dx, dy), bits) in QUADRANTS.into_iter().zip([0, 0, 1, 1]) {
                    screen.render(px + dx, py + dy, 4 + 3 * 32 + icon.min(3), col, bits);
                }
            }
            Tile::StairsDown => screen.render_16(px, py, 2 * 32, color(dirt, 0, 333, 444)),
            Tile::StairsUp => screen.render_16(px, py, 2 + 2 * 32, color(dirt, 0, 333, 444)),
            Tile::InfiniteFall => {}
            Tile::IronOre | Tile::GoldOre | Tile::GemOre => {
                let resource = self.ore().expect("tile is an ore");
                let col = (resource.color() & 0xffff_ff00) + shade(dirt);
                screen.render_16(px, py, 17 + 32, col);
            }
            Tile::CloudCactus => screen.render_16(px, py, 17 + 32, color(444, 111, 333, 555)),
        }
    }

    // ---- Behaviour ----

    /// What a sapling grows on, and what it becomes.
    fn sapling(self) -> (Tile, Tile) {
        match self {
            Tile::TreeSapling => (Tile::Grass, Tile::Tree),
            Tile::CactusSapling => (Tile::Sand, Tile::Cactus),
            _ => unreachable!("not a sapling"),
        }
    }

    /// Random update, applied to a few tiles of the level each tick.
    pub fn tick(self, level: &mut Level, x: i32, y: i32) {
        let data = level.data(x, y);
        match self {
            Tile::Grass | Tile::Flower => {
                if level.rng.one_in(40) {
                    self.spread_to(level, x, y, Tile::Dirt);
                }
            }
            Tile::Water | Tile::Lava => self.spread_to(level, x, y, Tile::Hole),
            Tile::Cactus | Tile::Sand | Tile::Rock | Tile::HardRock | Tile::Tree => {
                if data > 0 {
                    level.set_data(x, y, data - 1);
                }
            }
            Tile::TreeSapling | Tile::CactusSapling => {
                if data + 1 > 100 {
                    level.set_tile(x, y, self.sapling().1, 0);
                } else {
                    level.set_data(x, y, data + 1);
                }
            }
            Tile::Farmland => {
                if data < 5 {
                    level.set_data(x, y, data + 1);
                }
            }
            Tile::Wheat if !level.rng.one_in(2) && data < 50 => {
                level.set_data(x, y, data + 1);
            }
            _ => {}
        }
    }

    fn spread_to(self, level: &mut Level, x: i32, y: i32, over: Tile) {
        let horizontal = level.rng.bool();
        let step = level.rng.int(2) * 2 - 1;
        let (xn, yn) = if horizontal { (x + step, y) } else { (x, y + step) };
        if level.tile(xn, yn) == over {
            level.set_tile(xn, yn, self, 0);
        }
    }

    /// An entity tries to enter the tile.
    pub fn bumped_into(self, level: &mut Level, entity: usize) {
        let damage = match self {
            Tile::Cactus => 1,
            Tile::IronOre | Tile::GoldOre | Tile::GemOre => 3,
            Tile::CloudCactus if !self.may_pass(&level.entity(entity).kind) => 3,
            _ => return,
        };
        level.hurt_by_tile(entity, damage);
    }

    pub fn stepped_on(self, level: &mut Level, x: i32, y: i32, entity: usize) {
        match self {
            Tile::Sand if matches!(level.entity(entity).kind, Kind::Mob(_)) => {
                level.set_data(x, y, 10);
            }
            Tile::Farmland => {
                if level.rng.one_in(60) && level.data(x, y) >= 5 {
                    level.set_tile(x, y, Tile::Dirt, 0);
                }
            }
            Tile::Wheat if level.rng.one_in(60) && level.data(x, y) >= 2 => harvest(level, x, y),
            _ => {}
        }
    }

    /// The player hits the tile, whatever they hold.
    pub fn hurt(self, level: &mut Level, x: i32, y: i32, dmg: i32) {
        match self {
            Tile::Rock | Tile::Tree | Tile::Cactus => self.damage(level, x, y, dmg),
            Tile::HardRock | Tile::IronOre | Tile::GoldOre | Tile::GemOre | Tile::CloudCactus => {
                self.damage(level, x, y, 0)
            }
            Tile::Flower => {
                let count = level.rng.int(2) + 1;
                level.drop_items(Resource::Flower, count, x, y);
                level.set_tile(x, y, Tile::Grass, 0);
            }
            Tile::TreeSapling | Tile::CactusSapling => level.set_tile(x, y, self.sapling().0, 0),
            Tile::Wheat => harvest(level, x, y),
            _ => {}
        }
    }

    /// Wears the tile down; it breaks when its damage reaches a threshold.
    fn damage(self, level: &mut Level, x: i32, y: i32, dmg: i32) {
        if self == Tile::Tree && level.rng.one_in(10) {
            level.drop_items(Resource::Apple, 1, x, y);
        }

        // Ores and cloud cacti lose one point per blow, whatever its strength.
        let by_blow = self.ore().is_some() || self == Tile::CloudCactus;
        let damage = level.data(x, y) + if by_blow { 1 } else { dmg };
        level.add_hit_particles(x, y, dmg);

        match self {
            Tile::IronOre | Tile::GoldOre | Tile::GemOre => {
                if dmg == 0 {
                    return;
                }
                let mut count = level.rng.int(2);
                if damage >= level.rng.int(10) + 3 {
                    level.set_tile(x, y, Tile::Dirt, 0);
                    count += 2;
                } else {
                    level.set_data(x, y, damage);
                }
                level.drop_items(self.ore().expect("tile is an ore"), count, x, y);
            }
            Tile::CloudCactus => {
                if dmg == 0 {
                } else if damage >= 10 {
                    level.set_tile(x, y, Tile::Cloud, 0);
                } else {
                    level.set_data(x, y, damage);
                }
            }
            Tile::Cactus if damage >= 10 => {
                let count = level.rng.int(2) + 1;
                level.drop_items(Resource::CactusFlower, count, x, y);
                level.set_tile(x, y, Tile::Sand, 0);
            }
            Tile::Tree if damage >= 20 => {
                let count = level.rng.int(2) + 1;
                level.drop_items(Resource::Wood, count, x, y);
                let max = level.rng.int(4) + 1;
                let count = level.rng.int(max);
                level.drop_items(Resource::Acorn, count, x, y);
                level.set_tile(x, y, Tile::Grass, 0);
            }
            Tile::Rock | Tile::HardRock if damage >= if self == Tile::Rock { 50 } else { 200 } => {
                let count = level.rng.int(4) + 1;
                level.drop_items(Resource::Stone, count, x, y);
                let count = level.rng.int(2);
                level.drop_items(Resource::Coal, count, x, y);
                level.set_tile(x, y, Tile::Dirt, 0);
            }
            _ => level.set_data(x, y, damage),
        }
    }

    /// The player uses a tool on the tile. Returns false if the blow should
    /// go on to hit whatever is there.
    pub fn use_tool(self, level: &mut Level, x: i32, y: i32, player: usize, tool: Tool) -> bool {
        use ToolKind::*;
        let mut pay = |cost| level.pay_stamina(player, cost);
        match (self, tool.kind) {
            (Tile::Grass, Shovel) if pay(4 - tool.level) => {
                level.set_tile(x, y, Tile::Dirt, 0);
                level.play(Sound::MonsterHurt);
                let seeds = level.rng.one_in(5);
                if seeds {
                    level.drop_items(Resource::Seeds, 1, x, y);
                }
                seeds
            }
            (Tile::Grass, Hoe) if pay(4 - tool.level) => {
                level.play(Sound::MonsterHurt);
                if level.rng.one_in(5) {
                    level.drop_items(Resource::Seeds, 1, x, y);
                } else {
                    level.set_tile(x, y, Tile::Farmland, 0);
                }
                true
            }
            (Tile::Flower, Shovel) if pay(4 - tool.level) => {
                level.drop_items(Resource::Flower, 2, x, y);
                level.set_tile(x, y, Tile::Grass, 0);
                true
            }
            (Tile::Dirt, Shovel) if pay(4 - tool.level) => {
                level.set_tile(x, y, Tile::Hole, 0);
                level.drop_items(Resource::Dirt, 1, x, y);
                level.play(Sound::MonsterHurt);
                true
            }
            (Tile::Dirt, Hoe) if pay(4 - tool.level) => {
                level.set_tile(x, y, Tile::Farmland, 0);
                level.play(Sound::MonsterHurt);
                true
            }
            (Tile::Sand, Shovel) if pay(4 - tool.level) => {
                level.set_tile(x, y, Tile::Dirt, 0);
                level.drop_items(Resource::Sand, 1, x, y);
                true
            }
            (Tile::Farmland | Tile::Wheat, Shovel) if pay(4 - tool.level) => {
                level.set_tile(x, y, Tile::Dirt, 0);
                true
            }
            (Tile::Cloud, Shovel) if pay(5) => {
                let count = level.rng.int(2) + 1;
                level.drop_items(Resource::Cloud, count, x, y);
                true
            }
            (Tile::IronOre | Tile::GoldOre | Tile::GemOre | Tile::CloudCactus, Pickaxe)
                if pay(6 - tool.level) =>
            {
                self.damage(level, x, y, 1);
                true
            }
            (Tile::Rock, Pickaxe) | (Tile::Tree, Axe) if pay(4 - tool.level) => {
                self.strike(level, x, y, tool)
            }
            // Only a gem pickaxe gets through hard rock.
            (Tile::HardRock, Pickaxe) if tool.level == 4 && pay(4 - tool.level) => {
                self.strike(level, x, y, tool)
            }
            _ => false,
        }
    }

    fn strike(self, level: &mut Level, x: i32, y: i32, tool: Tool) -> bool {
        let dmg = level.rng.int(10) + tool.level * 5 + 10;
        self.damage(level, x, y, dmg);
        true
    }
}

fn harvest(level: &mut Level, x: i32, y: i32) {
    let age = level.data(x, y);
    let count = level.rng.int(2);
    level.drop_items(Resource::Seeds, count, x, y);
    let count = match age {
        50 => level.rng.int(3) + 2,
        40.. => level.rng.int(2) + 1,
        _ => 0,
    };
    level.drop_items(Resource::Wheat, count, x, y);
    level.set_tile(x, y, Tile::Dirt, 0);
}

/// Animates a liquid: the same generator state for ten ticks in a row.
fn ripples(x: i32, y: i32, ticks: i32) -> Random {
    let phase = (ticks.wrapping_add((x / 2 - y) * 4311) / 10) as i64;
    Random::new(phase * 54687121 + x as i64 * 3271612 + y as i64 * 3412987161)
}

fn screen_quad(screen: &mut Screen, px: i32, py: i32, sprites: [i32; 4], col: u32) {
    for ((dx, dy), sprite) in QUADRANTS.into_iter().zip(sprites) {
        screen.render(px + dx, py + dy, sprite, col, 0);
    }
}

/// Draws terrain with borders taken from the 3x3 block of sprites starting at
/// `block`. `fill` gives the sprite and mirroring of quadrants without border.
#[allow(clippy::too_many_arguments)]
fn render_patch(
    screen: &mut Screen,
    x: i32,
    y: i32,
    block: i32,
    sides: Sides,
    edges: [u32; 4],
    col: u32,
    fill: impl Fn(i32) -> (i32, u8),
) {
    for (i, (vertical, horizontal)) in sides.quadrants().into_iter().enumerate() {
        let (dx, dy) = QUADRANTS[i];
        let (px, py) = (x * 16 + dx, y * 16 + dy);
        if !vertical && !horizontal {
            let (sprite, bits) = fill(i as i32);
            screen.render(px, py, sprite, col, bits);
        } else {
            let column = if horizontal { dx / 4 } else { 1 };
            let row = if vertical { dy / 4 } else { 1 };
            screen.render(px, py, block + column + row * 32, edges[i], 0);
        }
    }
}

/// Like `render_patch`, with a bank that depends on the neighbouring terrain.
#[allow(clippy::too_many_arguments)]
fn render_liquid(
    screen: &mut Screen,
    level: &Level,
    x: i32,
    y: i32,
    base: i32,
    col: u32,
    connects: fn(Tile) -> bool,
    fill: impl Fn(i32) -> (i32, u8),
) {
    let (dirt, sand) = (level.dirt_color, level.sand_color);
    let sides = Sides::of(level, x, y, |t| !connects(t));
    let sandy = Sides::of(level, x, y, |t| !connects(t) && t.connects_to_sand());
    let edges = sandy.quadrants().map(|(v, h)| {
        if v || h {
            color(3, base, sand - 110, sand)
        } else {
            color(3, base, dirt - 111, dirt)
        }
    });
    render_patch(screen, x, y, 14, sides, edges, col, fill);
}

/// Draws a raised mass (rock, cloud), which also has inner corners.
fn render_blob(
    screen: &mut Screen,
    level: &Level,
    x: i32,
    y: i32,
    fill: ([i32; 4], u32),
    edge: u32,
    open: impl Fn(Tile) -> bool,
) {
    const FLIP: u8 = MIRROR_X | MIRROR_Y;
    let sides = Sides::of(level, x, y, &open);
    for (i, (vertical, horizontal)) in sides.quadrants().into_iter().enumerate() {
        let (dx, dy) = QUADRANTS[i];
        let (px, py) = (x * 16 + dx, y * 16 + dy);
        if vertical || horizontal {
            // The sprites are drawn mirrored, hence the reversed block.
            let column = if horizontal { 6 - dx / 4 } else { 5 };
            let row = if vertical { 2 - dy / 4 } else { 1 };
            screen.render(px, py, column + row * 32, edge, FLIP);
        } else if open(level.tile(x + dx / 4 - 1, y + dy / 4 - 1)) {
            screen.render(px, py, 7 + dx / 8 + dy / 8 * 32, edge, FLIP);
        } else {
            screen.render(px, py, fill.0[i], fill.1, 0);
        }
    }
}
