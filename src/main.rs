mod binary_puzzle;
mod rand;

use binary_puzzle::BinaryPuzzle;

use ratatui::{
    Frame, Terminal,
    layout::{Alignment, Constraint, Direction, Layout},
    prelude::Backend,
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, ListState, Paragraph},
};

use std::time::{Duration, Instant};

use terminal_games_sdk::{
    app,
    terminal::{TerminalGamesBackend, TerminalReader},
    terminput,
};

use crate::binary_puzzle::BinaryPuzzleDifficulty;

#[used]
static TERMINAL_GAMES_MANIFEST: &[u8] = include_bytes!("../terminal-games.json");

pub const FRAME_DURATION: Duration = Duration::from_nanos(1_000_000_000 / 60);

#[derive(Debug, PartialEq, Clone, Copy)]
enum Selector {
    BoardSize,
    Difficulty,
}

#[derive(Debug)]
struct GameChoices {
    board_size_idx_selected: usize,
    board_size_idx_hovered: usize,
    difficulty_selected: BinaryPuzzleDifficulty,
    difficulty_hovered: BinaryPuzzleDifficulty,
    selector: Selector,
}

static BOARD_SIZES: [usize; 5] = [6, 8, 10, 12, 14];

fn run_game<B: Backend>(
    size: usize,
    difficulty: BinaryPuzzleDifficulty,
    terminal: &mut Terminal<B>,
) -> Result<(), <B as Backend>::Error> {
    BinaryPuzzle::new(size, difficulty)
        .unwrap()
        .interactive(terminal)
}

fn draw_main_menu(frame: &mut Frame, game_choices: &GameChoices) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(frame.area());

    // title
    let title = Paragraph::new(Line::from(Span::raw("Binary Puzzle")))
        .block(Block::default().borders(Borders::ALL))
        .alignment(Alignment::Center);
    frame.render_widget(title, chunks[0]);

    // Board Size | Difficulty
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[1]);

    // board size selection
    let board_block = Block::default()
        .title("Board Size")
        .borders(Borders::ALL)
        .border_type(BorderType::Plain);

    let board_items: Vec<ListItem> = BOARD_SIZES
        .iter()
        .enumerate()
        .map(|(i, size)| {
            let text = if i == game_choices.board_size_idx_selected {
                format! {"[+] {}", size.to_string()}
            } else {
                format! {"[ ] {}", size.to_string()}
            };
            ListItem::new(Line::from(Span::raw(text)))
        })
        .collect();

    let mut board_state = ListState::default();

    if game_choices.selector == Selector::BoardSize {
        board_state.select(Some(game_choices.board_size_idx_hovered));
    }

    let board_list = List::new(board_items)
        .block(board_block)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_stateful_widget(board_list, cols[0], &mut board_state);

    // difficulty selection
    let difficulty_block = Block::default()
        .title("Difficulty")
        .borders(Borders::ALL)
        .border_type(BorderType::Plain);

    let difficulties = [
        (BinaryPuzzleDifficulty::Easy, "Easy"),
        (BinaryPuzzleDifficulty::Medium, "Medium"),
        (BinaryPuzzleDifficulty::Hard, "Hard"),
    ];

    let difficulty_items: Vec<ListItem> = difficulties
        .iter()
        .map(|(difficulty, label)| {
            let text = if *difficulty == game_choices.difficulty_selected {
                format! {"[+] {}", *label}
            } else {
                format! {"[ ] {}", *label}
            };
            ListItem::new(Line::from(Span::raw(text)))
        })
        .collect();

    let mut difficulty_state = ListState::default();

    if game_choices.selector == Selector::Difficulty {
        let hovered_idx = match game_choices.difficulty_hovered {
            BinaryPuzzleDifficulty::Easy => 0,
            BinaryPuzzleDifficulty::Medium => 1,
            BinaryPuzzleDifficulty::Hard => 2,
        };
        difficulty_state.select(Some(hovered_idx));
    }

    let difficulty_list = List::new(difficulty_items)
        .block(difficulty_block)
        .highlight_style(Style::default().add_modifier(Modifier::REVERSED));

    frame.render_stateful_widget(difficulty_list, cols[1], &mut difficulty_state);
}

