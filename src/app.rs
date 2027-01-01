//! Egui-based calculator UI for Qalculate! (Rust rebuild).

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, RichText, Sense, Stroke,
    StrokeKind, Vec2,
};
use serde::{Deserialize, Serialize};

use crate::engine::{CalcOutcome, QalcEngine};

// ----------------------------------------------------------------------------
// Persistence
// ----------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub precision: i32,
    pub decimal_comma: bool,
    /// 0 = radians, 1 = degrees, 2 = gradians
    pub angle_unit: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            precision: 12,
            decimal_comma: false,
            angle_unit: 0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub expr: String,
    pub result: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Persisted {
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    history: Vec<HistoryEntry>,
}

// ----------------------------------------------------------------------------
// Background calculation thread
// ----------------------------------------------------------------------------

pub enum Command {
    Configure(Settings),
    Calculate { id: u64, expr: String },
}

pub enum Response {
    Ready(String),
    InitFailed,
    Result { id: u64, outcome: CalcOutcome },
}

fn apply_settings(engine: &mut QalcEngine, settings: &Settings) {
    engine.set_precision(settings.precision);
    engine.set_decimal_comma(settings.decimal_comma);
    engine.set_angle_unit(settings.angle_unit);
}

fn engine_worker(
    rx: Receiver<Command>,
    tx: Sender<Response>,
    ctx: egui::Context,
    initial: Settings,
) {
    let mut engine = match QalcEngine::new() {
        Some(e) => e,
        None => {
            let _ = tx.send(Response::InitFailed);
            ctx.request_repaint();
            return;
        }
    };
    apply_settings(&mut engine, &initial);
    let _ = tx.send(Response::Ready(QalcEngine::library_version()));
    ctx.request_repaint();

    while let Ok(cmd) = rx.recv() {
        match cmd {
            Command::Configure(settings) => apply_settings(&mut engine, &settings),
            Command::Calculate { id, expr } => {
                let outcome = engine.calculate(&expr);
                let _ = tx.send(Response::Result { id, outcome });
                ctx.request_repaint();
            }
        }
    }
}

// ----------------------------------------------------------------------------
// Keypad definition
// ----------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum KeyStyle {
    Digit,
    Operator,
    Function,
    Danger,
    Equals,
}

