use crate::entity::{render_half, Entity, Furniture, FurnitureKind, Kind, Mob, MobKind};
use crate::entity::{DOWN, LEFT, RIGHT, UP};
use crate::gfx::{color, text, Screen};
use crate::input::Input;
use crate::item::{Inventory, Item, Tool};
use crate::level::{Event, Level};
use crate::tile::Tile;

pub const MAX_STAMINA: i32 = 10;

/// What only the player has; the rest is in `Mob`.
#[derive(Debug)]
pub struct Player {
    pub inventory: Inventory,
    pub active_item: Option<Item>,
    /// The item swung by the attack in progress.
    attack_item: Option<Swung>,
    attack_time: i32,
    attack_dir: i32,
    pub stamina: i32,
    stamina_recharge: i32,
    pub stamina_recharge_delay: i32,
    pub score: i32,
    on_stair_delay: i32,
    pub invulnerable_time: i32,
}

#[derive(Clone, Copy, Debug)]
struct Swung {
    sprite: i32,
    color: u32,
    tool: Option<Tool>,
}

impl Player {
    pub fn entity() -> Entity {
        let mut inventory = Inventory::default();
        inventory.push(Item::Furniture(Furniture::new(FurnitureKind::Workbench)));
        inventory.push(Item::PowerGlove);
        let player = Player {
            inventory,
            active_item: None,
            attack_item: None,
            attack_time: 0,
            attack_dir: DOWN,
            stamina: MAX_STAMINA,
            stamina_recharge: 0,
            stamina_recharge_delay: 0,
            score: 0,
            on_stair_delay: 0,
            invulnerable_time: 0,
        };
        Kind::Mob(Mob::new(MobKind::Player(Box::new(player)), 10)).at(24, 24)
    }

    pub fn render(&self, screen: &mut Screen, level: &Level, mob: &Mob, x: i32, y: i32) {
        const WHITE: u32 = text(555);
        let xo = x - 8;
        let mut yo = y - 11;
        let swimming = level.tile(x >> 4, y >> 4).is_liquid();

        if swimming {
            yo += 4;
            let water = if mob.tick_time / 8 % 2 == 0 {
                color(-1, 335, 5, 115)
            } else {
                color(-1, -1, 115, 335)
            };
            screen.render(xo, yo + 3, 5 + 13 * 32, water, 0);
            screen.render(xo + 8, yo + 3, 5 + 13 * 32, water, 1);
        }

        let attack = (self.attack_time > 0).then_some(self.attack_dir);
        let swing = |screen: &mut Screen, x, y| {
            if let Some(item) = self.attack_item {
                screen.render(x, y, item.sprite, item.color, 0);
            }
        };
        if attack == Some(UP) {
            screen.render(xo, yo - 4, 6 + 13 * 32, WHITE, 0);
            screen.render(xo + 8, yo - 4, 6 + 13 * 32, WHITE, 1);
            swing(screen, xo + 4, yo - 4);
        }

        let col = if mob.hurt_time > 0 { WHITE } else { color(-1, 100, 220, 532) };
        let carried = match &self.active_item {
            Some(Item::Furniture(f)) => Some(f.kind),
            _ => None,
        };
        let (xt, flip1, flip2) = mob.walk_sprite();
        let sprite = xt + if carried.is_some() { 16 } else { 14 } * 32;
        render_half(screen, xo, yo, sprite, col, flip1);
        if !swimming {
            render_half(screen, xo, yo + 8, sprite + 32, col, flip2);
        }

        match attack {
            Some(LEFT) => {
                screen.render(xo - 4, yo, 7 + 13 * 32, WHITE, 1);
                screen.render(xo - 4, yo + 8, 7 + 13 * 32, WHITE, 3);
                swing(screen, xo - 4, yo + 4);
            }
            Some(RIGHT) => {
                screen.render(xo + 12, yo, 7 + 13 * 32, WHITE, 0);
                screen.render(xo + 12, yo + 8, 7 + 13 * 32, WHITE, 2);
                swing(screen, xo + 12, yo + 4);
            }
            Some(DOWN) => {
                screen.render(xo, yo + 12, 6 + 13 * 32, WHITE, 2);
                screen.render(xo + 8, yo + 12, 6 + 13 * 32, WHITE, 3);
                swing(screen, xo + 4, yo + 12);
            }
            _ => {}
        }

        if let Some(kind) = carried {
            kind.render(screen, x, yo);
        }
    }
}

impl Level {
    pub fn pay_stamina(&mut self, player: usize, cost: i32) -> bool {
        let p = self.player_mut(player);
        if cost > p.stamina {
            return false;
        }
        p.stamina -= cost;
        true
    }

    pub fn win(&mut self) {
        if let Some(player) = self.player {
            let p = self.player_mut(player);
            p.score += 1000;
            p.invulnerable_time = 60 * 5;
            self.events.push(Event::Won);
        }
    }

