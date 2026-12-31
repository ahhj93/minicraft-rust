/// The game only records which sounds to play; the front end plays them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    PlayerHurt,
    PlayerDeath,
    MonsterHurt,
    Start,
    Pickup,
    BossDeath,
    Craft,
}

impl Sound {
    /// The WAV file embedded in the executable.
    pub fn wav(self) -> &'static [u8] {
        match self {
            Sound::PlayerHurt => include_bytes!("../res/playerhurt.wav"),
            Sound::PlayerDeath => include_bytes!("../res/death.wav"),
            Sound::MonsterHurt => include_bytes!("../res/monsterhurt.wav"),
            Sound::Start => include_bytes!("../res/test.wav"),
            Sound::Pickup => include_bytes!("../res/pickup.wav"),
            Sound::BossDeath => include_bytes!("../res/bossdeath.wav"),
            Sound::Craft => include_bytes!("../res/craft.wav"),
        }
    }
}
