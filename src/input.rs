#[derive(Default)]
pub struct Key {
    presses: u32,
    absorbs: u32,
    /// Whether the key is held.
    pub down: bool,
    /// Whether a press is being handled this tick.
    pub clicked: bool,
}

impl Key {
    /// Queues a press; each tick consumes one.
    pub fn press(&mut self) {
        self.presses += 1;
    }

    fn tick(&mut self) {
        self.clicked = self.absorbs < self.presses;
        if self.clicked {
            self.absorbs += 1;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Attack,
    Menu,
}

#[derive(Default)]
pub struct Input {
    pub up: Key,
    pub down: Key,
    pub left: Key,
    pub right: Key,
    pub attack: Key,
    pub menu: Key,
}

impl Input {
    pub fn key(&mut self, action: Action) -> &mut Key {
        match action {
            Action::Up => &mut self.up,
            Action::Down => &mut self.down,
            Action::Left => &mut self.left,
            Action::Right => &mut self.right,
            Action::Attack => &mut self.attack,
            Action::Menu => &mut self.menu,
        }
    }

    fn keys(&mut self) -> [&mut Key; 6] {
        [
            &mut self.up,
            &mut self.down,
            &mut self.left,
            &mut self.right,
            &mut self.attack,
            &mut self.menu,
        ]
    }

    pub fn release_all(&mut self) {
        for key in self.keys() {
            key.down = false;
        }
    }

    pub fn tick(&mut self) {
        for key in self.keys() {
            key.tick();
        }
    }
}
