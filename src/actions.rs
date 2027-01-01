//! Calculator actions and pure input editing rules (ported from upstream InputReducer).
// SPDX-License-Identifier: GPL-2.0-or-later

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionPolicy {
    #[default]
    Replace,
    Surround,
    Parentheses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddDirection {
    Above,
    Below,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalculatorAction {
    InsertText {
        label: String,
        pre: String,
        post: String,
        policy: SelectionPolicy,
    },
    InsertMultiplicationSymbol,
    InsertDivisionSymbol,
    InsertDecimalSymbol,
    DeleteChars(i32),
    ClearAll,
    SubmitCalculation,
    MoveCursor(i32),
    TraverseHistory(i32),
    StoreAsVariable(String),
    AddCalculation {
        reference_id: u64,
        direction: AddDirection,
    },
    DeleteCalculation(u64),
}

impl CalculatorAction {
    pub fn insert_text(label: &str, text: &str) -> Self {
        Self::InsertText {
            label: label.to_string(),
            pre: text.to_string(),
            post: String::new(),
            policy: SelectionPolicy::Replace,
        }
    }

    pub fn function(label: &str, function: &str) -> Self {
        Self::InsertText {
            label: label.to_string(),
            pre: format!("{function}("),
            post: ")".to_string(),
            policy: SelectionPolicy::Surround,
        }
    }

    pub fn operator(label: &str, operator: &str) -> Self {
        Self::InsertText {
            label: label.to_string(),
            pre: operator.to_string(),
            post: String::new(),
            policy: SelectionPolicy::Parentheses,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionLabel {
    Text(String),
    Backspace,
    Return,
    ArrowLeft,
    ArrowRight,
    Undo,
    Redo,
}

impl ActionLabel {
    pub fn plain(&self) -> String {
        match self {
            Self::Text(t) => t.clone(),
            Self::Backspace => "⌫".to_string(),
            Self::Return => "↵".to_string(),
            Self::ArrowLeft => "←".to_string(),
            Self::ArrowRight => "→".to_string(),
            Self::Undo => "↶".to_string(),
            Self::Redo => "↷".to_string(),
        }
    }
}

pub fn action_label(action: &CalculatorAction, settings: &Settings) -> ActionLabel {
    match action {
        CalculatorAction::InsertText { label, .. } => ActionLabel::Text(label.clone()),
        CalculatorAction::ClearAll => ActionLabel::Text("AC".to_string()),
        CalculatorAction::DeleteChars(n) if *n < 0 => ActionLabel::Backspace,
        CalculatorAction::DeleteChars(_) => ActionLabel::Text("DEL".to_string()),
        CalculatorAction::InsertDivisionSymbol => {
            ActionLabel::Text(settings.division_sign_string().to_string())
        }
        CalculatorAction::InsertMultiplicationSymbol => {
            ActionLabel::Text(settings.multiplication_sign_string().to_string())
        }
        CalculatorAction::InsertDecimalSymbol => {
            ActionLabel::Text(settings.decimal_separator_string().to_string())
        }
        CalculatorAction::SubmitCalculation => ActionLabel::Return,
        CalculatorAction::MoveCursor(n) if *n < 0 => ActionLabel::ArrowLeft,
        CalculatorAction::MoveCursor(_) => ActionLabel::ArrowRight,
        CalculatorAction::TraverseHistory(n) if *n < 0 => ActionLabel::Undo,
        CalculatorAction::TraverseHistory(_) => ActionLabel::Redo,
        CalculatorAction::StoreAsVariable(name) => ActionLabel::Text(format!("→ {name}")),
        CalculatorAction::AddCalculation { direction, .. } => ActionLabel::Text(
            match direction {
                AddDirection::Above => "Add above",
                AddDirection::Below => "Add below",
            }
            .to_string(),
        ),
        CalculatorAction::DeleteCalculation(_) => ActionLabel::Text("Delete".to_string()),
    }
}

/// A text field value: text plus selected character range.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InputState {
    pub text: String,
    pub anchor: usize,
    pub cursor: usize,
}

impl InputState {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let len = text.chars().count();
        Self {
            text,
            anchor: len,
            cursor: len,
        }
    }

    pub fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    pub fn bounds(&self) -> (usize, usize) {
        let len = self.char_len();
        let a = self.anchor.min(len);
        let c = self.cursor.min(len);
        if a <= c {
            (a, c)
        } else {
            (c, a)
        }
    }

    pub fn collapsed(&self) -> bool {
        self.anchor == self.cursor
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.char_len();
    }

    pub fn clamp(&mut self) {
        let len = self.char_len();
        self.anchor = self.anchor.min(len);
        self.cursor = self.cursor.min(len);
    }
}

fn byte_index(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

fn char_count(s: &str) -> usize {
    s.chars().count()
}

fn split_around<'a>(text: &'a str, start: usize, end: usize) -> (&'a str, &'a str, &'a str) {
    let bs = byte_index(text, start);
    let be = byte_index(text, end);
    (&text[..bs], &text[bs..be], &text[be..])
}

/// Pure input editing functions, matching upstream `InputReducer`.
pub struct InputReducer;

impl InputReducer {
    pub fn insert(
        input: &InputState,
        pre: &str,
        post: &str,
        policy: SelectionPolicy,
    ) -> InputState {
        let (start, end) = input.bounds();
        let (before, selected, after) = split_around(&input.text, start, end);
        if selected.is_empty() {
            let new_text = format!("{before}{pre}{post}{after}");
            let pos = char_count(before) + char_count(pre);
            InputState {
                text: new_text,
                anchor: pos,
                cursor: pos,
            }
        } else {
            match policy {
                SelectionPolicy::Replace => {
                    let new_text = format!("{before}{pre}{post}{after}");
                    let pos = char_count(before) + char_count(pre);
                    InputState {
                        text: new_text,
                        anchor: pos,
                        cursor: pos,
                    }
                }
                SelectionPolicy::Surround => {
                    let new_text = format!("{before}{pre}{selected}{post}{after}");
                    let sel_start = char_count(before);
                    let sel_end = char_count(&new_text) - char_count(after);
                    InputState {
                        text: new_text,
                        anchor: sel_start,
                        cursor: sel_end,
                    }
                }
                SelectionPolicy::Parentheses => {
                    let new_text =
                        format!("{before}({selected}){pre}{post}{after}");
                    let pos = char_count(&new_text) - char_count(post) - char_count(after);
                    InputState {
                        text: new_text,
                        anchor: pos,
                        cursor: pos,
                    }
                }
            }
        }
    }

    pub fn delete(input: &InputState, n_chars: i32) -> InputState {
        let (mut start, mut end) = input.bounds();
        if start == end {
            if n_chars > 0 {
                end = (end + n_chars as usize).min(input.char_len());
            } else if n_chars < 0 {
                let n = (-n_chars) as usize;
                start = start.saturating_sub(n);
            }
        }
        let (before, _, after) = split_around(&input.text, start, end);
        let pos = char_count(before);
        InputState {
            text: format!("{before}{after}"),
            anchor: pos,
            cursor: pos,
        }
    }

    pub fn move_cursor(input: &InputState, n_chars: i32) -> InputState {
        let (_, end) = input.bounds();
        let len = input.char_len() as i64;
        let pos = ((end as i64) + n_chars as i64).clamp(0, len) as usize;
        InputState {
            text: input.text.clone(),
            anchor: pos,
            cursor: pos,
        }
    }

    pub fn replace_range(
        input: &InputState,
        start: usize,
        end: usize,
        pre: &str,
        post: &str,
    ) -> InputState {
        let len = input.char_len();
        let start = start.min(len);
        let end = end.min(len).max(start);
        let (before, _, after) = split_around(&input.text, start, end);
        let new_text = format!("{before}{pre}{post}{after}");
        let pos = char_count(before) + char_count(pre);
        InputState {
            text: new_text,
            anchor: pos,
            cursor: pos,
        }
    }

    pub fn collapse_selection_to_start(input: &InputState) -> InputState {
        if input.collapsed() {
            input.clone()
        } else {
            let (start, _) = input.bounds();
            InputState {
                text: input.text.clone(),
                anchor: start,
                cursor: start,
            }
        }
    }
}

/// Undo/redo with 400 ms grouping, ported from upstream `UndoManager`.
#[derive(Debug, Default)]
pub struct UndoManager {
    undo_stack: Vec<InputState>,
    redo_stack: Vec<InputState>,
    pending_snapshot: Option<InputState>,
    last_snapshot_ms: u128,
}

impl UndoManager {
    const GROUP_WINDOW_MS: u128 = 400;

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty() || self.pending_snapshot.is_some()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn snapshot(&mut self, before_change: InputState, now_ms: u128) {
        if now_ms.saturating_sub(self.last_snapshot_ms) > Self::GROUP_WINDOW_MS {
            if let Some(previous) = self.pending_snapshot.take() {
                self.undo_stack.push(previous);
            }
            self.pending_snapshot = Some(before_change);
        } else if self.pending_snapshot.is_none() {
            self.pending_snapshot = Some(before_change);
        }
        self.last_snapshot_ms = now_ms;
        self.redo_stack.clear();
    }

    pub fn undo(&mut self, current: InputState) -> Option<InputState> {
        if let Some(pending) = self.pending_snapshot.take() {
            self.undo_stack.push(pending);
        }
        let restored = self.undo_stack.pop()?;
        self.redo_stack.push(current);
        Some(restored)
    }

    pub fn redo(&mut self, current: InputState) -> Option<InputState> {
        let restored = self.redo_stack.pop()?;
        self.undo_stack.push(current);
        Some(restored)
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.pending_snapshot = None;
        self.last_snapshot_ms = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_into_empty_and_move() {
        let s = InputState::default();
        let s = InputReducer::insert(&s, "2", "", SelectionPolicy::Replace);
        assert_eq!(s.text, "2");
        let s = InputReducer::insert(&s, "+", "", SelectionPolicy::Replace);
        assert_eq!(s.text, "2+");
    }

    #[test]
    fn surround_selection_with_function() {
        let s = InputState {
            text: "x+1".into(),
            anchor: 0,
            cursor: 1,
        };
        let s = InputReducer::insert(&s, "sin(", ")", SelectionPolicy::Surround);
        assert_eq!(s.text, "sin(x)+1");
        assert_eq!(s.bounds(), (0, 6));
    }

    #[test]
    fn parentheses_wrap_selection_for_operator() {
        let s = InputState {
            text: "1+2".into(),
            anchor: 0,
            cursor: 3,
        };
        let s = InputReducer::insert(&s, "×", "", SelectionPolicy::Parentheses);
        assert_eq!(s.text, "(1+2)×");
        assert_eq!(s.bounds(), (6, 6));
    }

    #[test]
    fn delete_before_after_and_selection() {
        let s = InputState::new("12+3");
        let s = InputReducer::delete(&s, -1);
        assert_eq!(s.text, "12+");
        let s = InputState {
            text: "12+3".into(),
            anchor: 1,
            cursor: 3,
        };
        let s = InputReducer::delete(&s, -1);
        assert_eq!(s.text, "13");
        assert_eq!(s.bounds(), (1, 1));
    }

    #[test]
    fn move_cursor_clamps() {
        let s = InputState::new("abc");
        let s = InputReducer::move_cursor(&s, -1);
        assert_eq!(s.bounds(), (2, 2));
        let s = InputReducer::move_cursor(&s, 99);
        assert_eq!(s.bounds(), (3, 3));
    }

    #[test]
    fn replace_range_for_autocomplete() {
        let s = InputState::new("2 sq");
        let s = InputReducer::replace_range(&s, 2, 4, "sqrt(", ")");
        assert_eq!(s.text, "2 sqrt()");
        assert_eq!(s.bounds(), (7, 7));
    }

    #[test]
    fn undo_groups_and_redo() {
        let mut undo = UndoManager::default();
        let a = InputState::new("a");
        let b = InputState::new("ab");
        undo.snapshot(a.clone(), 1000);
        undo.snapshot(b.clone(), 1100);
        assert_eq!(undo.undo(b.clone()), Some(a.clone()));
        assert_eq!(undo.redo(a.clone()), Some(b.clone()));
    }
}
