use crate::crafting::{recipes, Recipe};
use crate::entity::{FurnitureKind, Kind};
use crate::game::Game;
use crate::gfx::{color, text, Screen};
use crate::item::{Inventory, Item};
use crate::sound::Sound;

pub enum Menu {
    Title { selected: i32 },
    /// `selected` is the title entry to come back to.
    Instructions { selected: i32 },
    About { selected: i32 },
    Inventory { selected: i32 },
    Crafting { recipes: Vec<Recipe>, selected: i32 },
    Chest(ChestMenu),
    LevelTransition { dir: i32, time: i32 },
    Dead { input_delay: i32 },
    Won { input_delay: i32 },
}

pub struct ChestMenu {
    /// The id of the chest, or none if the player is carrying it.
    chest: Option<usize>,
    selected: i32,
    /// Selection in the window that does not have the focus.
    other_selected: i32,
    /// Whether the focus is on the player's inventory.
    on_player: bool,
}

/// Brings a selection that went past one end of a list to the other end.
fn wrap(selected: i32, len: usize) -> i32 {
    let len = len as i32;
    match selected {
        _ if len == 0 => 0,
        s if s < 0 => s + len,
        s if s >= len => s - len,
        s => s,
    }
}

impl Menu {
    pub fn title() -> Self {
        Menu::Title { selected: 0 }
    }

    pub fn dead() -> Self {
        Menu::Dead { input_delay: 60 }
    }

    pub fn won() -> Self {
        Menu::Won { input_delay: 60 }
    }

    pub fn chest(chest: Option<usize>) -> Self {
        Menu::Chest(ChestMenu { chest, selected: 0, other_selected: 0, on_player: false })
    }

    pub fn crafting(station: FurnitureKind, inventory: &Inventory) -> Self {
        let mut recipes = recipes(station);
        for recipe in &mut recipes {
            recipe.check(inventory);
        }
        recipes.sort_by_key(|r| !r.can_craft);
        Menu::Crafting { recipes, selected: 0 }
    }

    /// Advances the menu and returns the one to show next.
    pub fn tick(self, game: &mut Game) -> Option<Menu> {
        let input = &game.input;
        let attack = input.attack.clicked;
        let close = input.menu.clicked;
        let step = input.down.clicked as i32 - input.up.clicked as i32;

        match self {
            Menu::Title { selected } => {
                let selected = wrap(selected + step, TITLE_OPTIONS.len());
                if !attack && !close {
                    return Some(Menu::Title { selected });
                }
                match selected {
                    0 => {
                        game.sounds.push(Sound::Start);
                        game.reset();
                        None
                    }
                    1 => Some(Menu::Instructions { selected }),
                    _ => Some(Menu::About { selected }),
                }
            }
            Menu::Instructions { selected } | Menu::About { selected } if attack || close => {
                Some(Menu::Title { selected })
            }
            Menu::Dead { input_delay } if input_delay > 0 => {
                Some(Menu::Dead { input_delay: input_delay - 1 })
            }
            Menu::Won { input_delay } if input_delay > 0 => {
                Some(Menu::Won { input_delay: input_delay - 1 })
            }
            Menu::Dead { .. } | Menu::Won { .. } if attack || close => Some(Menu::title()),
            Menu::Inventory { selected } => {
                let player = game.player_mut();
                let items = &mut player.inventory.items;
                let selected = wrap(selected + step, items.len());
                if attack && !items.is_empty() {
                    player.active_item = Some(items.remove(selected as usize));
                    return None;
                }
                (!close).then_some(Menu::Inventory { selected })
            }
            Menu::Crafting { mut recipes, selected } => {
                let selected = wrap(selected + step, recipes.len());
                if attack && !recipes.is_empty() {
                    let inventory = &mut game.player_mut().inventory;
                    let recipe = &mut recipes[selected as usize];
                    recipe.check(inventory);
                    let crafted = recipe.can_craft;
                    if crafted {
                        recipe.craft(inventory);
                    }
                    for recipe in &mut recipes {
                        recipe.check(inventory);
                    }
                    if crafted {
                        game.sounds.push(Sound::Craft);
                    }
                }
                (!close).then_some(Menu::Crafting { recipes, selected })
            }
            Menu::Chest(mut menu) => {
                menu.tick(game);
                (!close).then_some(Menu::Chest(menu))
            }
            Menu::LevelTransition { dir, time } => {
                let time = time + 2;
                if time == 30 {
                    game.change_level(dir);
                }
                (time != 60).then_some(Menu::LevelTransition { dir, time })
            }
            unchanged => Some(unchanged),
        }
    }

