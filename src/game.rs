//! Pure game rules and computer player. No browser access, so `cargo test` covers it.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Blue,
    Orange,
}

impl Player {
    pub fn other(self) -> Self {
        match self {
            Player::Blue => Player::Orange,
            Player::Orange => Player::Blue,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Player::Blue => "Blue",
            Player::Orange => "Orange",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    /// Takes boxes that need one more line, and is otherwise random.
    Easy,
    /// Takes every box the roll can pay for, and is otherwise random.
    #[default]
    Medium,
    /// Also avoids setting up boxes for the opponent.
    Hard,
}

/// Every size has an odd number of boxes, so a round can't end in a draw.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BoardSize {
    Small,
    Medium,
    #[default]
    Large,
}

impl BoardSize {
    /// Boxes along each side.
    pub fn boxes(self) -> usize {
        match self {
            BoardSize::Small => 3,
            BoardSize::Medium => 5,
            BoardSize::Large => 7,
        }
    }
}

/// Lines are numbered row by row: first all horizontal ones, then all vertical
/// ones. Boxes are numbered row by row too.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    size: usize,
    lines: Vec<Option<Player>>,
    boxes: Vec<Option<Player>>,
}

impl Board {
    fn new(size: usize) -> Self {
        Self {
            size,
            lines: vec![None; 2 * size * (size + 1)],
            boxes: vec![None; size * size],
        }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn box_count(&self) -> usize {
        self.boxes.len()
    }

    /// Who drew a line. None if it is free or not on this board.
    pub fn line(&self, line: usize) -> Option<Player> {
        self.lines.get(line).copied().flatten()
    }

    /// Who completed a box. None if it is open or not on this board.
    pub fn owner(&self, index: usize) -> Option<Player> {
        self.boxes.get(index).copied().flatten()
    }

    pub fn boxes_won(&self, player: Player) -> usize {
        self.boxes.iter().filter(|&&b| b == Some(player)).count()
    }

    fn free_lines(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.lines.len()).filter(|&line| self.lines[line].is_none())
    }

    fn sides(&self, index: usize) -> [usize; 4] {
        let (row, col) = (index / self.size, index % self.size);
        let top = row * self.size + col;
        let left = self.size * (self.size + 1) + row * (self.size + 1) + col;
        [top, top + self.size, left, left + 1]
    }

    /// The one or two boxes that a line is a side of.
    fn boxes_beside(&self, line: usize) -> impl Iterator<Item = usize> + use<> {
        let size = self.size;
        let horizontal = size * (size + 1);
        let boxes = if line < horizontal {
            let (row, col) = (line / size, line % size);
            [
                (row > 0).then(|| (row - 1) * size + col),
                (row < size).then(|| row * size + col),
            ]
        } else {
            let line = line - horizontal;
            let (row, col) = (line / (size + 1), line % (size + 1));
            [
                (col > 0).then(|| row * size + col - 1),
                (col < size).then(|| row * size + col),
            ]
        };
        boxes.into_iter().flatten()
    }

    /// How many sides a box still needs.
    fn missing(&self, index: usize) -> usize {
        self.sides(index)
            .into_iter()
            .filter(|&side| self.lines[side].is_none())
            .count()
    }

    /// Draws a free line and returns how many boxes it completed.
    fn draw(&mut self, line: usize, player: Player) -> usize {
        self.lines[line] = Some(player);
        let mut completed = 0;
        for index in self.boxes_beside(line) {
            if self.missing(index) == 0 {
                self.boxes[index] = Some(player);
                completed += 1;
            }
        }
        completed
    }
}

/// Each turn a player rolls the dice, then draws exactly that many lines.
/// Completing a box claims it but doesn't earn extra lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    pub board: Board,
    pub starter: Player,
    pub turn: Player,
    /// Lines the current player still has to draw. Zero means they must roll.
    pub lines_left: usize,
}

impl Round {
    pub fn new(size: BoardSize, starter: Player) -> Self {
        Self {
            board: Board::new(size.boxes()),
            starter,
            turn: starter,
            lines_left: 0,
        }
    }

    pub fn needs_roll(&self) -> bool {
        self.lines_left == 0 && !self.is_over()
    }

    /// Uses a dice roll. Returns false if it isn't time to roll.
    pub fn roll(&mut self, number: usize) -> bool {
        if !self.needs_roll() {
            return false;
        }
        // Near the end there may be fewer lines than the number rolled.
        self.lines_left = number.min(self.board.free_lines().count());
        true
    }