    pub fn tick_player(&mut self, id: usize, input: &Input) {
        self.tick_mob(id);

        let on_tile = self.tile_under(id);
        let swimming = self.is_swimming(id);
        let p = self.player_mut(id);
        if p.invulnerable_time > 0 {
            p.invulnerable_time -= 1;
        }

        if matches!(on_tile, Tile::StairsDown | Tile::StairsUp) {
            let arriving = p.on_stair_delay > 0;
            p.on_stair_delay = 10;
            if !arriving {
                let dir = if on_tile == Tile::StairsUp { 1 } else { -1 };
                self.events.push(Event::ChangeLevel(dir));
                return;
            }
        } else if p.on_stair_delay > 0 {
            p.on_stair_delay -= 1;
        }

        if p.stamina <= 0 && p.stamina_recharge_delay == 0 && p.stamina_recharge == 0 {
            p.stamina_recharge_delay = 40;
        }
        if p.stamina_recharge_delay > 0 {
            p.stamina_recharge_delay -= 1;
        }
        if p.stamina_recharge_delay == 0 {
            p.stamina_recharge += 1;
            if swimming {
                p.stamina_recharge = 0;
            }
            while p.stamina_recharge > 10 {
                p.stamina_recharge -= 10;
                if p.stamina < MAX_STAMINA {
                    p.stamina += 1;
                }
            }
        }

        if swimming && self.mob(id).tick_time % 60 == 0 {
            if self.player_mut(id).stamina > 0 {
                self.player_mut(id).stamina -= 1;
            } else {
                let dir = self.mob(id).dir ^ 1;
                self.hurt(id, 1, dir);
            }
        }

        if self.player_mut(id).stamina_recharge_delay % 2 == 0 {
            let xa = input.right.down as i32 - input.left.down as i32;
            let ya = input.down.down as i32 - input.up.down as i32;
            self.move_mob(id, xa, ya);
        }

        if input.attack.clicked {
            let p = self.player_mut(id);
            if p.stamina != 0 {
                p.stamina -= 1;
                p.stamina_recharge = 0;
                self.attack(id);
            }
        }
        if input.menu.clicked && !self.use_facing(id) {
            // Put away the item in hand before opening the inventory.
            let p = self.player_mut(id);
            if let Some(item) = p.active_item.take() {
                p.inventory.items.insert(0, item);
            }
            self.events.push(Event::OpenInventory);
        }

        let p = self.player_mut(id);
        if p.attack_time > 0 {
            p.attack_time -= 1;
        }
    }

    /// Other entities in front of the player, up to `range` pixels away.
    fn facing_entities(&self, id: usize, range: i32) -> Vec<usize> {
        let x = self.entity(id).x;
        let y = self.entity(id).y - 2;
        let mut found = match self.mob(id).dir {
            DOWN => self.entities_in(x - 8, y + 4, x + 8, y + range),
            UP => self.entities_in(x - 8, y - range, x + 8, y - 4),
            RIGHT => self.entities_in(x + 4, y - 8, x + range, y + 8),
            _ => self.entities_in(x - range, y - 8, x - 4, y + 8),
        };
        found.retain(|&e| e != id);
        found
    }

    /// The tile in front of the player.
    fn facing_tile(&self, id: usize) -> Option<(i32, i32)> {
        let x = self.entity(id).x;
        let y = self.entity(id).y - 2;
        let (x, y) = match self.mob(id).dir {
            DOWN => (x, y + 12),
            UP => (x, y - 12),
            LEFT => (x - 12, y),
            _ => (x + 12, y),
        };
        let (xt, yt) = (x >> 4, y >> 4);
        (xt >= 0 && yt >= 0 && xt < self.w && yt < self.h).then_some((xt, yt))
    }

    /// Opens the menu of the furniture in front of the player, if any.
    fn use_facing(&mut self, id: usize) -> bool {
        for e in self.facing_entities(id, 12) {
            if let Kind::Furniture(f) = &self.entity(e).kind {
                let event = match f.kind {
                    FurnitureKind::Lantern => continue,
                    FurnitureKind::Chest => Event::OpenChest(Some(e)),
                    station => Event::OpenCrafting(station),
                };
                self.events.push(event);
                return true;
            }
        }
        false
    }

    fn attack(&mut self, id: usize) {
        let mob = self.mob_mut(id);
        mob.walk_dist += 8;
        let dir = mob.dir;
        let p = self.player_mut(id);
        p.attack_dir = dir;
        p.attack_item = p.active_item.as_ref().map(|item| Swung {
            sprite: item.sprite(),
            color: item.color(),
            tool: match item {
                Item::Tool(tool) => Some(*tool),
                _ => None,
            },
        });
        let tool = p.attack_item.and_then(|item| item.tool);

        if p.active_item.is_some() {
            p.attack_time = 10;
            if matches!(p.active_item, Some(Item::PowerGlove)) && self.lift_facing(id) {
                return;
            }
            if let Some((xt, yt)) = self.facing_tile(id) {
                let tile = self.tile(xt, yt);
                if let Some(item) = self.player_mut(id).active_item.take() {
                    let (used, left) = item.use_on(self, xt, yt, id);
                    self.player_mut(id).active_item = left;
                    if used || tool.is_some_and(|tool| tile.use_tool(self, xt, yt, id, tool)) {
                        return;
                    }
                }
            }
        }

        if self.player_mut(id).active_item.as_ref().is_none_or(Item::can_attack) {
            self.player_mut(id).attack_time = 5;
            for e in self.facing_entities(id, 20) {
                let bonus = |level: &Level| tool.map_or(0, |tool| tool.damage_bonus(&level.rng));
                let damage = self.rng.int(3) + 1 + bonus(self);
                self.hurt(e, damage, dir);
            }
            if let Some((xt, yt)) = self.facing_tile(id) {
                let damage = self.rng.int(3) + 1;
                self.tile(xt, yt).hurt(self, xt, yt, damage);
            }
        }
    }

    fn lift_facing(&mut self, id: usize) -> bool {
        for e in self.facing_entities(id, 12) {
            if let Kind::Furniture(f) = &mut self.entity_mut(e).kind {
                f.taken = true;
                return true;
            }
        }
        false
    }
}
