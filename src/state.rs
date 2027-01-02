//! Application state, persistence and the engine worker bridge.
// SPDX-License-Identifier: GPL-2.0-or-later

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::actions::{
    AddDirection, CalculatorAction, InputReducer, InputState, SelectionPolicy, UndoManager,
};
use crate::engine::{CalcOutcome, CompletionItem, QalcEngine};
use crate::settings::{
    AngleUnit, DecimalSeparator, Settings,
};

// ----------------------------------------------------------------------------
// Engine worker bridge
// ----------------------------------------------------------------------------

pub enum EngineCommand {
    Configure(Settings),
    Evaluate {
        token: u64,
        item_id: u64,
        input: String,
    },
    Complete {
        token: u64,
        prefix: String,
    },
    SetAns(String),
}

pub enum EngineEvent {
    Ready,
    InitFailed,
    Evaluated {
        token: u64,
        item_id: u64,
        outcome: CalcOutcome,
    },
    Completed {
        token: u64,
        prefix: String,
        items: Vec<CompletionItem>,
    },
}

pub struct EngineClient {
    tx: Sender<EngineCommand>,
    rx: Receiver<EngineEvent>,
    pub ready: bool,
    pub failed: bool,
    pub version: String,
    next_token: u64,
    last_complete_token: u64,
}

impl EngineClient {
    pub fn spawn(initial_settings: Settings, ctx: eframe::egui::Context) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<EngineCommand>();
        let (evt_tx, evt_rx) = mpsc::channel::<EngineEvent>();
        std::thread::Builder::new()
            .name("qalculate-engine".to_string())
            .spawn(move || engine_worker(cmd_rx, evt_tx, ctx, initial_settings))
            .expect("failed to spawn engine thread");
        Self {
            tx: cmd_tx,
            rx: evt_rx,
            ready: false,
            failed: false,
            version: String::from("…"),
            next_token: 1,
            last_complete_token: 0,
        }
    }

    pub fn poll(&mut self) -> Vec<EngineEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            match &event {
                EngineEvent::Ready => self.ready = true,
                EngineEvent::InitFailed => self.failed = true,
                _ => {}
            }
            events.push(event);
        }
        events
    }

    pub fn configure(&mut self, settings: &Settings) {
        let _ = self.tx.send(EngineCommand::Configure(settings.clone()));
    }

    /// Sends an evaluation request and returns its token, or 0 if the engine is not ready.
    pub fn evaluate(&mut self, item_id: u64, input: &str) -> u64 {
        if !self.ready {
            return 0;
        }
        let token = self.next_token;
        self.next_token += 1;
        let _ = self.tx.send(EngineCommand::Evaluate {
            token,
            item_id,
            input: input.to_string(),
        });
        token
    }

    pub fn complete(&mut self, prefix: &str) -> u64 {
        if !self.ready {
            return 0;
        }
        let token = self.next_token;
        self.next_token += 1;
        self.last_complete_token = token;
        let _ = self.tx.send(EngineCommand::Complete {
            token,
            prefix: prefix.to_string(),
        });
        token
    }

    pub fn is_latest_complete(&self, token: u64) -> bool {
        token != 0 && token == self.last_complete_token
    }

    pub fn set_ans(&mut self, expression: &str) {
        if self.ready {
            let _ = self.tx.send(EngineCommand::SetAns(expression.to_string()));
        }
    }
}

