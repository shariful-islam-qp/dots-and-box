mod browser;
mod game;
mod settings;

use std::time::Duration;

use game::{BoardSize, Difficulty, Player, Round, choose_line, dice_number};
use leptos::{ev, prelude::*};
use settings::{Mode, Settings};

const HUMAN: Player = Player::Blue;
const COMPUTER: Player = Player::Orange;
const COMPUTER_DELAY: Duration = Duration::from_millis(550);
/// Matches the transition of `.cube` in styles.css.
const ROLL_TIME: Duration = Duration::from_millis(900);

/// Distance between dots in the board drawing.
const GAP: usize = 100;

fn main() {
    browser::register_service_worker();
    mount_to_body(App);
}

#[derive(Clone, Copy)]
struct Dice {
    number: usize,
    /// Rolls so far, so that every roll spins the dice further.
    rolls: usize,
    rolling: bool,
}

/// Everything that changes while playing, and the actions that change it.
#[derive(Clone, Copy)]
struct Game {
    settings: RwSignal<Settings>,
    round: RwSignal<Round>,
    dice: RwSignal<Dice>,
    /// The next step that happens by itself: the dice landing or a computer move.
    timer: StoredValue<Option<TimeoutHandle>>,
}

impl Game {
    fn new() -> Self {
        let settings = Settings::load();
        Self {
            settings: RwSignal::new(settings),
            round: RwSignal::new(Round::new(settings.size, HUMAN)),
            dice: RwSignal::new(Dice {
                number: 1,
                rolls: 0,
                rolling: false,
            }),
            timer: StoredValue::new(None),
        }
    }

    fn vs_computer(self) -> bool {
        self.settings.with(|s| s.mode) == Mode::Computer
    }

    fn is_computers_turn(self) -> bool {
        self.vs_computer() && self.round.with(|r| r.turn == COMPUTER && !r.is_over())
    }

    fn can_roll(self) -> bool {
        self.round.with(Round::needs_roll) && !self.is_computers_turn()
    }

    fn can_draw(self) -> bool {
        self.round.with(|r| r.lines_left > 0)
            && !self.dice.with(|d| d.rolling)
            && !self.is_computers_turn()
    }

    fn schedule(self, delay: Duration, step: impl FnOnce() + 'static) {
        self.cancel_timer();
        self.timer
            .set_value(set_timeout_with_handle(step, delay).ok());
    }

    fn cancel_timer(self) {
        if let Some(timer) = self.timer.get_value() {
            timer.clear();
        }
        self.timer.set_value(None);
    }

    fn start_round(self, starter: Player) {
        self.cancel_timer();
        self.dice.update(|d| d.rolling = false);
        let size = self.settings.with_untracked(|s| s.size);
        self.round.set(Round::new(size, starter));
        self.queue_computer();
    }

    /// Restarts the round, or starts the next one if it has finished.
    fn next_round(self) {
        // Alternate who goes first after a finished round, to keep things fair.
        let starter = self.round.with_untracked(|r| {
            if r.is_over() {
                r.starter.other()
            } else {
                r.starter
            }
        });
        self.start_round(starter);
    }

    fn change_settings(self, change: impl FnOnce(&mut Settings)) {
        self.settings.update(change);
        self.start_round(HUMAN);
    }

    fn tap_dice(self) {
        if untrack(move || self.can_roll()) {
            self.roll();
        }
    }

    fn tap_line(self, line: usize) {
        if untrack(move || self.can_draw()) {
            self.draw(line);
        }
    }

    fn roll(self) {
        let number = dice_number(js_sys::Math::random());
        if self.round.try_update(|r| r.roll(number)) != Some(true) {
            return;
        }
        self.dice.update(|d| {
            d.number = number;
            d.rolls += 1;
            d.rolling = true;
        });
        browser::vibrate(30);
        self.schedule(ROLL_TIME, move || {
            self.dice.update(|d| d.rolling = false);
            self.queue_computer();
        });
    }

