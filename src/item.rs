use crate::entity::{Furniture, Kind};
use crate::gfx::{color, text, Screen};
use crate::level::Level;
use crate::rng::Random;
use crate::tile::Tile;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Resource {
    Wood,
    Stone,
    Flower,
    Acorn,
    Dirt,
    Sand,
    CactusFlower,
    Seeds,
    Wheat,
    Bread,
    Apple,
    Coal,
    IronOre,
    GoldOre,
    IronIngot,
    GoldIngot,
    Slime,
    Glass,
    Cloth,
    Cloud,
    Gem,
}

/// What happens when a resource is used on a tile.
enum Usage {
    Nothing,
    Eat { heal: i32, stamina: i32 },
    Plant { on: &'static [Tile], becomes: Tile },
}

impl Resource {
    pub const ALL: [Resource; 21] = {
        use Resource::*;
        [
            Wood, Stone, Flower, Acorn, Dirt, Sand, CactusFlower, Seeds, Wheat, Bread, Apple, Coal,
            IronOre, GoldOre, IronIngot, GoldIngot, Slime, Glass, Cloth, Cloud, Gem,
        ]
    };

    /// Name, column in the sprite sheet and colour.
    const fn look(self) -> (&'static str, i32, u32) {
        match self {
            Resource::Wood => ("Wood", 1, color(-1, 200, 531, 430)),
            Resource::Stone => ("Stone", 2, color(-1, 111, 333, 555)),
            Resource::Flower => ("Flower", 0, color(-1, 10, 444, 330)),
            Resource::Acorn => ("Acorn", 3, color(-1, 100, 531, 320)),
            Resource::Dirt => ("Dirt", 2, color(-1, 100, 322, 432)),
            Resource::Sand => ("Sand", 2, color(-1, 110, 440, 550)),
            Resource::CactusFlower => ("Cactus", 4, color(-1, 10, 40, 50)),
            Resource::Seeds => ("Seeds", 5, color(-1, 10, 40, 50)),
            Resource::Wheat => ("Wheat", 6, color(-1, 110, 330, 550)),
            Resource::Bread => ("Bread", 8, color(-1, 110, 330, 550)),
            Resource::Apple => ("Apple", 9, color(-1, 100, 300, 500)),
            Resource::Coal => ("COAL", 10, color(-1, 0, 111, 111)),
            Resource::IronOre => ("I.ORE", 10, color(-1, 100, 322, 544)),
            Resource::GoldOre => ("G.ORE", 10, color(-1, 110, 440, 553)),
            Resource::IronIngot => ("IRON", 11, color(-1, 100, 322, 544)),
            Resource::GoldIngot => ("GOLD", 11, color(-1, 110, 330, 553)),
            Resource::Slime => ("SLIME", 10, color(-1, 10, 30, 50)),
            Resource::Glass => ("glass", 12, color(-1, 555, 555, 555)),
            Resource::Cloth => ("cloth", 1, color(-1, 25, 252, 141)),
            Resource::Cloud => ("cloud", 2, color(-1, 222, 555, 444)),
            Resource::Gem => ("gem", 13, color(-1, 101, 404, 545)),
        }
    }

    pub fn name(self) -> &'static str {
        self.look().0
    }

    pub fn sprite(self) -> i32 {
        self.look().1 + 4 * 32
    }

    pub fn color(self) -> u32 {
        self.look().2
    }

    fn usage(self) -> Usage {
        match self {
            Resource::Flower => Usage::Plant { on: &[Tile::Grass], becomes: Tile::Flower },
            Resource::Acorn => Usage::Plant { on: &[Tile::Grass], becomes: Tile::TreeSapling },
            Resource::Dirt => {
                Usage::Plant { on: &[Tile::Hole, Tile::Water, Tile::Lava], becomes: Tile::Dirt }
            }
            Resource::Sand => Usage::Plant { on: &[Tile::Grass, Tile::Dirt], becomes: Tile::Sand },
            Resource::CactusFlower => {
                Usage::Plant { on: &[Tile::Sand], becomes: Tile::CactusSapling }
            }
            Resource::Seeds => Usage::Plant { on: &[Tile::Farmland], becomes: Tile::Wheat },
            Resource::Cloud => Usage::Plant { on: &[Tile::InfiniteFall], becomes: Tile::Cloud },
            Resource::Bread => Usage::Eat { heal: 2, stamina: 5 },
            Resource::Apple => Usage::Eat { heal: 1, stamina: 5 },
            _ => Usage::Nothing,
        }
    }