fn engine_worker(
    rx: Receiver<EngineCommand>,
    tx: Sender<EngineEvent>,
    ctx: eframe::egui::Context,
    initial_settings: Settings,
) {
    let mut engine = match QalcEngine::new() {
        Some(engine) => engine,
        None => {
            let _ = tx.send(EngineEvent::InitFailed);
            ctx.request_repaint();
            return;
        }
    };
    engine.apply_settings(&initial_settings);
    let _ = tx.send(EngineEvent::Ready);
    ctx.request_repaint();

    while let Ok(cmd) = rx.recv() {
        match cmd {
            EngineCommand::Configure(settings) => {
                engine.apply_settings(&settings);
            }
            EngineCommand::Evaluate {
                token,
                item_id,
                input,
            } => {
                let outcome = engine.evaluate(&input);
                let _ = tx.send(EngineEvent::Evaluated {
                    token,
                    item_id,
                    outcome,
                });
                ctx.request_repaint();
            }
            EngineCommand::Complete { token, prefix } => {
                let items = engine.complete(&prefix);
                let _ = tx.send(EngineEvent::Completed {
                    token,
                    prefix,
                    items,
                });
                ctx.request_repaint();
            }
            EngineCommand::SetAns(expression) => {
                engine.set_ans(&expression);
            }
        }
    }
}

// ----------------------------------------------------------------------------
// Persistent model
// ----------------------------------------------------------------------------

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Calculation {
    pub id: u64,
    pub input: String,
    pub parsed: String,
    pub result: String,
    pub messages: String,
    pub is_error: bool,
    /// Token of the in-flight evaluation for this row (0 when none).
    pub pending_token: u64,
    pub pending_input: String,
}

impl Calculation {
    fn blank(id: u64) -> Self {
        Self {
            id,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedCalculation {
    pub id: u64,
    pub input: String,
    #[serde(default)]
    pub parsed: String,
    #[serde(default)]
    pub result: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedState {
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub calculations: Vec<PersistedCalculation>,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub active_id: Option<u64>,
}

impl Default for PersistedState {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            calculations: Vec::new(),
            next_id: 1,
            active_id: None,
        }
    }
}

/// Loads state, migrating the old `{settings, history}` format from earlier builds.
pub fn load_state(path: &Path) -> PersistedState {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return PersistedState::default(),
    };
    let value: serde_json::Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(_) => return PersistedState::default(),
    };
    if value.get("calculations").is_some() {
        if let Ok(mut state) = serde_json::from_value::<PersistedState>(value) {
            if state.next_id == 0 {
                state.next_id = state
                    .calculations
                    .iter()
                    .map(|c| c.id)
                    .max()
                    .unwrap_or(0)
                    + 1;
            }
            return state;
        }
        return PersistedState::default();
    }

    // Legacy state: { settings: { precision, decimal_comma, angle_unit }, history: [{expr,result}] }
    let mut state = PersistedState::default();
    if let Some(legacy_settings) = value.get("settings") {
        if legacy_settings
            .get("decimal_comma")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            state.settings.decimal_separator = DecimalSeparator::Comma;
        }
        match legacy_settings
            .get("angle_unit")
            .and_then(|v| v.as_u64())
            .unwrap_or(0)
        {
            1 => state.settings.angle_unit = AngleUnit::Degrees,
            2 => state.settings.angle_unit = AngleUnit::Gradians,
            _ => {}
        }
    }
    if let Some(history) = value.get("history").and_then(|v| v.as_array()) {
        for entry in history {
            let expr = entry
                .get("expr")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let result = entry
                .get("result")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if expr.is_empty() {
                continue;
            }
            let id = state.next_id;
            state.next_id += 1;
            state.calculations.push(PersistedCalculation {
                id,
                input: expr,
                parsed: String::new(),
                result,
            });
        }
    }
    state
}

// ----------------------------------------------------------------------------
// Runtime state
// ----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutocompleteContext {
    pub prefix: String,
    pub start: usize,
    pub end: usize,
}

pub fn autocomplete_context(input: &InputState) -> Option<AutocompleteContext> {
    let chars: Vec<char> = input.text.chars().collect();
    let end = input.bounds().0.min(chars.len());
    let mut start = end;
    while start > 0 {
        let c = chars[start - 1];
        if c.is_ascii_alphabetic() || c == '_' {
            start -= 1;
        } else {
            break;
        }
    }
    if start == end {
        None
    } else {
        Some(AutocompleteContext {
            prefix: chars[start..end].iter().collect(),
            start,
            end,
        })
    }
}