    fn draw(self, line: usize) {
        let Some(completed) = self.round.try_update(|r| r.draw(line)).flatten() else {
            return;
        };
        match self.round.with_untracked(Round::winner) {
            Some(winner) => {
                self.settings.update(|s| s.record_win(winner));
                browser::vibrate(80);
            }
            None => browser::vibrate(if completed > 0 { 40 } else { 12 }),
        }
        self.queue_computer();
    }

    /// Lets the computer roll or draw its next line, if it is its turn.
    fn queue_computer(self) {
        if !untrack(move || self.is_computers_turn()) {
            return;
        }
        self.schedule(COMPUTER_DELAY, move || {
            if self.round.with_untracked(Round::needs_roll) {
                self.roll();
                return;
            }
            let difficulty = self.settings.with_untracked(|s| s.difficulty);
            let line = self
                .round
                .with_untracked(|r| choose_line(r, difficulty, js_sys::Math::random));
            if let Some(line) = line {
                self.draw(line);
            }
        });
    }

    fn name(self, player: Player) -> &'static str {
        match (self.vs_computer(), player) {
            (true, HUMAN) => "You",
            (true, _) => "Computer",
            (false, _) => player.as_str(),
        }
    }

    fn status(self) -> String {
        let (turn, lines_left, winner) = self.round.with(|r| (r.turn, r.lines_left, r.winner()));
        if let Some(winner) = winner {
            let boxes = |player| self.round.with(|r| r.board.boxes_won(player));
            let name = self.name(winner);
            let verb = if name == "You" { "win" } else { "wins" };
            return format!(
                "{name} {verb} {} to {}!",
                boxes(winner),
                boxes(winner.other())
            );
        }
        let dice = self.dice.get();
        if dice.rolling {
            return "Rolling…".into();
        }
        match (lines_left, self.name(turn)) {
            (0, "You") => "Your turn: roll the dice".into(),
            (0, "Computer") => "Computer's turn".into(),
            (0, name) => format!("{name}: roll the dice"),
            (1, name) => format!("{name} rolled {}: 1 line left", dice.number),
            (left, name) => format!("{name} rolled {}: {left} lines left", dice.number),
        }
    }

    /// The player the status is about, which sets its colour.
    fn status_player(self) -> &'static str {
        self.round.with(|r| r.winner().unwrap_or(r.turn).as_str())
    }
}

#[component]
fn App() -> impl IntoView {
    let game = Game::new();
    Effect::new(move || game.settings.with(Settings::save));

    let can_install = RwSignal::new(browser::can_install());
    window_event_listener(
        ev::Custom::<web_sys::Event>::new("installchange"),
        move |_| {
            can_install.set(browser::can_install());
        },
    );

    view! {
        <main data-player=move || game.status_player()>
            <h1>"Dots and Boxes"</h1>
            <Options game/>
            <ScoreBoard game/>
            <div class="turn">
                <DiceButton game/>
                <p id="status" role="status">{move || game.status()}</p>
            </div>
            <BoardView game/>

            <div class="actions">
                <button
                    type="button"
                    class:primary=move || game.round.with(Round::is_over)
                    on:click=move |_| game.next_round()
                >
                    {move || {
                        if game.round.with(Round::is_over) { "Play again" } else { "Restart round" }
                    }}
                </button>
                <button
                    type="button"
                    on:click=move |_| game.settings.update(Settings::reset_wins)
                >
                    "Reset wins"
                </button>
            </div>

            <Show when=move || can_install.get()>
                <button type="button" on:click=|_| browser::show_install_prompt()>
                    "Install app"
                </button>
            </Show>
            {browser::needs_ios_install_hint().then(|| view! {
                <p id="ios-hint">
                    "To install: tap " <strong>"Share"</strong> ", then "
                    <strong>"Add to Home Screen"</strong> "."
                </p>
            })}
        </main>
    }
}