#[derive(Clone, Copy)]
enum KeyAction {
    Insert(&'static str),
    Backspace,
    Clear,
    Equals,
}

struct KeyDef {
    label: &'static str,
    action: KeyAction,
    style: KeyStyle,
}

const fn key(label: &'static str, action: KeyAction, style: KeyStyle) -> KeyDef {
    KeyDef {
        label,
        action,
        style,
    }
}

const KEYPAD: [[KeyDef; 5]; 6] = [
    [
        key("(", KeyAction::Insert("("), KeyStyle::Function),
        key(")", KeyAction::Insert(")"), KeyStyle::Function),
        key("xʸ", KeyAction::Insert("^"), KeyStyle::Function),
        key("√", KeyAction::Insert("sqrt("), KeyStyle::Function),
        key("π", KeyAction::Insert("pi"), KeyStyle::Function),
    ],
    [
        key("sin", KeyAction::Insert("sin("), KeyStyle::Function),
        key("cos", KeyAction::Insert("cos("), KeyStyle::Function),
        key("tan", KeyAction::Insert("tan("), KeyStyle::Function),
        key("ln", KeyAction::Insert("ln("), KeyStyle::Function),
        key("log", KeyAction::Insert("log("), KeyStyle::Function),
    ],
    [
        key("7", KeyAction::Insert("7"), KeyStyle::Digit),
        key("8", KeyAction::Insert("8"), KeyStyle::Digit),
        key("9", KeyAction::Insert("9"), KeyStyle::Digit),
        key("÷", KeyAction::Insert(" / "), KeyStyle::Operator),
        key("⌫", KeyAction::Backspace, KeyStyle::Operator),
    ],
    [
        key("4", KeyAction::Insert("4"), KeyStyle::Digit),
        key("5", KeyAction::Insert("5"), KeyStyle::Digit),
        key("6", KeyAction::Insert("6"), KeyStyle::Digit),
        key("×", KeyAction::Insert(" * "), KeyStyle::Operator),
        key("C", KeyAction::Clear, KeyStyle::Danger),
    ],
    [
        key("1", KeyAction::Insert("1"), KeyStyle::Digit),
        key("2", KeyAction::Insert("2"), KeyStyle::Digit),
        key("3", KeyAction::Insert("3"), KeyStyle::Digit),
        key("−", KeyAction::Insert(" - "), KeyStyle::Operator),
        key("%", KeyAction::Insert("%"), KeyStyle::Operator),
    ],
    [
        key("0", KeyAction::Insert("0"), KeyStyle::Digit),
        key(".", KeyAction::Insert("."), KeyStyle::Digit),
        key("e", KeyAction::Insert("e"), KeyStyle::Function),
        key("+", KeyAction::Insert(" + "), KeyStyle::Operator),
        key("=", KeyAction::Equals, KeyStyle::Equals),
    ],
];

/// Tokens removed as a whole by backspace.
const TOKENS: &[&str] = &[
    "sqrt(", "sin(", "cos(", "tan(", "ln(", "log(", "pi", "e", "ans",
];

// ----------------------------------------------------------------------------
// App
// ----------------------------------------------------------------------------

pub struct QalculateApp {
    input: String,
    outcome: Option<CalcOutcome>,
    pending: bool,
    history: Vec<HistoryEntry>,
    settings: Settings,
    show_settings: bool,
    show_history: bool,
    version: String,
    engine_ready: bool,
    engine_failed: bool,

    tx: Sender<Command>,
    rx: Receiver<Response>,
    next_id: u64,
    last_id: u64,

    storage_path: Option<PathBuf>,
    copied_flash: Option<std::time::Instant>,
}

impl QalculateApp {
    pub fn new(cc: &eframe::CreationContext<'_>, storage_path: Option<PathBuf>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let persisted: Persisted = storage_path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let (cmd_tx, cmd_rx) = mpsc::channel::<Command>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        let worker_ctx = cc.egui_ctx.clone();
        let initial_settings = persisted.settings.clone();
        std::thread::Builder::new()
            .name("qalculate-engine".to_string())
            .spawn(move || engine_worker(cmd_rx, res_tx, worker_ctx, initial_settings))
            .expect("failed to spawn engine thread");

        Self {
            input: String::new(),
            outcome: None,
            pending: false,
            history: persisted.history,
            settings: persisted.settings,
            show_settings: false,
            show_history: false,
            version: String::from("…"),
            engine_ready: false,
            engine_failed: false,
            tx: cmd_tx,
            rx: res_rx,
            next_id: 0,
            last_id: 0,
            storage_path,
            copied_flash: None,
        }
    }

    fn save(&self) {
        let Some(path) = &self.storage_path else { return };
        let data = Persisted {
            settings: self.settings.clone(),
            history: self.history.clone(),
        };
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&data) {
            let _ = std::fs::write(path, json);
        }
    }

    fn drain_responses(&mut self) {
        while let Ok(resp) = self.rx.try_recv() {
            match resp {
                Response::Ready(version) => {
                    self.version = version;
                    self.engine_ready = true;
                    self.request_calc();
                }
                Response::InitFailed => {
                    self.engine_failed = true;
                    self.outcome = Some(CalcOutcome {
                        result: String::new(),
                        messages: String::from("Failed to initialize the libqalculate engine."),
                        is_error: true,
                    });
                }
                Response::Result { id, outcome } => {
                    if id == self.last_id {
                        self.outcome = Some(outcome);
                        self.pending = false;
                    }
                }
            }
        }
    }