pub struct AppState {
    pub settings: Settings,
    pub calculations: Vec<Calculation>,
    pub active_id: u64,
    pub next_id: u64,
    pub execution_order: VecDeque<u64>,
    pub input: InputState,
    pub undo: UndoManager,
    pub suggestions: Vec<CompletionItem>,
    pub autocomplete_range: Option<(usize, usize)>,
    pub autocomplete_prefix: String,
    pub autocomplete_dismissed: bool,
    pub pending_complete_token: u64,
    /// Set whenever the input selection was changed outside of egui's TextEdit.
    pub selection_dirty: bool,
    /// Token of an in-flight evaluation belonging to the last submitted row.
    pub pending_ans_token: Option<(u64, u64)>,
}

fn now_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

impl AppState {
    pub fn from_persisted(mut persisted: PersistedState, engine: &mut EngineClient) -> Self {
        let mut calculations: Vec<Calculation> = persisted
            .calculations
            .drain(..)
            .map(|c| Calculation {
                id: c.id,
                input: c.input,
                parsed: c.parsed,
                result: c.result,
                messages: String::new(),
                is_error: false,
                pending_token: 0,
                pending_input: String::new(),
            })
            .collect();
        let mut next_id = persisted.next_id.max(1);
        if calculations.is_empty() {
            calculations.push(Calculation::blank(next_id));
            next_id += 1;
        }
        // Upstream: if the last persisted row has text, append a fresh blank row.
        if calculations
            .last()
            .map(|c| !c.input.trim().is_empty())
            .unwrap_or(false)
        {
            calculations.push(Calculation::blank(next_id));
            next_id += 1;
        }
        let active_id = calculations.last().map(|c| c.id).unwrap_or(1);
        let input_text = calculations
            .iter()
            .find(|c| c.id == active_id)
            .map(|c| c.input.clone())
            .unwrap_or_default();
        let input = InputState::new(input_text);
        let mut state = Self {
            settings: persisted.settings,
            calculations,
            active_id,
            next_id,
            execution_order: VecDeque::new(),
            input,
            undo: UndoManager::default(),
            suggestions: Vec::new(),
            autocomplete_range: None,
            autocomplete_prefix: String::new(),
            autocomplete_dismissed: false,
            pending_complete_token: 0,
            selection_dirty: true,
            pending_ans_token: None,
        };
        state.touch_execution_order();
        if engine.ready {
            state.request_evaluation(engine);
            state.request_autocomplete(engine, true);
        }
        state
    }

