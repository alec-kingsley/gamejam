use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::prelude::Backend;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::{Frame, Terminal};
use terminal_games_sdk::terminal::TerminalReader;
use terminal_games_sdk::{app, terminput};

use crate::{FRAME_DURATION, rand::*};

use core::fmt;
use std::io::Write;
use std::time::Instant;
use std::{thread, time::Duration};

#[derive(Debug, Clone)]
pub struct BinaryPuzzle {
    rng: Rng,
    size: usize,
    solution: Box<[bool]>,
    mask: Box<[bool]>,
}

#[derive(Debug)]
struct UserInteraction {
    i_selected: usize,
    j_selected: usize,
    user_guesses: Box<[CellState]>,
}

#[derive(Debug, PartialEq, Copy, Clone)]
pub enum BinaryPuzzleDifficulty {
    Easy,
    Medium,
    Hard,
}

#[derive(Debug, PartialEq, Copy, Clone)]
enum CellState {
    Zero,
    One,
    Invalid,
    Unknown,
}

#[derive(Debug, PartialEq, Copy, Clone)]
enum SolveStatus {
    Success,
    OutOfGuesses,
    ReachedInvalid,
}

const RED: &'static [u8] = b"\x1b[31m";
const GREEN: &'static [u8] = b"\x1b[32m";
const BLUE: &'static [u8] = b"\x1b[34m";

const CLEAR_SCREEN: &'static [u8] = b"\x1b[2J";

const RESET: &'static [u8] = b"\x1b[0m";

