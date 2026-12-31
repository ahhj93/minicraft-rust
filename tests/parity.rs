//! Plays scripted games and compares every frame with the Java original.
//!
//! The expected hashes come from the Java sources of the original, patched
//! only so that all their `Random` objects are one seeded generator. The same
//! script then drove both versions.

use minicraft::entity::{Entity, Furniture, FurnitureKind, Kind};
use minicraft::game::{Game, HEIGHT, WIDTH};
use minicraft::input::Action;
use minicraft::item::{Item, Resource, Tool, ToolKind};
use minicraft::rng::Random;
use minicraft::tile::Tile;

const ACTIONS: [Action; 4] = [Action::Up, Action::Down, Action::Left, Action::Right];

/// The air wizard dies at once.
const WIN: i32 = 5;
/// The player dies at once.
const DIE: i32 = 6;
/// The player starts on the stairs.
const STAIRS: i32 = 7;

/// Plays `ticks` ticks and returns a hash of all frames. `level` is where to
/// play, from 0 (deepest) to 4 (sky), with cheats, or one of the scenarios
/// below. None is a plain game.
fn play(seed: i64, level: Option<i32>, ticks: i32) -> u64 {
    let mut game = Game::new(seed);
    let bot = Random::new(seed + 1000);
    let mut frame = vec![0u32; WIDTH * HEIGHT];
    let mut hash: u64 = 0xcbf29ce484222325;
    let mut mix = |v: i32| hash = (hash ^ v as u32 as u64).wrapping_mul(0x100000001b3);

    for t in 0..ticks {
        if t == 0 {
            game.input.attack.press();
        } else if let (1, Some(level)) = (t, level) {
            cheat(&mut game, &bot, level);
        } else if t > 1 {
            if bot.int(12) == 0 {
                let action = ACTIONS[bot.int(4) as usize];
                game.input.key(action).down = bot.int(3) > 0;
                game.input.key(action).press();
            }
            if bot.int(6) == 0 {
                game.input.attack.press();
            }
            if bot.int(40) == 0 {
                game.input.menu.press();
            }
            if level.is_some() && !game.in_menu() && bot.int(30) == 0 {
                // Change what the player holds, and give back some stamina.
                let player = game.player_mut();
                let items = &mut player.inventory.items;
                if !items.is_empty() {
                    let item = items.remove(bot.int(items.len() as i32) as usize);
                    items.extend(player.active_item.replace(item));
                    player.stamina = 10;
                }
            }
        }
        game.tick(true);
        game.render(t % 500 != 499, &mut frame);
        frame.iter().for_each(|&p| mix(p as i32));
        mix(game.player_entity().x);
        mix(game.player_entity().y);
        mix(game.player_mob().health);
        mix(game.player().score);
    }
    hash
}

fn cheat(game: &mut Game, bot: &Random, scenario: i32) {
    let level = match scenario {
        WIN => 4,
        DIE | STAIRS => 3,
        level => level,
    };
    for _ in level..3 {
        game.change_level(-1);
    }
    if level == 4 {
        game.change_level(1);
    }
    // Start next to something interesting.
    let mut player = game.level_mut().remove_player().unwrap();
    loop {
        let (x, y) = (bot.int(126) + 1, bot.int(126) + 1);
        let floor = matches!(game.level().tile(x, y), Tile::Grass | Tile::Dirt | Tile::Cloud);
        let border = floor && game.level().tile(x + 1, y) != game.level().tile(x, y);
        let stairs = game.level().tile(x, y) == Tile::StairsDown;
        if if scenario == STAIRS { stairs } else { border } {
            (player.x, player.y) = (x * 16 + 8, y * 16 + 8);
            break;
        }
    }
    let (x, y) = (player.x, player.y);
    game.level_mut().add(player);
    if level == 4 {
        // A second air wizard, close to the player and weakened.
        let mut wizard = Entity::air_wizard(x + 32, y);
        if let Kind::Mob(mob) = &mut wizard.kind {
            mob.health = if scenario == WIN { 0 } else { bot.int(300) + 1 };
        }
        game.level_mut().rng.int(64 * 16);
        game.level_mut().rng.int(64 * 16);
        game.level_mut().add(wizard);
    }

    game.player_mob_mut().max_health = 1_000_000;
    game.player_mob_mut().health = if scenario == DIE { 0 } else { 999_000 };
    let inventory = &mut game.player_mut().inventory;
    for resource in Resource::ALL {
        inventory.push(Item::Resource(resource, 200));
    }
    for level in [0, 4] {
        use ToolKind::*;
        for kind in [Shovel, Hoe, Sword, Pickaxe, Axe] {
            inventory.push(Item::Tool(Tool { kind, level }));
        }
    }
    use FurnitureKind::*;
    for kind in [Anvil, Chest, Oven, Furnace, Workbench, Lantern] {
        inventory.push(Item::Furniture(Furniture::new(kind)));
    }
}

/// Seed, level, ticks and expected hash.
const REFERENCE: &str = include_str!("parity.txt");

#[test]
fn frames_match_the_java_version() {
    let threads: Vec<_> = REFERENCE
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            let mut next = || fields.next().expect("four fields per line");
            let seed = next().parse().unwrap();
            let level: i32 = next().parse().unwrap();
            let ticks = next().parse().unwrap();
            let expected = next();
            std::thread::spawn(move || {
                let hash = play(seed, (level >= 0).then_some(level), ticks);
                let ok = format!("{hash:016x}") == expected;
                (!ok).then(|| format!("seed {seed}, level {level}, {ticks} ticks"))
            })
        })
        .collect();
    let failed: Vec<_> = threads.into_iter().filter_map(|t| t.join().unwrap()).collect();
    assert!(failed.is_empty(), "these games diverge from the original: {failed:#?}");
}