    pub fn render(&self, screen: &mut Screen, game: &Game) {
        const GREY: u32 = color(0, 333, 333, 333);
        const WHITE: u32 = color(0, 555, 555, 555);
        let mut page = |title: &str, x: i32, lines: &[(i32, &str)]| {
            screen.clear(0);
            screen.text(title, x * 8 + 4, 8, WHITE);
            for &(row, line) in lines {
                screen.text(line, 4, row * 8, GREY);
            }
        };

        match self {
            Menu::Title { selected } => render_title(screen, *selected),
            Menu::Instructions { .. } => page(
                "HOW TO PLAY",
                4,
                &[
                    (3, "Move your character"),
                    (4, "with the arrow keys"),
                    (5, "press C to attack"),
                    (6, "and X to open the"),
                    (7, "inventory and to"),
                    (8, "use items."),
                    (9, "Select an item in"),
                    (10, "the inventory to"),
                    (11, "equip it."),
                    (12, "Kill the air wizard"),
                    (13, "to win the game!"),
                ],
            ),
            Menu::About { .. } => page(
                "About Minicraft",
                2,
                &[
                    (3, "Minicraft was made"),
                    (4, "by Markus Persson"),
                    (5, "For the 22'nd ludum"),
                    (6, "dare competition in"),
                    (7, "december 2011."),
                    (9, "it is dedicated to"),
                    (10, "my father. <3"),
                ],
            ),
            Menu::Inventory { selected } => {
                screen.frame("inventory", 1, 1, 12, 11);
                render_items(screen, (1, 1, 12, 11), &game.player().inventory, *selected);
            }
            Menu::Crafting { recipes, selected } => {
                render_crafting(screen, recipes, *selected, &game.player().inventory)
            }
            Menu::Chest(menu) => menu.render(screen, game),
            Menu::LevelTransition { dir, time } => {
                for x in 0..20 {
                    for y in 0..15 {
                        let dd = (y + x % 2 * 2 + x / 3) - time;
                        if dd < 0 && dd > -30 {
                            let y = if *dir > 0 { y * 8 } else { screen.h - y * 8 - 8 };
                            screen.render(x * 8, y, 0, 0, 0);
                        }
                    }
                }
            }
            Menu::Dead { .. } => render_end(screen, game, "You died! Aww!", "Press C to lose"),
            Menu::Won { .. } => render_end(screen, game, "You won! Yay!", "Press C to win"),
        }
    }
}

const TITLE_OPTIONS: [&str; 3] = ["Start game", "How to play", "About"];

fn render_title(screen: &mut Screen, selected: i32) {
    screen.clear(0);
    // The green is 8, not 10: the original wrote it 010, in octal.
    let col = color(0, 8, 131, 551);
    let xo = (screen.w - 13 * 8) / 2;
    for y in 0..2 {
        for x in 0..13 {
            screen.render(xo + x * 8, 24 + y * 8, x + (y + 6) * 32, col, 0);
        }
    }
    for (i, option) in (0..).zip(TITLE_OPTIONS) {
        let (msg, col) = if i == selected {
            (format!("> {option} <"), color(0, 555, 555, 555))
        } else {
            (option.to_string(), color(0, 222, 222, 222))
        };
        screen.text(&msg, (screen.w - msg.len() as i32 * 8) / 2, (8 + i) * 8, col);
    }
    screen.text("(Arrow keys,X and C)", 0, screen.h - 8, color(0, 111, 111, 111));
}

fn render_end(screen: &mut Screen, game: &Game, title: &str, prompt: &str) {
    screen.frame("", 1, 3, 18, 9);
    screen.text(title, 2 * 8, 4 * 8, text(555));
    let seconds = game.game_time / 60;
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let time = if hours > 0 {
        format!("{hours}h{minutes:02}m")
    } else {
        format!("{minutes}m {seconds:02}s")
    };
    screen.text("Time:", 2 * 8, 5 * 8, text(555));
    screen.text(&time, 7 * 8, 5 * 8, text(550));
    screen.text("Score:", 2 * 8, 6 * 8, text(555));
    screen.text(&game.player().score.to_string(), 8 * 8, 6 * 8, text(550));
    screen.text(prompt, 2 * 8, 8 * 8, text(333));
}