    /// Draws a line for the current player and returns how many boxes it
    /// completed, or None if the move isn't allowed.
    pub fn draw(&mut self, line: usize) -> Option<usize> {
        let is_free = line < self.board.line_count() && self.board.line(line).is_none();
        if self.lines_left == 0 || !is_free {
            return None;
        }
        let completed = self.board.draw(line, self.turn);
        self.lines_left -= 1;
        if self.lines_left == 0 && !self.is_over() {
            self.turn = self.turn.other();
        }
        Some(completed)
    }

    pub fn is_over(&self) -> bool {
        self.board.lines.iter().all(Option::is_some)
    }

    /// Whoever has more boxes once every line is drawn.
    pub fn winner(&self) -> Option<Player> {
        self.is_over().then(|| {
            if self.board.boxes_won(Player::Blue) > self.board.boxes_won(Player::Orange) {
                Player::Blue
            } else {
                Player::Orange
            }
        })
    }
}

/// A side of the box that is cheapest to complete, if `lines` are enough for it.
fn capturing_line(board: &Board, lines: usize) -> Option<usize> {
    let (index, _) = (0..board.box_count())
        .map(|index| (index, board.missing(index)))
        .filter(|(_, missing)| (1..=lines).contains(missing))
        .min_by_key(|&(_, missing)| missing)?;
    board
        .sides(index)
        .into_iter()
        .find(|&side| board.line(side).is_none())
}

/// The line that leaves the boxes beside it furthest from complete.
fn safest_line(board: &Board) -> Option<usize> {
    board.free_lines().max_by_key(|&line| {
        board
            .boxes_beside(line)
            .map(|index| board.missing(index))
            .min()
    })
}

/// Takes boxes while `lines` can pay for them. Returns the boxes taken and the
/// lines left over.
fn capture(board: &mut Board, player: Player, mut lines: usize) -> (usize, usize) {
    let mut taken = 0;
    while let Some(line) = capturing_line(board, lines) {
        taken += board.draw(line, player);
        lines -= 1;
    }
    (taken, lines)
}

/// Boxes `player` can expect to take on their next roll.
fn expected_captures(board: &Board, player: Player) -> f64 {
    let total: usize = (1..=6)
        .map(|roll| capture(&mut board.clone(), player, roll).0)
        .sum();
    total as f64 / 6.0
}

/// Boxes gained this turn by starting with `line`, minus what the opponent can
/// then expect to take.
fn rate_line(board: &Board, player: Player, line: usize, lines_left: usize) -> f64 {
    let mut board = board.clone();
    let first = board.draw(line, player);
    let (taken, spare) = capture(&mut board, player, lines_left - 1);
    for _ in 0..spare {
        if let Some(line) = safest_line(&board) {
            board.draw(line, player);
        }
    }
    (first + taken) as f64 - expected_captures(&board, player.other())
}

/// All lines that are equally good for the current player.
fn best_lines(round: &Round) -> Vec<usize> {
    let rated: Vec<(usize, f64)> = round
        .board
        .free_lines()
        .map(|line| {
            let rating = rate_line(&round.board, round.turn, line, round.lines_left);
            (line, rating)
        })
        .collect();
    let top = rated.iter().map(|r| r.1).fold(f64::NEG_INFINITY, f64::max);
    rated
        .into_iter()
        .filter(|&(_, rating)| top - rating < 1e-9)
        .map(|(line, _)| line)
        .collect()
}

/// Picks the current player's next line, or None if they can't draw one.
/// `random` must return values in 0..1.
pub fn choose_line(
    round: &Round,
    difficulty: Difficulty,
    mut random: impl FnMut() -> f64,
) -> Option<usize> {
    if round.lines_left == 0 {
        return None;
    }
    let capturing = match difficulty {
        Difficulty::Easy => capturing_line(&round.board, 1),
        Difficulty::Medium => capturing_line(&round.board, round.lines_left),
        Difficulty::Hard => None,
    };
    if capturing.is_some() {
        return capturing;
    }
    let options = match difficulty {
        Difficulty::Hard => best_lines(round),
        _ => round.board.free_lines().collect(),
    };
    options
        .get((random() * options.len() as f64) as usize)
        .copied()
}