/// Folded away while playing, to leave room for the board.
#[component]
fn Options(game: Game) -> impl IntoView {
    let summary = move || {
        let settings = game.settings.get();
        let size = settings.size.boxes();
        let opponent = match (settings.mode, settings.difficulty) {
            (Mode::Friend, _) => "2 Players",
            (Mode::Computer, Difficulty::Easy) => "vs Computer (Easy)",
            (Mode::Computer, Difficulty::Medium) => "vs Computer (Medium)",
            (Mode::Computer, Difficulty::Hard) => "vs Computer (Hard)",
        };
        format!("{opponent}, {size} × {size}")
    };
    view! {
        <details class="options">
            <summary>{summary}</summary>
            <Picker
                name="mode"
                legend="Opponent"
                options=&[(Mode::Computer, "vs Computer"), (Mode::Friend, "2 Players")]
                selected=move || game.settings.with(|s| s.mode)
                on_select=move |mode| game.change_settings(|s| s.mode = mode)
            />
            <Show when=move || game.vs_computer()>
                <Picker
                    name="difficulty"
                    legend="Difficulty"
                    options=&[
                        (Difficulty::Easy, "Easy"),
                        (Difficulty::Medium, "Medium"),
                        (Difficulty::Hard, "Hard"),
                    ]
                    selected=move || game.settings.with(|s| s.difficulty)
                    on_select=move |difficulty| {
                        game.change_settings(|s| s.difficulty = difficulty)
                    }
                />
            </Show>
            <Picker
                name="size"
                legend="Board size"
                options=&[
                    (BoardSize::Small, "3 × 3"),
                    (BoardSize::Medium, "5 × 5"),
                    (BoardSize::Large, "7 × 7"),
                ]
                selected=move || game.settings.with(|s| s.size)
                on_select=move |size| game.change_settings(|s| s.size = size)
            />
            <p class="hint">"Changing an option starts a new round."</p>
        </details>
    }
}

/// A row of radio buttons styled as a segmented control.
#[component]
fn Picker<T, S, F>(
    name: &'static str,
    legend: &'static str,
    options: &'static [(T, &'static str)],
    selected: S,
    on_select: F,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
    S: Fn() -> T + Copy + Send + Sync + 'static,
    F: Fn(T) + Copy + Send + Sync + 'static,
{
    let choices = options.iter().map(|&(value, label)| {
        view! {
            <label>
                <input
                    type="radio"
                    name=name
                    prop:checked=move || selected() == value
                    on:change=move |_| on_select(value)
                />
                <span>{label}</span>
            </label>
        }
    });
    view! {
        <fieldset class="segmented">
            <legend>{legend}</legend>
            {choices.collect_view()}
        </fieldset>
    }
}

#[component]
fn ScoreBoard(game: Game) -> impl IntoView {
    let score = move |player: Player| {
        view! {
            <div data-player=player.as_str()>
                <dt>{move || game.name(player)}</dt>
                <dd class="boxes">{move || game.round.with(|r| r.board.boxes_won(player))}</dd>
                <dd class="wins">
                    {move || match game.settings.with(|s| s.wins(player)) {
                        1 => "1 win".to_string(),
                        wins => format!("{wins} wins"),
                    }}
                </dd>
            </div>
        }
    };
    view! { <dl class="scores">{score(Player::Blue)} {score(Player::Orange)}</dl> }
}

#[component]
fn DiceButton(game: Game) -> impl IntoView {
    // Turns the rolled side of the cube to the front. Sides are placed in styles.css.
    let transform = move || {
        let dice = game.dice.get();
        let (x, y) = match dice.number {
            1 => (0, 0),
            2 => (-90, 0),
            3 => (0, -90),
            4 => (0, 90),
            5 => (90, 0),
            _ => (0, 180),
        };
        let spin = 360 * dice.rolls as i32;
        format!("rotateX({}deg) rotateY({}deg)", spin + x, spin + y)
    };
    view! {
        <button
            type="button"
            id="dice"
            aria-label="Roll the dice"
            aria-disabled=move || (!game.can_roll()).to_string()
            on:click=move |_| game.tap_dice()
        >
            <span class="cube" style:transform=transform>
                {(1..=6).map(|number| view! { <DiceSide number/> }).collect_view()}
            </span>
        </button>
    }
}