    pub fn persisted(&self) -> PersistedState {
        PersistedState {
            settings: self.settings.clone(),
            calculations: self
                .calculations
                .iter()
                .map(|c| PersistedCalculation {
                    id: c.id,
                    input: c.input.clone(),
                    parsed: c.parsed.clone(),
                    result: c.result.clone(),
                })
                .collect(),
            next_id: self.next_id,
            active_id: Some(self.active_id),
        }
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&self.persisted()) {
            let _ = std::fs::write(path, json);
        }
    }

    pub fn active_index(&self) -> Option<usize> {
        self.calculations.iter().position(|c| c.id == self.active_id)
    }

    pub fn active(&self) -> Option<&Calculation> {
        self.calculations.iter().find(|c| c.id == self.active_id)
    }

    pub fn active_mut(&mut self) -> Option<&mut Calculation> {
        self.calculations
            .iter_mut()
            .find(|c| c.id == self.active_id)
    }

    pub fn execution_order_number(&self, id: u64) -> Option<usize> {
        self.execution_order
            .iter()
            .rposition(|&entry| entry == id)
            .map(|idx| idx + 1)
    }

    fn touch_execution_order(&mut self) {
        if self.execution_order.back() != Some(&self.active_id) {
            self.execution_order.push_back(self.active_id);
        }
    }

    fn new_blank(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn clear_suggestions(&mut self) {
        self.suggestions.clear();
        self.autocomplete_range = None;
        self.autocomplete_prefix.clear();
        self.autocomplete_dismissed = false;
        self.pending_complete_token = 0;
    }

    /// Requests a fresh live evaluation of the active calculation.
    pub fn request_evaluation(&mut self, engine: &mut EngineClient) {
        let Some(item) = self.active_mut() else { return };
        let text = item.input.clone();
        if text.trim().is_empty() {
            item.parsed.clear();
            item.result.clear();
            item.messages.clear();
            item.is_error = false;
            item.pending_token = 0;
            item.pending_input.clear();
            return;
        }
        let item_id = item.id;
        let token = engine.evaluate(item_id, &text);
        item.pending_token = token;
        item.pending_input = text;
    }

    /// Requests autocomplete for the current selection prefix.
    pub fn request_autocomplete(&mut self, engine: &mut EngineClient, enabled: bool) {
        if !enabled {
            self.clear_suggestions();
            return;
        }
        if let Some(ctx) = autocomplete_context(&self.input) {
            let token = engine.complete(&ctx.prefix);
            self.pending_complete_token = token;
            self.autocomplete_prefix = ctx.prefix;
            self.autocomplete_range = Some((ctx.start, ctx.end));
            if token == 0 {
                self.suggestions.clear();
            }
            self.autocomplete_dismissed = false;
        } else {
            self.clear_suggestions();
        }
    }

    pub fn handle_engine_event(&mut self, event: EngineEvent, engine: &mut EngineClient) -> bool {
        match event {
            EngineEvent::Ready => {
                engine.configure(&self.settings);
                self.request_evaluation(engine);
                let enabled = autocomplete_context(&self.input).is_some();
                self.request_autocomplete(engine, enabled);
                true
            }
            EngineEvent::InitFailed => true,
            EngineEvent::Evaluated {
                token,
                item_id,
                outcome,
            } => {
                let mut changed = false;
                let mut submitted_result: Option<String> = None;
                if let Some(item) = self.calculations.iter_mut().find(|c| c.id == item_id) {
                    if item.pending_token == token {
                        let result = if outcome.result.trim().is_empty() && outcome.is_error {
                            outcome.messages.clone()
                        } else {
                            outcome.result.trim().to_string()
                        };
                        item.parsed = outcome.parsed;
                        item.result = result.clone();
                        item.messages = outcome.messages;
                        item.is_error = outcome.is_error;
                        item.pending_token = 0;
                        item.pending_input.clear();
                        changed = true;
                        if !outcome.is_error && !result.is_empty() {
                            submitted_result = Some(result);
                        }
                    }
                }
                if self.pending_ans_token == Some((token, item_id)) {
                    self.pending_ans_token = None;
                    if let Some(result) = submitted_result {
                        engine.set_ans(&crate::html::html_to_plain(&result));
                    }
                }
                if changed && item_id == self.active_id {
                    self.touch_execution_order();
                }
                changed
            }
            EngineEvent::Completed {
                token,
                prefix,
                items,
            } => {
                if engine.is_latest_complete(token) && token == self.pending_complete_token {
                    if prefix == self.autocomplete_prefix {
                        self.suggestions = items;
                        return true;
                    }
                }
                false
            }
        }
    }

    fn apply_input_state(
        &mut self,
        new_input: InputState,
        do_autocomplete: bool,
        engine: &mut EngineClient,
        snapshot: bool,
    ) {
        let old_text = self.input.text.clone();
        let text_changed = new_input.text != old_text;
        if snapshot && text_changed {
            let before = self.input.clone();
            self.undo.snapshot(before, now_ms());
        }
        self.input = new_input;
        self.selection_dirty = true;
        let text = self.input.text.clone();
        if let Some(item) = self.active_mut() {
            item.input = text;
        }
        if text_changed {
            self.touch_execution_order();
            self.request_evaluation(engine);
        }
        self.request_autocomplete(engine, do_autocomplete && text_changed);
    }

    fn edit_active(
        &mut self,
        transform: impl FnOnce(&InputState) -> InputState,
        do_autocomplete: bool,
        engine: &mut EngineClient,
    ) {
        let new_input = transform(&self.input);
        self.apply_input_state(new_input, do_autocomplete, engine, true);
    }

    pub fn update_input_from_text_edit(
        &mut self,
        text: String,
        anchor: usize,
        cursor: usize,
        engine: &mut EngineClient,
    ) {
        let new_input = InputState {
            text,
            anchor,
            cursor,
        };
        self.apply_input_state(new_input, true, engine, true);
    }

    pub fn select_all(&mut self) {
        self.input.select_all();
        self.selection_dirty = true;
    }

    pub fn set_cursor(&mut self, cursor: usize) {
        let len = self.input.char_len();
        let pos = cursor.min(len);
        self.input.anchor = pos;
        self.input.cursor = pos;
        self.selection_dirty = true;
    }

    pub fn handle_action(&mut self, action: CalculatorAction, engine: &mut EngineClient) {
        match action {
            CalculatorAction::InsertText { pre, post, policy, .. } => {
                self.edit_active(
                    |input| InputReducer::insert(input, &pre, &post, policy),
                    false,
                    engine,
                );
            }
            CalculatorAction::DeleteChars(n) => {
                self.edit_active(|input| InputReducer::delete(input, n), false, engine);
            }
            CalculatorAction::ClearAll => {
                self.apply_input_state(InputState::default(), false, engine, true);
            }
            CalculatorAction::SubmitCalculation => {
                self.submit(engine);
            }
            CalculatorAction::MoveCursor(n) => {
                self.edit_active(|input| InputReducer::move_cursor(input, n), false, engine);
            }
            CalculatorAction::TraverseHistory(n) => {
                if n == -1 {
                    self.undo(engine);
                } else if n == 1 {
                    self.redo(engine);
                }
            }
            CalculatorAction::StoreAsVariable(_) => {
                // Upstream's handleAction currently treats this as a no-op.
            }
            CalculatorAction::InsertDecimalSymbol => {
                let decimal = self.settings.decimal_separator_string().to_string();
                self.edit_active(
                    |input| InputReducer::insert(input, &decimal, "", SelectionPolicy::Replace),
                    false,
                    engine,
                );
            }
            CalculatorAction::InsertDivisionSymbol => {
                let sign = self.settings.division_sign_string().to_string();
                self.edit_active(
                    |input| InputReducer::insert(input, &sign, "", SelectionPolicy::Parentheses),
                    false,
                    engine,
                );
            }
            CalculatorAction::InsertMultiplicationSymbol => {
                let sign = self.settings.multiplication_sign_string().to_string();
                self.edit_active(
                    |input| InputReducer::insert(input, &sign, "", SelectionPolicy::Parentheses),
                    false,
                    engine,
                );
            }
            CalculatorAction::AddCalculation {
                reference_id,
                direction,
            } => {
                self.insert_calculation(reference_id, direction, engine);
            }
            CalculatorAction::DeleteCalculation(id) => {
                self.delete_calculation(id, engine);
            }
        }
    }

    pub fn undo(&mut self, engine: &mut EngineClient) {
        let current = self.input.clone();
        if let Some(restored) = self.undo.undo(current) {
            self.apply_input_state(restored, false, engine, false);
        }
    }

    pub fn redo(&mut self, engine: &mut EngineClient) {
        let current = self.input.clone();
        if let Some(restored) = self.undo.redo(current) {
            self.apply_input_state(restored, false, engine, false);
        }
    }

    pub fn submit(&mut self, engine: &mut EngineClient) {
        let Some(idx) = self.active_index() else { return };
        let current = self.calculations[idx].clone();

        // Feed ans from the submitted result (or from the pending evaluation when it lands).
        if current.pending_token != 0 {
            let token = current.pending_token;
            let item_id = current.id;
            self.pending_ans_token = Some((token, item_id));
        } else if !current.result.trim().is_empty() && !current.is_error {
            engine.set_ans(&crate::html::html_to_plain(&current.result));
        }

        let is_last = idx + 1 == self.calculations.len();
        if is_last {
            // Upstream creates a new row copying the submitted expression with everything
            // selected, so operators can be applied to the previous expression directly.
            let new_id = self.new_blank();
            let mut new_item = Calculation {
                id: new_id,
                input: current.input.clone(),
                parsed: current.parsed.clone(),
                result: current.result.clone(),
                messages: current.messages.clone(),
                is_error: current.is_error,
                pending_token: 0,
                pending_input: String::new(),
            };
            if new_item.input.trim().is_empty() {
                new_item = Calculation::blank(new_id);
            }
            self.calculations.push(new_item);
            let text = current.input.clone();
            self.active_id = new_id;
            let len = text.chars().count();
            self.input = InputState {
                text,
                anchor: 0,
                cursor: len,
            };
            self.selection_dirty = true;
            self.undo.clear();
            self.clear_suggestions();
            self.touch_execution_order();
            let enabled = autocomplete_context(&self.input).is_some();
            self.request_autocomplete(engine, enabled);
        } else {
            self.undo.clear();
            let next_id = self.calculations[idx + 1].id;
            self.activate_calculation(next_id, engine, false);
        }
    }

    fn activate_calculation(&mut self, id: u64, engine: &mut EngineClient, select_all: bool) {
        if !self.calculations.iter().any(|c| c.id == id) {
            return;
        }
        self.active_id = id;
        let text = self
            .calculations
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.input.clone())
            .unwrap_or_default();
        let len = text.chars().count();
        self.input = if select_all {
            InputState {
                text,
                anchor: 0,
                cursor: len,
            }
        } else {
            InputState {
                text,
                anchor: len,
                cursor: len,
            }
        };
        self.selection_dirty = true;
        self.clear_suggestions();
        self.touch_execution_order();
        self.request_evaluation(engine);
        let enabled = autocomplete_context(&self.input).is_some();
        self.request_autocomplete(engine, enabled);
    }

    pub fn change_active(&mut self, id: u64, engine: &mut EngineClient) {
        if id == self.active_id {
            return;
        }
        self.activate_calculation(id, engine, false);
    }

    pub fn delete_calculation(&mut self, id: u64, engine: &mut EngineClient) {
        let was_active = id == self.active_id;
        self.calculations.retain(|c| c.id != id);
        if self.calculations.is_empty() {
            let new_id = self.new_blank();
            self.calculations.push(Calculation::blank(new_id));
        }
        if was_active {
            // Mirrors the upstream startup/collector rule: select the last row if it is
            // empty, otherwise append a fresh blank row and select it.
            let last_needs_blank = self
                .calculations
                .last()
                .map(|c| !c.input.trim().is_empty())
                .unwrap_or(true);
            if last_needs_blank {
                let new_id = self.new_blank();
                self.calculations.push(Calculation::blank(new_id));
                self.activate_calculation(new_id, engine, false);
            } else {
                let last_id = self.calculations.last().map(|c| c.id).unwrap_or(1);
                self.activate_calculation(last_id, engine, false);
            }
        }
    }

    pub fn insert_calculation(
        &mut self,
        reference_id: u64,
        direction: AddDirection,
        engine: &mut EngineClient,
    ) {
        let Some(pos) = self
            .calculations
            .iter()
            .position(|c| c.id == reference_id)
        else {
            return;
        };
        let new_id = self.new_blank();
        let insert_at = match direction {
            AddDirection::Above => pos,
            AddDirection::Below => (pos + 1).min(self.calculations.len()),
        };
        self.calculations
            .insert(insert_at, Calculation::blank(new_id));
        self.activate_calculation(new_id, engine, false);
    }

    pub fn move_calculation(&mut self, id: u64, target_index: usize) {
        let Some(pos) = self.calculations.iter().position(|c| c.id == id) else {
            return;
        };
        if self.calculations.is_empty() {
            return;
        }
        let target = target_index.min(self.calculations.len() - 1);
        if pos == target {
            return;
        }
        let item = self.calculations.remove(pos);
        self.calculations.insert(target, item);
    }

    pub fn clear_history(&mut self, engine: &mut EngineClient) {
        let new_id = self.new_blank();
        self.calculations = vec![Calculation::blank(new_id)];
        self.active_id = new_id;
        self.input = InputState::default();
        self.selection_dirty = true;
        self.undo.clear();
        self.execution_order.clear();
        self.touch_execution_order();
        self.clear_suggestions();
        self.request_evaluation(engine);
    }

    pub fn update_settings(&mut self, settings: Settings, engine: &mut EngineClient) {
        self.settings = settings;
        engine.configure(&self.settings);
        self.request_evaluation(engine);
    }

    pub fn accept_suggestion(
        &mut self,
        index: usize,
        engine: &mut EngineClient,
    ) {
        let Some(item) = self.suggestions.get(index).cloned() else {
            return;
        };
        let Some((start, end)) = self.autocomplete_range else {
            return;
        };
        let new_input =
            InputReducer::replace_range(&self.input, start, end, &item.before, &item.after);
        self.apply_input_state(new_input, false, engine, true);
    }

    pub fn dismiss_autocomplete(&mut self) {
        self.autocomplete_dismissed = true;
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            settings: Settings::default(),
            calculations: Vec::new(),
            active_id: 0,
            next_id: 1,
            execution_order: VecDeque::new(),
            input: InputState::default(),
            undo: UndoManager::default(),
            suggestions: Vec::new(),
            autocomplete_range: None,
            autocomplete_prefix: String::new(),
            autocomplete_dismissed: false,
            pending_complete_token: 0,
            selection_dirty: false,
            pending_ans_token: None,
        }
    }
}