    fn request_calc(&mut self) {
        if !self.engine_ready {
            return;
        }
        let expr = self.input.trim().to_string();
        if expr.is_empty() {
            self.pending = false;
            self.outcome = None;
            self.last_id = self.next_id;
            return;
        }
        self.next_id += 1;
        self.last_id = self.next_id;
        self.pending = true;
        let _ = self
            .tx
            .send(Command::Calculate { id: self.last_id, expr });
    }

    fn apply_settings(&mut self) {
        let _ = self.tx.send(Command::Configure(self.settings.clone()));
        self.save();
        self.request_calc();
    }

    fn backspace(&mut self) {
        let trimmed = self.input.trim_end().to_string();
        for tok in TOKENS {
            if trimmed.ends_with(tok) {
                let new_len = trimmed.len() - tok.len();
                self.input = trimmed[..new_len].to_string();
                return;
            }
        }
        if self.input.ends_with(' ') {
            self.input.pop();
            // Also drop a trailing operator surrounded by spaces (e.g. " + ")
            let t = self.input.trim_end();
            if t.ends_with('+') || t.ends_with('-') || t.ends_with('*') || t.ends_with('/') {
                self.input = t[..t.len() - 1].trim_end().to_string();
            }
        } else {
            self.input.pop();
        }
    }

    fn commit_equals(&mut self) {
        if !self.engine_ready {
            return;
        }
        let expr = self.input.trim().to_string();
        if expr.is_empty() {
            return;
        }
        // If the result for the current expression is still pending, compute
        // it synchronously so "=" always produces feedback.
        if self.pending || self.outcome.is_none() {
            self.request_calc();
        }
        if let Some(out) = &self.outcome {
            if !out.is_error && !out.result.trim().is_empty() {
                let entry = HistoryEntry {
                    expr,
                    result: out.result.clone(),
                };
                if self.history.last().map(|h| h.expr != entry.expr || h.result != entry.result).unwrap_or(true) {
                    self.history.push(entry);
                    if self.history.len() > 100 {
                        let excess = self.history.len() - 100;
                        self.history.drain(0..excess);
                    }
                    self.save();
                }
            }
        }
    }

    fn handle_key(&mut self, action: KeyAction) {
        match action {
            KeyAction::Insert(text) => {
                self.input.push_str(text);
                self.request_calc();
            }
            KeyAction::Backspace => {
                self.backspace();
                self.request_calc();
            }
            KeyAction::Clear => {
                self.input.clear();
                self.outcome = None;
                self.pending = false;
                self.request_calc();
            }
            KeyAction::Equals => self.commit_equals(),
        }
    }

    fn key_colors(&self, style: KeyStyle, pressed: bool, hovered: bool) -> (Color32, Color32) {
        let (fill, text) = match style {
            KeyStyle::Digit => (Color32::from_rgb(52, 56, 66), Color32::from_rgb(240, 240, 245)),
            KeyStyle::Operator => (Color32::from_rgb(70, 78, 96), Color32::from_rgb(255, 255, 255)),
            KeyStyle::Function => (Color32::from_rgb(44, 50, 62), Color32::from_rgb(170, 200, 255)),
            KeyStyle::Danger => (Color32::from_rgb(110, 48, 52), Color32::from_rgb(255, 220, 220)),
            KeyStyle::Equals => (Color32::from_rgb(46, 125, 78), Color32::from_rgb(255, 255, 255)),
        };
        let fill = if pressed {
            lighten(fill, 28)
        } else if hovered {
            lighten(fill, 14)
        } else {
            fill
        };
        (fill, text)
    }