fn main_menu() -> std::io::Result<()> {
    let mut terminal = Terminal::new(TerminalGamesBackend::new(std::io::stdout()))?;
    terminal.clear()?;

    let mut terminal_reader = TerminalReader {};
    let mut next_frame = Instant::now();

    let mut game_choices = GameChoices {
        board_size_idx_selected: 2,
        board_size_idx_hovered: 2,
        difficulty_selected: BinaryPuzzleDifficulty::Medium,
        difficulty_hovered: BinaryPuzzleDifficulty::Medium,
        selector: Selector::BoardSize,
    };

    let mut game_begin = false;

    'outer: loop {
        if app::graceful_shutdown_poll() {
            break;
        }

        if game_begin {
            run_game(
                BOARD_SIZES[game_choices.board_size_idx_selected],
                game_choices.difficulty_selected,
                &mut terminal,
            )?;
            game_begin = false;
        }

        for event in &mut terminal_reader {
            if let Some(key_event) = event.as_key() {
                if let terminput::key!(key_code) = key_event {
                    match key_code {
                        terminput::KeyCode::Char('q') => break 'outer,
                        terminput::KeyCode::Char('h')
                        | terminput::KeyCode::Char('l')
                        | terminput::KeyCode::Left
                        | terminput::KeyCode::Right => {
                            game_choices.selector = if game_choices.selector == Selector::Difficulty
                            {
                                Selector::BoardSize
                            } else {
                                Selector::Difficulty
                            }
                        }
                        terminput::KeyCode::Char('j') | terminput::KeyCode::Down => {
                            if game_choices.selector == Selector::BoardSize {
                                game_choices.board_size_idx_hovered += 1;
                                game_choices.board_size_idx_hovered %= BOARD_SIZES.len();
                            } else {
                                game_choices.difficulty_hovered = match game_choices
                                    .difficulty_hovered
                                {
                                    BinaryPuzzleDifficulty::Easy => BinaryPuzzleDifficulty::Medium,
                                    BinaryPuzzleDifficulty::Medium => BinaryPuzzleDifficulty::Hard,
                                    BinaryPuzzleDifficulty::Hard => BinaryPuzzleDifficulty::Easy,
                                }
                            }
                        }
                        terminput::KeyCode::Char('k') | terminput::KeyCode::Up => {
                            if game_choices.selector == Selector::BoardSize {
                                game_choices.board_size_idx_hovered =
                                    if game_choices.board_size_idx_hovered == 0 {
                                        BOARD_SIZES.len() - 1
                                    } else {
                                        game_choices.board_size_idx_hovered - 1
                                    };
                            } else {
                                game_choices.difficulty_hovered = match game_choices
                                    .difficulty_hovered
                                {
                                    BinaryPuzzleDifficulty::Easy => BinaryPuzzleDifficulty::Hard,
                                    BinaryPuzzleDifficulty::Medium => BinaryPuzzleDifficulty::Easy,
                                    BinaryPuzzleDifficulty::Hard => BinaryPuzzleDifficulty::Medium,
                                }
                            }
                        }
                        terminput::KeyCode::Char(' ') => {
                            if game_choices.selector == Selector::Difficulty {
                                game_choices.difficulty_selected = game_choices.difficulty_hovered;
                            } else {
                                game_choices.board_size_idx_selected =
                                    game_choices.board_size_idx_hovered;
                            }
                        }
                        terminput::KeyCode::Enter => {
                            game_begin = true;
                        }
                        _ => {}
                    }
                }
            }
        }

        terminal.draw(|frame| {
            draw_main_menu(frame, &game_choices);
        })?;

        next_frame += FRAME_DURATION;
        if let Some(remaining) = next_frame.checked_duration_since(Instant::now()) {
            std::thread::sleep(remaining);
        }
    }
    Ok(())
}

fn main() -> std::io::Result<()> {
    if cfg!(debug_assertions) {
        BinaryPuzzle::new(20, binary_puzzle::BinaryPuzzleDifficulty::Hard);
        Ok(())
    } else {
        main_menu()
    }
}
