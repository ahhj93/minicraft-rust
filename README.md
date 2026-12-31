# Minicraft in Rust

A Rust port of Minicraft, the game Markus Persson made for Ludum Dare 22 in
December 2011. It was ported from the Java sources, and the
images and sounds in `res` are the original ones.

    cargo run --release

On Linux, sound needs the ALSA headers (`libasound2-dev` on Debian and Ubuntu).
To build without sound, add `--no-default-features`.

## Controls

| Action                   | Keys                                 |
| ------------------------ | ------------------------------------ |
| Move                     | Arrows, WASD, numeric keypad         |
| Attack, use, confirm     | C, Space, Ctrl, Insert, keypad 0     |
| Inventory, open, go back | X, Enter, Tab, Alt                   |

## Differences from the original

- Moving an item between a chest and the inventory no longer crashes when the
  slot selected on the other side does not exist any more.
- The window can be resized.
- There is no applet, and no frame rate printed to the terminal.

Everything else is meant to be identical, quirks included. `cargo test` plays
46 scripted games and compares every frame with the Java version.

## Licence

GNU General Public License version 3: see `LICENSE`.