    fn draw_header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Qalculate!")
                    .size(22.0)
                    .strong()
                    .color(Color32::from_rgb(138, 180, 255)),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("⚙").on_hover_text("Settings").clicked() {
                    self.show_settings = !self.show_settings;
                }
                if ui
                    .button(format!("🕘 {}", self.history.len()))
                    .on_hover_text("History")
                    .clicked()
                {
                    self.show_history = !self.show_history;
                }
            });
        });
    }

    fn draw_display(&mut self, ui: &mut egui::Ui) {
        let resp = ui.add(
            egui::TextEdit::singleline(&mut self.input)
                .hint_text("Enter expression, e.g. 5 km to m")
                .font(FontId::proportional(22.0))
                .desired_width(f32::INFINITY)
                .margin(egui::Margin::same(10)),
        );
        if resp.changed() {
            self.request_calc();
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.commit_equals();
        }

        let result_height = 56.0;
        ui.allocate_ui_with_layout(
            Vec2::new(ui.available_width(), result_height),
            Layout::top_down(Align::Min),
            |ui| {
                let frame_fill = Color32::from_rgb(30, 33, 40);
                egui::Frame::default()
                    .fill(frame_fill)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(8))
                    .show(ui, |ui| {
                        ui.set_min_height(result_height - 18.0);
                        if let Some(out) = &self.outcome {
                            if out.is_error {
                                let text = if out.messages.trim().is_empty() {
                                    "Error".to_string()
                                } else {
                                    out.messages.clone()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(text)
                                            .size(15.0)
                                            .color(Color32::from_rgb(255, 130, 130)),
                                    )
                                    .wrap(),
                                );
                            } else {
                                ui.horizontal(|ui| {
                                    let result_text = out.result.trim().to_string();
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(if result_text.is_empty() {
                                                "…"
                                            } else {
                                                result_text.as_str()
                                            })
                                            .size(24.0)
                                            .strong()
                                            .color(Color32::from_rgb(225, 235, 250)),
                                        )
                                        .wrap(),
                                    );
                                    if !result_text.is_empty() {
                                        if ui.small_button("Copy").clicked() {
                                            ui.ctx().copy_text(result_text.clone());
                                            self.copied_flash = Some(std::time::Instant::now());
                                        }
                                    }
                                });
                                if !out.messages.trim().is_empty() {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(out.messages.trim())
                                                .size(12.0)
                                                .color(Color32::from_rgb(200, 180, 120)),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        } else if self.pending {
                            ui.horizontal(|ui| {
                                ui.spinner();
                            });
                        } else if self.input.trim().is_empty() {
                            ui.label(
                                RichText::new("Type or tap an expression")
                                    .size(15.0)
                                    .color(Color32::from_rgb(140, 148, 160)),
                            );
                        } else {
                            ui.add(egui::Label::new(RichText::new("…").size(22.0)).wrap());
                        }
                    });
            },
        );
        if let Some(t) = self.copied_flash {
            if t.elapsed().as_secs_f32() < 1.2 {
                ui.label(
                    RichText::new("Result copied to clipboard")
                        .size(11.0)
                        .color(Color32::from_rgb(120, 200, 150)),
                );
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(250));
            } else {
                self.copied_flash = None;
            }
        }
    }

    fn draw_keypad(&mut self, ui: &mut egui::Ui) {
        let spacing = 6.0;
        let rows = KEYPAD.len() as f32;
        let cols = 5.0;
        let avail = ui.available_size();
        let btn_h = ((avail.y - spacing * (rows - 1.0)) / rows).clamp(40.0, 76.0);
        let btn_w = ((avail.x - spacing * (cols - 1.0)) / cols).max(20.0);

        let mut triggered: Option<KeyAction> = None;

        for row in KEYPAD.iter() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = spacing;
                for k in row.iter() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click());
                    let pressed = resp.is_pointer_button_down_on();
                    let hovered = resp.hovered();
                    let (fill, text_color) = self.key_colors(k.style, pressed, hovered);
                    let painter = ui.painter();
                    painter.rect_filled(rect, CornerRadius::same(12), fill);
                    if hovered {
                        painter.rect_stroke(
                            rect,
                            CornerRadius::same(12),
                            Stroke::new(1.0, Color32::from_rgb(120, 140, 180)),
                            StrokeKind::Inside,
                        );
                    }
                    let size = if k.label.chars().count() > 2 { 16.0 } else { 22.0 };
                    painter.text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        k.label,
                        FontId::proportional(size),
                        text_color,
                    );
                    if resp.clicked() {
                        triggered = Some(k.action);
                    }
                }
            });
            ui.add_space(spacing);
        }

        if let Some(action) = triggered {
            self.handle_key(action);
        }
    }

    fn draw_settings_window(&mut self, ctx: &egui::Context) {
        if !self.show_settings {
            return;
        }
        let before = self.settings.clone();
        let mut open = self.show_settings;
        egui::Window::new("Settings")
            .open(&mut open)
            .default_width(300.0)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("Calculation").strong());
                ui.add(
                    egui::Slider::new(&mut self.settings.precision, 4..=50)
                        .text("Precision (digits)"),
                );
                ui.checkbox(
                    &mut self.settings.decimal_comma,
                    "Use comma as decimal separator",
                );
                ui.add_space(8.0);
                ui.label(RichText::new("Angle unit").strong());
                ui.radio_value(&mut self.settings.angle_unit, 0, "Radians");
                ui.radio_value(&mut self.settings.angle_unit, 1, "Degrees");
                ui.radio_value(&mut self.settings.angle_unit, 2, "Gradians");
                ui.add_space(8.0);
                ui.separator();
                ui.label(
                    RichText::new(format!("libqalculate {}", self.version))
                        .size(12.0)
                        .color(Color32::from_rgb(150, 160, 175)),
                );
                ui.label(
                    RichText::new("UI: Rust + egui")
                        .size(12.0)
                        .color(Color32::from_rgb(150, 160, 175)),
                );
                ui.hyperlink_to(
                    "github.com/Qalculate/libqalculate",
                    "https://github.com/Qalculate/libqalculate",
                );
            });
        self.show_settings = open;
        if self.settings.precision != before.precision
            || self.settings.decimal_comma != before.decimal_comma
            || self.settings.angle_unit != before.angle_unit
        {
            self.apply_settings();
        }
    }

    fn draw_history_window(&mut self, ctx: &egui::Context) {
        if !self.show_history {
            return;
        }
        let mut open = self.show_history;
        let mut pick: Option<String> = None;
        let mut clear = false;
        egui::Window::new("History")
            .open(&mut open)
            .default_width(320.0)
            .default_height(360.0)
            .resizable(true)
            .show(ctx, |ui| {
                if self.history.is_empty() {
                    ui.label(
                        RichText::new("No calculations yet. Press = to save one.")
                            .color(Color32::from_rgb(150, 160, 175)),
                    );
                } else {
                    ui.horizontal(|ui| {
                        if ui.button("Clear history").clicked() {
                            clear = true;
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                        for entry in self.history.iter().rev() {
                            let text = format!("{}  =  {}", entry.expr, entry.result);
                            let resp = ui.add(
                                egui::Label::new(RichText::new(text).size(15.0))
                                    .sense(Sense::click())
                                    .wrap(),
                            );
                            if resp.clicked() {
                                pick = Some(entry.expr.clone());
                            }
                            ui.separator();
                        }
                    });
                }
            });
        self.show_history = open;
        if clear {
            self.history.clear();
            self.save();
        }
        if let Some(expr) = pick {
            self.input = expr;
            self.request_calc();
            self.show_history = false;
        }
    }
}

fn lighten(c: Color32, amount: u8) -> Color32 {
    Color32::from_rgb(
        c.r().saturating_add(amount),
        c.g().saturating_add(amount),
        c.b().saturating_add(amount),
    )
}

impl eframe::App for QalculateApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_responses();
        let ctx = ui.ctx().clone();

        egui::Frame::central_panel(ui.style())
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                self.draw_header(ui);
                ui.add_space(6.0);
                self.draw_display(ui);
                ui.add_space(8.0);
                self.draw_keypad(ui);
            });

        self.draw_settings_window(&ctx);
        self.draw_history_window(&ctx);
    }
}