fn render_crafting(screen: &mut Screen, recipes: &[Recipe], selected: i32, inventory: &Inventory) {
    screen.frame("Have", 12, 1, 19, 3);
    screen.frame("Cost", 12, 4, 19, 11);
    screen.frame("Crafting", 0, 1, 11, 11);
    render_list(screen, (0, 1, 11, 11), recipes, selected, |recipe, screen, x, y| {
        recipe.result.render_icon(screen, x, y);
        let col = text(if recipe.can_craft { 555 } else { 222 });
        screen.text(&recipe.result.name(), x + 8, y, col);
    });

    let Some(recipe) = recipes.get(selected as usize) else { return };
    let xo = 13 * 8;
    recipe.result.render_icon(screen, xo, 2 * 8);
    screen.text(&inventory.count(&recipe.result).to_string(), xo + 8, 2 * 8, text(555));
    for (row, &(resource, needed)) in (5..).zip(&recipe.costs) {
        let has = inventory.count_resource(resource);
        let col = text(if has < needed { 222 } else { 555 });
        screen.render(xo, row * 8, resource.sprite(), resource.color(), 0);
        screen.text(&format!("{needed}/{}", has.min(99)), xo + 8, row * 8, col);
    }
}

fn render_items(screen: &mut Screen, area: (i32, i32, i32, i32), items: &Inventory, selected: i32) {
    render_list(screen, area, &items.items, selected, Item::render_inventory);
}

/// Draws a scrolling list inside a frame, given in 8x8 cells. A negative
/// selection `-n - 1` scrolls to entry `n` without showing the cursor.
fn render_list<T>(
    screen: &mut Screen,
    (x0, y0, x1, y1): (i32, i32, i32, i32),
    list: &[T],
    selected: i32,
    render: impl Fn(&T, &mut Screen, i32, i32),
) {
    let cursor = selected >= 0;
    let selected = if cursor { selected } else { -selected - 1 };
    let height = y1 - y0 - 1;
    let first = (selected - height / 2).min(list.len() as i32 - height).max(0);

    let rows = list.iter().skip(first as usize).take(height as usize);
    for (row, item) in (y0 + 1..).zip(rows) {
        render(item, screen, (x0 + 1) * 8, row * 8);
    }
    if cursor {
        let y = (selected + 1 - first + y0) * 8;
        screen.text(">", x0 * 8, y, color(5, 555, 555, 555));
        screen.text("<", x1 * 8, y, color(5, 555, 555, 555));
    }
}

impl ChestMenu {
    fn contents<'a>(&self, game: &'a Game) -> &'a Inventory {
        let chest = match self.chest {
            Some(id) => match &game.level().entity(id).kind {
                Kind::Furniture(f) => Some(f),
                _ => None,
            },
            None => match &game.player().active_item {
                Some(Item::Furniture(f)) => Some(f),
                _ => None,
            },
        };
        &chest.expect("the menu was opened on a chest").inventory
    }

    fn contents_mut<'a>(&self, game: &'a mut Game) -> &'a mut Inventory {
        let chest = match self.chest {
            Some(id) => match &mut game.level_mut().entity_mut(id).kind {
                Kind::Furniture(f) => Some(f),
                _ => None,
            },
            None => match &mut game.player_mut().active_item {
                Some(Item::Furniture(f)) => Some(f),
                _ => None,
            },
        };
        &mut chest.expect("the menu was opened on a chest").inventory
    }

    fn tick(&mut self, game: &mut Game) {
        let input = &game.input;
        let step = input.down.clicked as i32 - input.up.clicked as i32;
        let attack = input.attack.clicked;
        for (clicked, on_player) in [(input.left.clicked, false), (input.right.clicked, true)] {
            if clicked {
                self.on_player = on_player;
                std::mem::swap(&mut self.selected, &mut self.other_selected);
            }
        }

        let len = if self.on_player {
            game.player().inventory.items.len()
        } else {
            self.contents(game).items.len()
        };
        let last = len as i32 - 1;
        self.selected = wrap(self.selected.max(0).min(last) + step, len);

        if attack && len > 0 {
            let slot = self.other_selected.max(0) as usize;
            let selected = self.selected as usize;
            if self.on_player {
                let item = game.player_mut().inventory.items.remove(selected);
                self.contents_mut(game).insert(slot, item);
            } else {
                let item = self.contents_mut(game).items.remove(selected);
                game.player_mut().inventory.insert(slot, item);
            }
            self.selected = self.selected.min(last - 1);
        }
    }

    fn render(&self, screen: &mut Screen, game: &Game) {
        let hidden = -self.other_selected - 1;
        let (chest, player) =
            if self.on_player { (hidden, self.selected) } else { (self.selected, hidden) };
        if self.on_player {
            screen.set_offset(6 * 8, 0);
        }
        screen.frame("Chest", 1, 1, 12, 11);
        render_items(screen, (1, 1, 12, 11), self.contents(game), chest);
        screen.frame("inventory", 13, 1, 24, 11);
        render_items(screen, (13, 1, 24, 11), &game.player().inventory, player);
        screen.set_offset(0, 0);
    }
}
