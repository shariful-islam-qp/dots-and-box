//! Settings and win counts, saved in the browser between visits.

use leptos::prelude::window;
use serde::{Deserialize, Serialize};

use crate::game::{BoardSize, Difficulty, Player};

const STORAGE_KEY: &str = "dots-and-boxes";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Computer,
    Friend,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Wins {
    blue: u32,
    orange: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct WinsByMode {
    computer: Wins,
    friend: Wins,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub mode: Mode,
    pub difficulty: Difficulty,
    pub size: BoardSize,
    wins: WinsByMode,
}

impl Settings {
    /// Rounds won in the selected mode.
    pub fn wins(&self, player: Player) -> u32 {
        let wins = match self.mode {
            Mode::Computer => &self.wins.computer,
            Mode::Friend => &self.wins.friend,
        };
        match player {
            Player::Blue => wins.blue,
            Player::Orange => wins.orange,
        }
    }

    fn wins_mut(&mut self) -> &mut Wins {
        match self.mode {
            Mode::Computer => &mut self.wins.computer,
            Mode::Friend => &mut self.wins.friend,
        }
    }

    pub fn record_win(&mut self, player: Player) {
        let wins = self.wins_mut();
        match player {
            Player::Blue => wins.blue += 1,
            Player::Orange => wins.orange += 1,
        }
    }

    pub fn reset_wins(&mut self) {
        *self.wins_mut() = Wins::default();
    }

    /// Falls back to the defaults if storage is blocked, empty or corrupted.
    pub fn load() -> Self {
        storage()
            .and_then(|storage| storage.get_item(STORAGE_KEY).ok()?)
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default()
    }

    /// Storage can be unavailable in private browsing; the game still works without it.
    pub fn save(&self) {
        if let (Some(storage), Ok(json)) = (storage(), serde_json::to_string(self)) {
            let _ = storage.set_item(STORAGE_KEY, &json);
        }
    }
}

fn storage() -> Option<web_sys::Storage> {
    window().local_storage().ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_loading() {
        let mut settings = Settings {
            mode: Mode::Friend,
            difficulty: Difficulty::Hard,
            size: BoardSize::Small,
            ..Settings::default()
        };
        settings.record_win(Player::Orange);
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }

    #[test]
    fn keeps_separate_wins_for_each_mode() {
        let mut settings = Settings::default();
        settings.record_win(Player::Blue);
        settings.mode = Mode::Friend;
        assert_eq!(settings.wins(Player::Blue), 0);
        settings.record_win(Player::Blue);
        settings.reset_wins();
        settings.mode = Mode::Computer;
        assert_eq!(settings.wins(Player::Blue), 1);
    }
}