/// Turns a random value in 0..1 into a dice number.
pub fn dice_number(random: f64) -> usize {
    (random * 6.0) as usize + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [BoardSize; 3] = [BoardSize::Small, BoardSize::Medium, BoardSize::Large];

    /// Small repeatable random number generator.
    fn seeded(mut state: u64) -> impl FnMut() -> f64 {
        state = state.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn play_out(
        size: BoardSize,
        starter: Player,
        blue: Difficulty,
        orange: Difficulty,
        seed: u64,
    ) -> Round {
        let mut random = seeded(seed);
        let mut round = Round::new(size, starter);
        while !round.is_over() {
            if round.needs_roll() {
                assert!(round.roll(dice_number(random())));
            }
            let difficulty = match round.turn {
                Player::Blue => blue,
                Player::Orange => orange,
            };
            let line = choose_line(&round, difficulty, &mut random).unwrap();
            assert!(round.draw(line).is_some());
        }
        round
    }

    #[test]
    fn sides_and_neighbouring_boxes_agree() {
        for size in SIZES {
            let board = Board::new(size.boxes());
            for index in 0..board.box_count() {
                for side in board.sides(index) {
                    assert!(board.boxes_beside(side).any(|b| b == index));
                }
            }
            let links: usize = (0..board.line_count())
                .map(|line| board.boxes_beside(line).count())
                .sum();
            assert_eq!(links, 4 * board.box_count());
        }
    }

    #[test]
    fn must_roll_before_drawing_and_only_once() {
        let mut round = Round::new(BoardSize::Small, Player::Blue);
        assert_eq!(round.draw(0), None);
        assert!(round.roll(3));
        assert!(!round.roll(6));
        assert_eq!(round.lines_left, 3);
    }

    #[test]
    fn turn_passes_after_exactly_the_number_rolled() {
        let mut round = Round::new(BoardSize::Small, Player::Blue);
        round.roll(2);
        round.draw(0);
        assert_eq!(round.draw(0), None, "a line can't be drawn twice");
        assert_eq!(round.turn, Player::Blue);
        round.draw(1);
        assert_eq!(round.turn, Player::Orange);
        assert!(round.needs_roll());
    }

    #[test]
    fn completing_a_box_claims_it_without_extra_lines() {
        let mut round = Round::new(BoardSize::Small, Player::Blue);
        let [top, bottom, left, right] = round.board.sides(4);
        round.roll(3);
        for line in [top, bottom, left] {
            assert_eq!(round.draw(line), Some(0));
        }
        round.roll(1);
        assert_eq!(round.draw(right), Some(1));
        assert_eq!(round.board.owner(4), Some(Player::Orange));
        assert_eq!(round.turn, Player::Blue);
        assert!(round.needs_roll());
    }

    #[test]
    fn one_line_can_complete_two_boxes() {
        let mut round = Round::new(BoardSize::Small, Player::Blue);
        let shared = round.board.sides(0)[3];
        let others: Vec<_> = [0, 1]
            .into_iter()
            .flat_map(|index| round.board.sides(index))
            .filter(|&side| side != shared)
            .collect();
        round.roll(6);
        for line in others {
            round.draw(line);
        }
        round.roll(1);
        assert_eq!(round.draw(shared), Some(2));
    }

    #[test]
    fn a_roll_is_capped_by_the_lines_that_remain() {
        let mut round = Round::new(BoardSize::Small, Player::Blue);
        for line in 0..round.board.line_count() - 2 {
            round.board.draw(line, Player::Blue);
        }
        round.roll(6);
        assert_eq!(round.lines_left, 2);
    }

    #[test]
    fn finished_rounds_have_every_box_claimed_and_a_winner() {
        for size in SIZES {
            let round = play_out(
                size,
                Player::Blue,
                Difficulty::Easy,
                Difficulty::Medium,
                size.boxes() as u64,
            );
            let blue = round.board.boxes_won(Player::Blue);
            let orange = round.board.boxes_won(Player::Orange);
            assert_eq!(blue + orange, round.board.box_count());
            assert_eq!(round.winner() == Some(Player::Blue), blue > orange);
            assert!(!round.clone().roll(1));
        }
    }

    #[test]
    fn dice_covers_one_to_six() {
        assert_eq!(dice_number(0.0), 1);
        assert_eq!(dice_number(0.5), 4);
        assert_eq!(dice_number(0.999_999), 6);
    }

    #[test]
    fn harder_computers_win_more() {
        let wins = |strong, weak| {
            (0..60)
                .filter(|&seed| {
                    let starter = if seed % 2 == 0 {
                        Player::Blue
                    } else {
                        Player::Orange
                    };
                    let round = play_out(BoardSize::Medium, starter, strong, weak, seed + 1);
                    round.winner() == Some(Player::Blue)
                })
                .count()
        };
        let medium = wins(Difficulty::Medium, Difficulty::Easy);
        let hard = wins(Difficulty::Hard, Difficulty::Medium);
        println!("Medium beat Easy {medium}/60, Hard beat Medium {hard}/60");
        assert!(medium > 36, "Medium beat Easy only {medium}/60");
        assert!(hard > 36, "Hard beat Medium only {hard}/60");
    }
}