impl BinaryPuzzle {
    fn get_cell_state(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> CellState {
        if i < self.size && j < self.size {
            if initialized[i * self.size + j] {
                if self.solution[i * self.size + j] {
                    CellState::One
                } else {
                    CellState::Zero
                }
            } else {
                CellState::Unknown
            }
        } else {
            CellState::Unknown
        }
    }

    fn cell_state_combine(cell_states: &[CellState]) -> CellState {
        let mut result = CellState::Unknown;
        for cell_state in cell_states.iter().copied() {
            if result != CellState::Invalid {
                result = if cell_state == CellState::One && result == CellState::Zero {
                    CellState::Invalid
                } else if cell_state == CellState::Zero && result == CellState::One {
                    CellState::Invalid
                } else if result == CellState::Unknown || cell_state == CellState::Invalid {
                    cell_state
                } else {
                    result
                }
            }
        }
        result
    }

    fn check_3_rule(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> CellState {
        let mut primary_neighbor: CellState;
        let mut secondary_neighbor: CellState;
        let mut result = CellState::Unknown;

        for dir in 0..6 {
            let di: i8 = if dir == 0 || dir == 4 {
                1
            } else if dir == 2 {
                -1
            } else {
                0
            };
            let dj: i8 = if dir == 1 || dir == 5 {
                1
            } else if dir == 3 {
                -1
            } else {
                0
            };
            let opposite = dir == 4 || dir == 5;
            primary_neighbor = self.get_cell_state(
                initialized,
                i.wrapping_add(di as usize),
                j.wrapping_add(dj as usize),
            );
            secondary_neighbor = if opposite {
                self.get_cell_state(
                    initialized,
                    i.wrapping_sub(di as usize),
                    j.wrapping_sub(dj as usize),
                )
            } else {
                self.get_cell_state(
                    initialized,
                    i.wrapping_add((2 * di) as usize),
                    j.wrapping_add((2 * dj) as usize),
                )
            };

            if primary_neighbor == secondary_neighbor && primary_neighbor != CellState::Unknown {
                let expected_result = if primary_neighbor == CellState::One {
                    CellState::Zero
                } else {
                    CellState::One
                };
                result = Self::cell_state_combine(&[result, expected_result]);
            }
        }
        result
    }

    fn check_evenness_rule(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> CellState {
        let mut row_one_ct = 0;
        let mut row_zero_ct = 0;
        let mut col_one_ct = 0;
        let mut col_zero_ct = 0;
        for k in 0..self.size {
            match self.get_cell_state(initialized, i, k) {
                CellState::One => row_one_ct += 1,
                CellState::Zero => row_zero_ct += 1,
                _ => {}
            }
            match self.get_cell_state(initialized, k, j) {
                CellState::One => col_one_ct += 1,
                CellState::Zero => col_zero_ct += 1,
                _ => {}
            }
        }

        let row_cell_state = if 2 * row_one_ct == self.size {
            CellState::Zero
        } else if 2 * row_zero_ct == self.size {
            CellState::One
        } else {
            CellState::Unknown
        };

        let col_cell_state = if 2 * col_one_ct == self.size {
            CellState::Zero
        } else if 2 * col_zero_ct == self.size {
            CellState::One
        } else {
            CellState::Unknown
        };

        Self::cell_state_combine(&[row_cell_state, col_cell_state])
    }

    fn check_uniqueness_rule(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> CellState {
        for k in 0..self.size {
            if k != i {
                let mut unique = false;
                for l in 0..self.size {
                    if l == j {
                        continue;
                    }
                    if !initialized[i * self.size + l] || !initialized[k * self.size + l] {
                        unique = true;
                        break;
                    } else if self.solution[i * self.size + l] != self.solution[k * self.size + l] {
                        unique = true;
                        break;
                    }
                }
                if !unique {
                    return CellState::Invalid;
                }
            }
            if k != j {
                let mut unique = false;
                for l in 0..self.size {
                    if l == i {
                        continue;
                    }
                    if !initialized[l * self.size + j] || !initialized[l * self.size + k] {
                        unique = true;
                        break;
                    }
                    if self.solution[l * self.size + j] != self.solution[l * self.size + k] {
                        unique = true;
                        break;
                    }
                }
                if !unique {
                    return CellState::Invalid;
                }
            }
        }
        CellState::Unknown
    }

    fn get_one_probability(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> f32 {
        let mut row_ones_needed = self.size / 2;
        let mut row_zeroes_needed = self.size / 2;
        let mut col_ones_needed = self.size / 2;
        let mut col_zeroes_needed = self.size / 2;

        for k in 0..self.size {
            if initialized[i * self.size + k] {
                if self.solution[i * self.size + k] {
                    row_ones_needed -= 1;
                } else {
                    row_zeroes_needed -= 1;
                }
            }
            if initialized[k * self.size + j] {
                if self.solution[k * self.size + j] {
                    col_ones_needed -= 1;
                } else {
                    col_zeroes_needed -= 1;
                }
            }
        }

        let one_straws = row_ones_needed * col_ones_needed;
        let zero_straws = row_zeroes_needed * col_zeroes_needed;
        (one_straws as f32) / ((one_straws + zero_straws) as f32)
    }

    fn initialization_frame(&self, initialized: Option<&Box<[bool]>>, sleep: bool) -> Vec<u8> {
        let mut frame = Vec::with_capacity(4 * self.size * self.size);

        frame.extend_from_slice(CLEAR_SCREEN);
        for i in 0..self.size {
            for j in 0..self.size {
                if !self.mask[i * self.size + j] {
                    frame.extend_from_slice(BLUE);
                    frame.extend_from_slice(b"?");
                    frame.extend_from_slice(RESET);
                    frame.extend_from_slice(b" ");
                } else if initialized == None || initialized.unwrap()[i * self.size + j] {
                    frame.extend_from_slice(GREEN);
                    if self.solution[i * self.size + j] {
                        frame.extend_from_slice(b"1");
                    } else {
                        frame.extend_from_slice(b"0");
                    };
                    frame.extend_from_slice(b" ");
                } else {
                    frame.extend_from_slice(RED);
                    frame.extend_from_slice(b"X");
                    frame.extend_from_slice(RESET);
                    frame.extend_from_slice(b" ");
                }
            }
            frame.extend_from_slice(b"\n");
        }
        frame.extend_from_slice(b"\n");
        if sleep {
            thread::sleep(Duration::from_millis(1));
        }
        frame
    }

    fn dramaticity(probability: f32) -> f32 {
        if probability < 0.5 {
            1.0 - probability
        } else {
            probability
        }
    }

    fn make_probable_guess(
        &mut self,
        initialized: &mut Box<[bool]>,
        mut allowed_guesses: usize,
    ) -> SolveStatus {
        if allowed_guesses == 0 {
            return SolveStatus::OutOfGuesses;
        }
        if allowed_guesses != std::usize::MAX {
            allowed_guesses -= 1;
        }

        let mut contender_found = false;
        let mut most_dramatic_one_probability = 0.5;
        let mut most_dramatic_i = 0;
        let mut most_dramatic_j = 0;

        for i in 0..self.size {
            for j in 0..self.size {
                if !initialized[i * self.size + j] {
                    let one_probability = self.get_one_probability(initialized, i, j);
                    if !contender_found
                        || Self::dramaticity(one_probability)
                            > Self::dramaticity(most_dramatic_one_probability)
                    {
                        contender_found = true;
                        most_dramatic_one_probability = one_probability;
                        most_dramatic_i = i;
                        most_dramatic_j = j;
                    }
                }
            }
        }

        let cell_state =
            if ((self.rng.rand() as f32) / Rng::MAX as f32) < most_dramatic_one_probability {
                CellState::One
            } else {
                CellState::Zero
            };

        self.solution[most_dramatic_i * self.size + most_dramatic_j] = cell_state == CellState::One;

        initialized[most_dramatic_i * self.size + most_dramatic_j] = true;

        if cfg!(debug_assertions) {
            if allowed_guesses == usize::MAX {
                std::io::stdout()
                    .write(
                        self.initialization_frame(Some(initialized), true)
                            .as_slice(),
                    )
                    .unwrap();
            }
        }

        let mut solve_status = self.initialize_solution(initialized, allowed_guesses);
        if solve_status != SolveStatus::Success && solve_status != SolveStatus::OutOfGuesses {
            self.solution[most_dramatic_i * self.size + most_dramatic_j] =
                cell_state != CellState::One;
            if cfg!(debug_assertions) {
                if allowed_guesses == usize::MAX {
                    std::io::stdout()
                        .write(
                            self.initialization_frame(Some(initialized), true)
                                .as_slice(),
                        )
                        .unwrap();
                }
            }
            solve_status = self.initialize_solution(initialized, allowed_guesses);
        }
        return solve_status;
    }

    fn get_expected_cell_state(&self, initialized: &Box<[bool]>, i: usize, j: usize) -> CellState {
        /* cell states according to the three rules */
        let cell_state_a: CellState;
        let cell_state_b: CellState;
        let cell_state_c: CellState;

        /* check 3-in-a-row rule */
        cell_state_a = self.check_3_rule(initialized, i, j);

        /* check half per row/column rule */
        cell_state_b = self.check_evenness_rule(initialized, i, j);

        /* check matching row/column rule */
        cell_state_c = self.check_uniqueness_rule(initialized, i, j);

        Self::cell_state_combine(&[cell_state_a, cell_state_b, cell_state_c])
    }

    fn initialize_solution(
        &mut self,
        initialized: &Box<[bool]>,
        allowed_guesses: usize,
    ) -> SolveStatus {
        let mut solve_status = SolveStatus::Success;
        let mut cell_state;
        let mut frame_initialized = initialized.clone();
        let mut updated: bool;
        let mut has_remaining_cells: bool;

        'outer: loop {
            updated = false;
            has_remaining_cells = false;
            for i in 0..self.size {
                for j in 0..self.size {
                    if !frame_initialized[i * self.size + j] {
                        cell_state = self.get_expected_cell_state(&frame_initialized, i, j);
                        if cell_state == CellState::One || cell_state == CellState::Zero {
                            self.solution[i * self.size + j] = cell_state == CellState::One;
                            frame_initialized[i * self.size + j] = true;
                            updated = true;
                            if cfg!(debug_assertions) {
                                if allowed_guesses == usize::MAX {
                                    std::io::stdout()
                                        .write(
                                            self.initialization_frame(
                                                Some(&frame_initialized),
                                                true,
                                            )
                                            .as_slice(),
                                        )
                                        .unwrap();
                                }
                            }
                        } else {
                            has_remaining_cells = true;
                            if cell_state == CellState::Invalid {
                                solve_status = SolveStatus::ReachedInvalid;
                                break 'outer;
                            }
                        }
                    }
                }
            }
            if !updated {
                break;
            }
        }

        if solve_status == SolveStatus::Success && has_remaining_cells {
            solve_status = self.make_probable_guess(&mut frame_initialized, allowed_guesses);
        }

        solve_status
    }

    fn initialize(&mut self) -> SolveStatus {
        let mut initialized = vec![false; self.size * self.size].into_boxed_slice();
        self.initialize_solution(&mut initialized, usize::MAX)
    }

    fn can_mask(&mut self, i: usize, j: usize, allowed_guesses: usize) -> bool {
        let mut fake_initialized = self.mask.clone();
        let real_solution = self.solution.clone();

        fake_initialized[i * self.size + j] = false;

        let cell_state = self.get_expected_cell_state(&fake_initialized, i, j);
        let can_mask = if (cell_state == CellState::One && real_solution[i * self.size + j])
            || (cell_state == CellState::Zero && !real_solution[i * self.size + j])
        {
            true
        } else {
            fake_initialized[i * self.size + j] = true;
            self.solution[i * self.size + j] = !real_solution[i * self.size + j];

            self.initialize_solution(&fake_initialized, allowed_guesses)
                == SolveStatus::ReachedInvalid
        };
        self.solution = real_solution;
        can_mask
    }

    fn initialize_mask(&mut self, difficulty: BinaryPuzzleDifficulty) -> bool {
        let allowed_guesses = match difficulty {
            BinaryPuzzleDifficulty::Easy => 0,
            BinaryPuzzleDifficulty::Medium => 3,
            BinaryPuzzleDifficulty::Hard => 8,
        };

        let mut contenders = vec![true; self.size * self.size];
        let mut contender_ct = self.size * self.size;

        'outer: while contender_ct > 0 {
            let mut contender_idx =
                ((self.rng.rand() as f32 / Rng::MAX as f32) * contender_ct as f32) as usize;
            for i in 0..self.size {
                for j in 0..self.size {
                    if contenders[i * self.size + j] {
                        if contender_idx == 0 {
                            contenders[i * self.size + j] = false;
                            contender_ct -= 1;

                            if !self.can_mask(i, j, allowed_guesses) {
                                continue 'outer;
                            }

                            self.mask[i * self.size + j] = false;
                            if cfg!(debug_assertions) {
                                std::io::stdout()
                                    .write(self.initialization_frame(None, true).as_slice())
                                    .unwrap();
                            }
                            continue 'outer;
                        }
                        contender_idx -= 1;
                    }
                }
            }
        }
        true
    }

    fn game_is_won(&self, user_interaction: &UserInteraction) -> bool {
        let mut game_is_won = true;
        for i in 0..self.size * self.size {
            if !self.mask[i] {
                match user_interaction.user_guesses[i] {
                    CellState::Unknown => game_is_won = false,
                    CellState::Zero => game_is_won &= !self.solution[i],
                    CellState::One => game_is_won &= self.solution[i],
                    CellState::Invalid => game_is_won = false,
                }
            }
        }
        game_is_won
    }

    fn draw_user_interaction(&self, frame: &mut Frame, user_interaction: &UserInteraction) {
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

        let cell_width = 5;
        let cell_height = 3;

        let col_constraints = (0..self.size).map(|_| Constraint::Length(cell_width));
        let row_constraints = (0..self.size).map(|_| Constraint::Length(cell_height));
        let horizontal = Layout::horizontal(col_constraints).spacing(0);
        let vertical = Layout::vertical(row_constraints).spacing(0);

        let rows = vertical.split(
            chunks[1].centered_horizontally(Constraint::Length(cell_width * self.size as u16)),
        );
        let cells = rows.iter().flat_map(|&row| horizontal.split(row).to_vec());

        let cell_border_color = if self.game_is_won(user_interaction) {
            Color::Green
        } else {
            Color::DarkGray
        };

        for (i, cell) in cells.enumerate() {
            let text = if self.mask[i] {
                if self.solution[i] { "1" } else { "0" }
            } else {
                match user_interaction.user_guesses[i] {
                    CellState::Unknown => "_",
                    CellState::Zero => "0",
                    CellState::One => "1",
                    CellState::Invalid => "?",
                }
            };
            let border =
                if i == user_interaction.i_selected * self.size + user_interaction.j_selected {
                    Block::bordered().border_type(BorderType::Double)
                } else {
                    Block::bordered().border_type(BorderType::Plain)
                };
            let styled_text = if self.mask[i] {
                Span::styled(text, Style::default().fg(Color::Cyan))
            } else {
                Span::styled(text, Style::default().fg(Color::Blue))
            };
            let widget = Paragraph::new(styled_text)
                .block(border)
                .centered()
                .style(Style::default().fg(cell_border_color));
            frame.render_widget(widget, cell);
        }
    }

    pub fn interactive<B: Backend>(
        &self,
        terminal: &mut Terminal<B>,
    ) -> Result<(), <B as Backend>::Error> {
        terminal.clear()?;

        let mut next_frame = Instant::now();

        let mut terminal_reader = TerminalReader {};
        let mut user_interaction = UserInteraction {
            i_selected: 0,
            j_selected: 0,
            user_guesses: vec![CellState::Unknown; self.size * self.size]
                .as_slice()
                .into(),
        };

        'outer: loop {
            if app::graceful_shutdown_poll() {
                break;
            }

            for event in &mut terminal_reader {
                if let Some(key_event) = event.as_key() {
                    if let terminput::key!(key_code) = key_event {
                        match key_code {
                            terminput::KeyCode::Char('q') => break 'outer,
                            terminput::KeyCode::Char('k') | terminput::KeyCode::Up => {
                                if user_interaction.i_selected == 0 {
                                    user_interaction.i_selected = self.size - 1;
                                } else {
                                    user_interaction.i_selected -= 1;
                                }
                            }
                            terminput::KeyCode::Char('j') | terminput::KeyCode::Down => {
                                if user_interaction.i_selected == self.size - 1 {
                                    user_interaction.i_selected = 0;
                                } else {
                                    user_interaction.i_selected += 1;
                                }
                            }
                            terminput::KeyCode::Char('h') | terminput::KeyCode::Left => {
                                if user_interaction.j_selected == 0 {
                                    user_interaction.j_selected = self.size - 1;
                                } else {
                                    user_interaction.j_selected -= 1;
                                }
                            }
                            terminput::KeyCode::Char('l') | terminput::KeyCode::Right => {
                                if user_interaction.j_selected == self.size - 1 {
                                    user_interaction.j_selected = 0;
                                } else {
                                    user_interaction.j_selected += 1;
                                }
                            }
                            terminput::KeyCode::Char('1') => {
                                user_interaction.user_guesses[user_interaction.i_selected
                                    * self.size
                                    + user_interaction.j_selected] = CellState::One;
                            }
                            terminput::KeyCode::Char('0') => {
                                user_interaction.user_guesses[user_interaction.i_selected
                                    * self.size
                                    + user_interaction.j_selected] = CellState::Zero;
                            }
                            terminput::KeyCode::Char(' ') => {
                                let old_cell_state = user_interaction.user_guesses[user_interaction
                                    .i_selected
                                    * self.size
                                    + user_interaction.j_selected];
                                user_interaction.user_guesses[user_interaction.i_selected
                                    * self.size
                                    + user_interaction.j_selected] = match old_cell_state {
                                    CellState::Unknown => CellState::Zero,
                                    CellState::Zero => CellState::One,
                                    CellState::One => CellState::Unknown,
                                    CellState::Invalid => CellState::Invalid,
                                };
                            }
                            _ => {}
                        }
                    }
                }
            }
            terminal.draw(|frame| {
                self.draw_user_interaction(frame, &user_interaction);
            })?;

            next_frame += FRAME_DURATION;
            if let Some(remaining) = next_frame.checked_duration_since(Instant::now()) {
                std::thread::sleep(remaining);
            }
        }
        Ok(())
    }

    pub fn new(size: usize, difficulty: BinaryPuzzleDifficulty) -> Option<Self> {
        let mut binary_puzzle = BinaryPuzzle {
            rng: Rng::new(),
            size: size,
            solution: vec![false; size * size].as_slice().into(),
            mask: vec![true; size * size].as_slice().into(),
        };

        if binary_puzzle.initialize() != SolveStatus::Success {
            return None;
        }

        if !binary_puzzle.initialize_mask(difficulty) {
            return None;
        }

        Some(binary_puzzle)
    }
}

impl fmt::Display for BinaryPuzzle {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{}",
            str::from_utf8(self.initialization_frame(None, false).as_slice()).unwrap()
        )
    }
}