/// Directory helper kept in one place for Android's internal storage path.
pub fn default_storage_path(base: PathBuf) -> PathBuf {
    base
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::SelectionPolicy;

    #[test]
    fn autocomplete_context_extracts_ascii_word() {
        let input = InputState::new("2 sq");
        let ctx = autocomplete_context(&input).unwrap();
        assert_eq!(ctx.prefix, "sq");
        assert_eq!((ctx.start, ctx.end), (2, 4));
        assert!(autocomplete_context(&InputState::new("1+")).is_none());
        assert!(autocomplete_context(&InputState::new("")).is_none());
    }

    #[test]
    fn autocomplete_context_with_selection_start() {
        let input = InputState {
            text: "sqrt x".into(),
            anchor: 4,
            cursor: 6,
        };
        let ctx = autocomplete_context(&input).unwrap();
        assert_eq!(ctx.prefix, "sqrt");
        assert_eq!((ctx.start, ctx.end), (0, 4));
    }

    #[test]
    fn persisted_roundtrip() {
        let persisted = PersistedState {
            settings: Settings::default(),
            calculations: vec![PersistedCalculation {
                id: 1,
                input: "1+1".into(),
                parsed: "1+1".into(),
                result: "2".into(),
            }],
            next_id: 2,
            active_id: Some(1),
        };
        let json = serde_json::to_string(&persisted).unwrap();
        let back: PersistedState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.calculations[0].input, "1+1");
        assert_eq!(back.next_id, 2);
    }
}