#[component]
fn DiceSide(number: usize) -> impl IntoView {
    // Positions in a 3 by 3 grid.
    let pips: &[usize] = match number {
        1 => &[4],
        2 => &[2, 6],
        3 => &[2, 4, 6],
        4 => &[0, 2, 6, 8],
        5 => &[0, 2, 4, 6, 8],
        _ => &[0, 2, 3, 5, 6, 8],
    };
    let pips = pips.iter().map(|pip| {
        let (x, y) = (25 + pip % 3 * 25, 25 + pip / 3 * 25);
        view! { <circle cx=x cy=y r="9"/> }
    });
    view! {
        <svg viewBox="0 0 100 100" class=format!("side side-{number}") aria-hidden="true">
            {pips.collect_view()}
        </svg>
    }
}

#[component]
fn BoardView(game: Game) -> impl IntoView {
    let size = Memo::new(move |_| game.round.with(|r| r.board.size()));
    move || {
        let size = size.get();
        let (lines, boxes) = game
            .round
            .with_untracked(|r| (r.board.line_count(), r.board.box_count()));
        let dots = (0..=size).flat_map(|row| {
            (0..=size).map(move |col| {
                view! { <circle class="dot" cx=col * GAP cy=row * GAP r="8"/> }
            })
        });
        let length = size * GAP + 30;
        view! {
            <svg
                id="board"
                role="group"
                aria-label="Game board"
                viewBox=format!("-15 -15 {length} {length}")
                class:active=move || game.can_draw()
            >
                {(0..boxes).map(|index| view! { <BoxView game index size/> }).collect_view()}
                {(0..lines).map(|line| view! { <LineView game line size/> }).collect_view()}
                {dots.collect_view()}
            </svg>
        }
    }
}

/// A claimed box gets a diagonal, as on paper: one direction for each player.
#[component]
fn BoxView(game: Game, index: usize, size: usize) -> impl IntoView {
    let owner = Memo::new(move |_| game.round.with(|r| r.board.owner(index)));
    let (x, y) = (index % size * GAP, index / size * GAP);
    move || {
        owner.get().map(|player| {
            let diagonal = match player {
                Player::Blue => format!("M{} {}l60 -60", x + 20, y + 80),
                Player::Orange => format!("M{} {}l60 60", x + 20, y + 20),
            };
            view! {
                <g class="box" data-player=player.as_str()>
                    <rect x=x y=y width=GAP height=GAP/>
                    <path pathLength="1" d=diagonal/>
                </g>
            }
        })
    }
}

#[component]
fn LineView(game: Game, line: usize, size: usize) -> impl IntoView {
    let owner = Memo::new(move |_| game.round.with(|r| r.board.line(line)));
    let is_free = move || owner.get().is_none();

    let horizontal = size * (size + 1);
    let is_horizontal = line < horizontal;
    let (row, col) = if is_horizontal {
        (line / size, line % size)
    } else {
        (
            (line - horizontal) / (size + 1),
            (line - horizontal) % (size + 1),
        )
    };
    let start = format!("M{} {}", col * GAP, row * GAP);
    let half = GAP / 2;
    // The tap area is a diamond reaching to the middle of the boxes on both
    // sides, so that together the lines cover the whole board.
    let (kind, stroke, area) = if is_horizontal {
        (
            "Horizontal",
            format!("{start}h{GAP}"),
            format!("{start}l{half} -{half} {half} {half} -{half} {half}z"),
        )
    } else {
        (
            "Vertical",
            format!("{start}v{GAP}"),
            format!("{start}l{half} {half} -{half} {half} -{half} -{half}z"),
        )
    };
    let label = move || {
        let state = owner.get().map_or("free", Player::as_str);
        format!("{kind} line, row {}, column {}, {state}", row + 1, col + 1)
    };

    view! {
        <g
            class="line"
            class:free=is_free
            role="button"
            aria-label=label
            aria-disabled=move || (!is_free()).to_string()
            tabindex=move || if is_free() { "0" } else { "-1" }
            data-player=move || owner.get().map(Player::as_str)
            on:click=move |_| game.tap_line(line)
            on:keydown=move |event| {
                if matches!(event.key().as_str(), "Enter" | " ") {
                    event.prevent_default();
                    game.tap_line(line);
                }
            }
        >
            <path class="area" d=area/>
            <path class="stroke" pathLength="1" d=stroke/>
        </g>
    }
}