    /// The player uses this resource on a tile. Returns whether it was spent.
    fn use_on(self, level: &mut Level, xt: i32, yt: i32, player: usize) -> bool {
        match self.usage() {
            Usage::Nothing => false,
            Usage::Eat { heal, stamina } => {
                let mob = level.mob(player);
                if mob.health < mob.max_health && level.pay_stamina(player, stamina) {
                    level.heal(player, heal);
                    return true;
                }
                false
            }
            Usage::Plant { on, becomes } => {
                if on.contains(&level.tile(xt, yt)) {
                    level.set_tile(xt, yt, becomes, 0);
                    return true;
                }
                false
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Shovel,
    Hoe,
    Sword,
    Pickaxe,
    Axe,
}

/// `level` goes from 0 (wood) to 4 (gem).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tool {
    pub kind: ToolKind,
    pub level: i32,
}

impl Tool {
    pub fn damage_bonus(self, rng: &Random) -> i32 {
        match self.kind {
            ToolKind::Axe => (self.level + 1) * 2 + rng.int(4),
            ToolKind::Sword => (self.level + 1) * 3 + rng.int(2 + self.level * self.level * 2),
            _ => 1,
        }
    }

    fn name(self) -> String {
        let material = ["Wood", "Rock", "Iron", "Gold", "Gem"][self.level as usize];
        let kind = match self.kind {
            ToolKind::Shovel => "Shvl",
            ToolKind::Hoe => "Hoe",
            ToolKind::Sword => "Swrd",
            ToolKind::Pickaxe => "Pick",
            ToolKind::Axe => "Axe",
        };
        format!("{material} {kind}")
    }
}

#[derive(Clone, Debug)]
pub enum Item {
    Resource(Resource, i32),
    Tool(Tool),
    PowerGlove,
    Furniture(Furniture),
}

impl Item {
    pub fn sprite(&self) -> i32 {
        match self {
            Item::Resource(r, _) => r.sprite(),
            Item::Tool(t) => t.kind as i32 + 5 * 32,
            Item::PowerGlove => 7 + 4 * 32,
            Item::Furniture(f) => f.kind.sprite() + 10 * 32,
        }
    }

    pub fn color(&self) -> u32 {
        match self {
            Item::Resource(r, _) => r.color(),
            // The last one is 45, not 55: the original wrote it 055, in octal.
            Item::Tool(t) => color(-1, 100, 321, [431, 111, 555, 550, 45][t.level as usize]),
            Item::PowerGlove => color(-1, 100, 320, 430),
            Item::Furniture(f) => f.kind.color(),
        }
    }

    pub fn name(&self) -> String {
        match self {
            Item::Resource(r, _) => r.name().into(),
            Item::Tool(t) => t.name(),
            Item::PowerGlove => "Pow glove".into(),
            Item::Furniture(f) => f.kind.name().into(),
        }
    }

    pub fn render_icon(&self, screen: &mut Screen, x: i32, y: i32) {
        screen.render(x, y, self.sprite(), self.color(), 0);
    }

    pub fn render_inventory(&self, screen: &mut Screen, x: i32, y: i32) {
        self.render_icon(screen, x, y);
        if let Item::Resource(r, count) = self {
            screen.text(r.name(), x + 32, y, text(555));
            screen.text(&(*count).min(999).to_string(), x + 8, y, text(444));
        } else {
            screen.text(&self.name(), x + 8, y, text(555));
        }
    }

    pub fn can_attack(&self) -> bool {
        matches!(self, Item::Tool(_))
    }

    /// Same kind of item, whatever the quantity or the contents.
    fn matches(&self, other: &Item) -> bool {
        match (self, other) {
            (Item::Resource(..), Item::Resource(..)) => true,
            (Item::Tool(a), Item::Tool(b)) => a == b,
            (Item::PowerGlove, Item::PowerGlove) => true,
            // The original counts all furniture together in the crafting menu.
            (Item::Furniture(_), Item::Furniture(_)) => true,
            _ => false,
        }
    }

    /// The player uses the item on a tile. Returns whether something happened
    /// and what is left of the item.
    pub fn use_on(self, level: &mut Level, xt: i32, yt: i32, player: usize) -> (bool, Option<Item>) {
        match self {
            Item::Resource(r, count) => {
                if !r.use_on(level, xt, yt, player) {
                    return (false, Some(self));
                }
                (true, (count > 1).then_some(Item::Resource(r, count - 1)))
            }
            Item::Furniture(f) => {
                let kind = Kind::Furniture(f);
                if level.tile(xt, yt).may_pass(&kind) {
                    level.add(kind.at(xt * 16 + 8, yt * 16 + 8));
                    return (true, None);
                }
                let Kind::Furniture(f) = kind else { unreachable!() };
                (false, Some(Item::Furniture(f)))
            }
            other => (false, Some(other)),
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct Inventory {
    pub items: Vec<Item>,
}

impl Inventory {
    pub fn push(&mut self, item: Item) {
        self.insert(self.items.len(), item);
    }

    /// Adds an item at `slot`, or to the existing stack for a resource.
    pub fn insert(&mut self, slot: usize, item: Item) {
        if let Item::Resource(r, n) = item {
            if let Some((_, count)) = self.find(r) {
                *count += n;
                return;
            }
        }
        self.items.insert(slot.min(self.items.len()), item);
    }

    fn find(&mut self, resource: Resource) -> Option<(usize, &mut i32)> {
        self.items.iter_mut().enumerate().find_map(|(i, item)| match item {
            Item::Resource(r, count) if *r == resource => Some((i, count)),
            _ => None,
        })
    }

    pub fn count_resource(&self, resource: Resource) -> i32 {
        self.items
            .iter()
            .find_map(|item| match item {
                Item::Resource(r, count) if *r == resource => Some(*count),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub fn remove_resource(&mut self, resource: Resource, n: i32) -> bool {
        match self.find(resource) {
            Some((_, count)) if *count > n => {
                *count -= n;
                true
            }
            Some((i, count)) if *count == n => {
                self.items.remove(i);
                true
            }
            _ => false,
        }
    }

    pub fn count(&self, item: &Item) -> i32 {
        match item {
            Item::Resource(r, _) => self.count_resource(*r),
            _ => self.items.iter().filter(|i| i.matches(item)).count() as i32,
        }
    }
}
