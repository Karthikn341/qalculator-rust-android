//! Egui-based calculator UI rebuilt from Qalculate! for Android's Compose UI.
// SPDX-License-Identifier: GPL-2.0-or-later

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Align2, Area, Color32, Context, CornerRadius, CursorIcon, Frame, Galley, Id, Key,
    LayerId, Layout, Margin, Modal, Order, Painter, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Theme, Ui, UiBuilder, Vec2, ViewportCommand,
};

use crate::actions::{action_label, ActionLabel, CalculatorAction};
use crate::engine::QalcEngine;
use crate::html::{self, MathPalette};
use crate::keypads::{self, CalcKey, KeyId, KeyRole, KeypadDefinition, KeypadIcon, KeypadSection};
use crate::settings::{
    AngleUnit, ApproximationMode, NumericalDisplayMode, NumberFractionFormat, Settings,
};
use crate::state::{self, AppState, Calculation, EngineClient};

// ----------------------------------------------------------------------------
// Material 3 colors
// ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct Palette {
    dark: bool,
    primary: Color32,
    on_primary: Color32,
    secondary: Color32,
    on_secondary: Color32,
    secondary_container: Color32,
    on_secondary_container: Color32,
    tertiary: Color32,
    on_tertiary: Color32,
    tertiary_container: Color32,
    on_tertiary_container: Color32,
    error: Color32,
    on_error: Color32,
    background: Color32,
    on_background: Color32,
    surface: Color32,
    on_surface: Color32,
    surface_variant: Color32,
    on_surface_variant: Color32,
    outline: Color32,
    outline_variant: Color32,
    surface_container_lowest: Color32,
    surface_container_low: Color32,
    surface_container: Color32,
    surface_container_high: Color32,
    surface_container_highest: Color32,
}

fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

impl Palette {
    fn dark() -> Self {
        Self {
            dark: true,
            primary: rgb(0xD0BCFF),
            on_primary: rgb(0x381E72),
            secondary: rgb(0xCCC2DC),
            on_secondary: rgb(0x332D41),
            secondary_container: rgb(0x4A4458),
            on_secondary_container: rgb(0xE8DEF8),
            tertiary: rgb(0xEFB8C8),
            on_tertiary: rgb(0x492532),
            tertiary_container: rgb(0x633B48),
            on_tertiary_container: rgb(0xFFD8E4),
            error: rgb(0xF2B8B5),
            on_error: rgb(0x601410),
            background: rgb(0x141218),
            on_background: rgb(0xE6E0E9),
            surface: rgb(0x141218),
            on_surface: rgb(0xE6E0E9),
            surface_variant: rgb(0x49454F),
            on_surface_variant: rgb(0xCAC4D0),
            outline: rgb(0x938F99),
            outline_variant: rgb(0x49454F),
            surface_container_lowest: rgb(0x0F0D13),
            surface_container_low: rgb(0x1D1B20),
            surface_container: rgb(0x211F26),
            surface_container_high: rgb(0x2B2930),
            surface_container_highest: rgb(0x36343B),
        }
    }

    fn light() -> Self {
        Self {
            dark: false,
            primary: rgb(0x6750A4),
            on_primary: rgb(0xFFFFFF),
            secondary: rgb(0x625B71),
            on_secondary: rgb(0xFFFFFF),
            secondary_container: rgb(0xE8DEF8),
            on_secondary_container: rgb(0x1D192B),
            tertiary: rgb(0x7D5260),
            on_tertiary: rgb(0xFFFFFF),
            tertiary_container: rgb(0xFFD8E4),
            on_tertiary_container: rgb(0x31111D),
            error: rgb(0xB3261E),
            on_error: rgb(0xFFFFFF),
            background: rgb(0xFEF7FF),
            on_background: rgb(0x1D1B20),
            surface: rgb(0xFEF7FF),
            on_surface: rgb(0x1D1B20),
            surface_variant: rgb(0xE7E0EC),
            on_surface_variant: rgb(0x49454F),
            outline: rgb(0x79747E),
            outline_variant: rgb(0xCAC4D0),
            surface_container_lowest: rgb(0xFFFFFF),
            surface_container_low: rgb(0xF7F2FA),
            surface_container: rgb(0xF3EDF7),
            surface_container_high: rgb(0xECE6F0),
            surface_container_highest: rgb(0xE6E0E9),
        }
    }

    fn math_palette(&self) -> MathPalette {
        MathPalette {
            red: self.error,
            teal: self.primary,
            olive: self.secondary,
            green: self.tertiary,
        }
    }

    fn blended(&self, color: Color32, lighten: bool, amount: f32) -> Color32 {
        let base = if lighten { Color32::WHITE } else { Color32::BLACK };
        let mix = |a: u8, b: u8| -> u8 {
            (a as f32 + (b as f32 - a as f32) * amount.clamp(0.0, 1.0)).round() as u8
        };
        Color32::from_rgb(
            mix(color.r(), base.r()),
            mix(color.g(), base.g()),
            mix(color.b(), base.b()),
        )
    }
}

fn with_alpha(color: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha)
}

fn apply_egui_theme(ctx: &Context, palette: &Palette) {
    let mut visuals = if palette.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.dark_mode = palette.dark;
    visuals.override_text_color = Some(palette.on_surface);
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.surface_container_high;
    visuals.window_stroke = Stroke::new(1.0, palette.outline_variant);
    visuals.window_corner_radius = CornerRadius::same(16);
    visuals.menu_corner_radius = CornerRadius::same(4);
    visuals.extreme_bg_color = palette.surface_container_low;
    visuals.faint_bg_color = palette.surface_container;
    visuals.selection.bg_fill = with_alpha(palette.primary, 96);
    visuals.selection.stroke = Stroke::new(1.5, palette.on_surface);
    visuals.text_cursor.stroke = Stroke::new(2.0, palette.primary);
    visuals.hyperlink_color = palette.primary;

    let non = &mut visuals.widgets.noninteractive;
    non.bg_fill = palette.surface_container_low;
    non.weak_bg_fill = palette.surface_container_low;
    non.bg_stroke = Stroke::NONE;
    non.fg_stroke = Stroke::new(1.0, palette.on_surface);
    non.corner_radius = CornerRadius::same(4);
    for w in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.bg_fill = palette.surface_container_high;
        w.weak_bg_fill = palette.surface_container_high;
        w.bg_stroke = Stroke::NONE;
        w.fg_stroke = Stroke::new(1.0, palette.on_surface);
        w.corner_radius = CornerRadius::same(8);
    }
    visuals.widgets.hovered.bg_fill = palette.surface_container_highest;
    visuals.widgets.active.bg_fill = palette.surface_container_highest;
    ctx.set_visuals(visuals);
}

// ----------------------------------------------------------------------------
// Custom painted Material-style icons
// ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    Menu,
    Close,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Backspace,
    Return,
    Undo,
    Redo,
    MoreVert,
    DragIndicator,
    Delete,
    Calculate,
    Science,
    Keyboard,
    Settings,
    Info,
    MoveToBottom,
    Input,
}

fn paint_icon(painter: &Painter, center: Pos2, size: f32, icon: Icon, color: Color32) {
    let s = size / 24.0;
    let p = |x: f32, y: f32| Pos2::new(center.x + x * s, center.y + y * s);
    let stroke = Stroke::new((1.8 * s).max(1.0), color);
    let line = |a: Pos2, b: Pos2| painter.line_segment([a, b], stroke);
    match icon {
        Icon::Menu => {
            for y in [-6.5, 0.0, 6.5] {
                line(p(-9.0, y), p(9.0, y));
            }
        }
        Icon::Close => {
            line(p(-6.5, -6.5), p(6.5, 6.5));
            line(p(6.5, -6.5), p(-6.5, 6.5));
        }
        Icon::ArrowLeft => {
            line(p(5.5, 0.0), p(-6.5, 0.0));
            line(p(-1.5, -5.0), p(-6.5, 0.0));
            line(p(-1.5, 5.0), p(-6.5, 0.0));
        }
        Icon::ArrowRight => {
            line(p(-5.5, 0.0), p(6.5, 0.0));
            line(p(1.5, -5.0), p(6.5, 0.0));
            line(p(1.5, 5.0), p(6.5, 0.0));
        }
        Icon::ArrowUp => {
            line(p(0.0, 6.0), p(0.0, -6.0));
            line(p(-5.0, -1.0), p(0.0, -6.0));
            line(p(5.0, -1.0), p(0.0, -6.0));
        }
        Icon::ArrowDown => {
            line(p(0.0, -6.0), p(0.0, 6.0));
            line(p(-5.0, 1.0), p(0.0, 6.0));
            line(p(5.0, 1.0), p(0.0, 6.0));
        }
        Icon::Backspace => {
            let pts = [
                p(-1.0, -7.0),
                p(10.0, -7.0),
                p(10.0, 7.0),
                p(-1.0, 7.0),
                p(-9.5, 0.0),
                p(-1.0, -7.0),
            ];
            for w in pts.windows(2) {
                line(w[0], w[1]);
            }
            line(p(2.0, -3.0), p(7.0, 3.0));
            line(p(7.0, -3.0), p(2.0, 3.0));
        }
        Icon::Return => {
            let pts = [p(8.0, -6.0), p(8.0, 2.0), p(-7.0, 2.0)];
            for w in pts.windows(2) {
                line(w[0], w[1]);
            }
            line(p(-3.0, -2.0), p(-7.5, 2.0));
            line(p(-3.0, 6.0), p(-7.5, 2.0));
        }
        Icon::Undo => {
            let pts = [
                p(-1.0, -7.0),
                p(-7.0, -1.0),
                p(-1.0, 5.0),
                p(-7.0, -1.0),
                p(4.0, -1.0),
                p(7.0, 2.0),
                p(7.0, 7.0),
            ];
            for w in pts.windows(2) {
                line(w[0], w[1]);
            }
            line(p(-7.0, -1.0), p(4.0, -1.0));
        }
        Icon::Redo => {
            let pts = [
                p(1.0, -7.0),
                p(7.0, -1.0),
                p(1.0, 5.0),
            ];
            for w in pts.windows(2) {
                line(w[0], w[1]);
            }
            let curve = [p(7.0, -1.0), p(-4.0, -1.0), p(-7.0, 2.0), p(-7.0, 7.0)];
            for w in curve.windows(2) {
                line(w[0], w[1]);
            }
        }
        Icon::MoreVert => {
            for y in [-6.5, 0.0, 6.5] {
                painter.circle_filled(p(0.0, y), 1.8 * s, color);
            }
        }
        Icon::DragIndicator => {
            for x in [-2.5, 2.5] {
                for y in [-6.0, 0.0, 6.0] {
                    painter.circle_filled(p(x, y), 1.5 * s, color);
                }
            }
        }
        Icon::Delete => {
            line(p(-8.0, -5.0), p(8.0, -5.0));
            line(p(-3.0, -8.0), p(3.0, -8.0));
            let body = [p(-6.0, -5.0), p(-5.0, 8.0), p(5.0, 8.0), p(6.0, -5.0)];
            for w in body.windows(2) {
                line(w[0], w[1]);
            }
            line(p(-2.0, -2.5), p(-2.0, 5.0));
            line(p(2.0, -2.5), p(2.0, 5.0));
        }
        Icon::Calculate => {
            painter.rect_stroke(
                Rect::from_min_max(p(-8.0, -9.0), p(8.0, 9.0)),
                CornerRadius::same((2.0 * s).max(1.0) as u8),
                stroke,
                StrokeKind::Inside,
            );
            line(p(-4.5, -5.0), p(4.5, -5.0));
            for x in [-4.5, 0.0, 4.5] {
                for y in [0.0, 4.5] {
                    painter.circle_filled(p(x, y), 1.0 * s, color);
                }
            }
        }
        Icon::Science => {
            let pts = [
                p(-3.0, -9.0),
                p(-3.0, -3.0),
                p(-8.5, 7.0),
                p(-7.5, 9.0),
                p(7.5, 9.0),
                p(8.5, 7.0),
                p(3.0, -3.0),
                p(3.0, -9.0),
            ];
            for w in pts.windows(2) {
                line(w[0], w[1]);
            }
            line(p(-5.0, -9.0), p(5.0, -9.0));
            line(p(-5.5, 3.0), p(5.5, 3.0));
        }
        Icon::Keyboard => {
            painter.rect_stroke(
                Rect::from_min_max(p(-10.0, -6.5), p(10.0, 6.5)),
                CornerRadius::same((1.5 * s).max(1.0) as u8),
                stroke,
                StrokeKind::Inside,
            );
            for x in [-6.0, -2.0, 2.0, 6.0] {
                line(p(x, -2.0), p(x, -1.0));
            }
            line(p(-4.0, 3.0), p(4.0, 3.0));
        }
        Icon::Settings => {
            painter.circle_stroke(center, 4.0 * s, stroke);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let (sin, cos) = a.sin_cos();
                line(
                    p(cos * 6.0, sin * 6.0),
                    p(cos * 9.0, sin * 9.0),
                );
            }
        }
        Icon::Info => {
            painter.circle_stroke(center, 9.0 * s, stroke);
            painter.circle_filled(p(0.0, -4.5), 1.3 * s, color);
            line(p(0.0, -1.0), p(0.0, 5.5));
        }
        Icon::MoveToBottom => {
            line(p(0.0, -8.0), p(0.0, 3.0));
            line(p(-5.0, -1.5), p(0.0, 3.5));
            line(p(5.0, -1.5), p(0.0, 3.5));
            line(p(-8.5, 8.0), p(8.5, 8.0));
        }
        Icon::Input => {
            line(p(-9.0, 0.0), p(1.5, 0.0));
            line(p(-2.5, -4.0), p(1.5, 0.0));
            line(p(-2.5, 4.0), p(1.5, 0.0));
            line(p(5.0, -7.0), p(5.0, 7.0));
            line(p(1.0, -7.0), p(5.0, -7.0));
            line(p(1.0, 7.0), p(5.0, 7.0));
        }
    }
}

// ----------------------------------------------------------------------------
// UI local state
// ----------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Calculator,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dialog {
    None,
    Angle,
    Numerical,
    Fraction,
    Approximation,
    ClearHistory,
    About,
    SetDecimalSeparator,
    SetMultiplicationSign,
    SetDivisionSign,
    SetExpDisplay,
    SetIntervalDisplay,
}

struct PressedKey {
    key_id: KeyId,
    click: CalculatorAction,
    long: Option<CalculatorAction>,
    start_time: f64,
    start_y: f32,
    long_active: bool,
    selector: bool,
    selector_actions: Vec<CalculatorAction>,
    selector_start: usize,
    selector_active: bool,
    rect: Rect,
}

enum ListEvent {
    Activate(u64),
    Action(CalculatorAction),
    TextEdit {
        text: String,
        anchor: usize,
        cursor: usize,
    },
    CopyResult(String),
    MenuOpen { id: u64, rect: Rect },
    Reorder { id: u64, target_index: usize },
}

#[derive(Default)]
struct SheetEvents {
    actions: Vec<CalculatorAction>,
    select_tab: Option<usize>,
    accept_suggestion: Option<usize>,
    dismiss_suggestions: bool,
    scroll_to_active: bool,
    activate_last: bool,
}

// ----------------------------------------------------------------------------
// App
// ----------------------------------------------------------------------------

pub struct QalculateApp {
    state: AppState,
    engine: EngineClient,
    storage_path: Option<PathBuf>,
    keypads: Vec<KeypadDefinition>,
    palette: Palette,
    screen: Screen,
    drawer_open: bool,
    dialog: Dialog,
    tab_expanded: bool,
    menu_for: Option<u64>,
    menu_anchor: Option<Rect>,
    selector_selected: HashMap<KeyId, usize>,
    pressed: Option<PressedKey>,
    scroll_to_active: bool,
    snapped: bool,
    last_active_id: u64,
    last_ime_allowed: Option<bool>,
}

impl QalculateApp {
    pub fn new(cc: &eframe::CreationContext<'_>, storage_path: Option<PathBuf>) -> Self {
        let persisted = storage_path
            .as_ref()
            .map(|p| state::load_state(p))
            .unwrap_or_default();

        let dark = cc
            .egui_ctx
            .system_theme()
            .map(|t| t == Theme::Dark)
            .unwrap_or_else(|| cc.egui_ctx.global_style().visuals.dark_mode);
        let palette = if dark { Palette::dark() } else { Palette::light() };
        apply_egui_theme(&cc.egui_ctx, &palette);

        let mut engine = EngineClient::spawn(persisted.settings.clone(), cc.egui_ctx.clone());
        let state = AppState::from_persisted(persisted, &mut engine);
        let keypad_list = keypads::keypads();
        let mut selector_selected = HashMap::new();
        for kp in &keypad_list {
            for section in &kp.sections {
                for (_, kid) in &section.keys {
                    if let CalcKey::Selector { initial, .. } = keypads::calc_key(*kid) {
                        selector_selected.entry(*kid).or_insert(initial);
                    }
                }
            }
        }
        let last_active_id = state.active_id;
        Self {
            state,
            engine,
            storage_path,
            keypads: keypad_list,
            palette,
            screen: Screen::Calculator,
            drawer_open: false,
            dialog: Dialog::None,
            tab_expanded: false,
            menu_for: None,
            menu_anchor: None,
            selector_selected,
            pressed: None,
            scroll_to_active: true,
            snapped: true,
            last_active_id,
            last_ime_allowed: None,
        }
    }

    fn save_state(&self) {
        if let Some(path) = &self.storage_path {
            self.state.save(path);
        }
    }

    fn poll_engine(&mut self) -> bool {
        let events = self.engine.poll();
        let mut changed = false;
        for event in events {
            if self
                .state
                .handle_engine_event(event, &mut self.engine)
            {
                changed = true;
            }
        }
        if self.last_active_id != self.state.active_id {
            self.last_active_id = self.state.active_id;
            self.scroll_to_active = true;
        }
        changed
    }

    fn set_active_tracking(&mut self) {
        if self.last_active_id != self.state.active_id {
            self.last_active_id = self.state.active_id;
            self.scroll_to_active = true;
        }
    }

    fn handle_actions(&mut self, actions: Vec<CalculatorAction>) -> bool {
        let mut changed = false;
        for action in actions {
            self.state.handle_action(action, &mut self.engine);
            self.set_active_tracking();
            changed = true;
        }
        changed
    }

    fn handle_sheet_events(&mut self, events: SheetEvents) -> bool {
        let mut changed = false;
        if let Some(index) = events.select_tab {
            if index < self.keypads.len() && self.state.settings.active_keypad_index != index {
                let mut settings = self.state.settings.clone();
                settings.active_keypad_index = index;
                self.state.update_settings(settings, &mut self.engine);
                changed = true;
            }
            self.tab_expanded = false;
        }
        if let Some(index) = events.accept_suggestion {
            self.state.accept_suggestion(index, &mut self.engine);
            changed = true;
        }
        if events.dismiss_suggestions {
            self.state.dismiss_autocomplete();
            changed = true;
        }
        if events.scroll_to_active {
            self.scroll_to_active = true;
            changed = true;
        }
        if events.activate_last {
            if let Some(last) = self.state.calculations.last().map(|c| c.id) {
                self.state.change_active(last, &mut self.engine);
                self.set_active_tracking();
                self.scroll_to_active = true;
                changed = true;
            }
        }
        if self.handle_actions(events.actions) {
            changed = true;
        }
        changed
    }

    fn handle_list_events(&mut self, events: Vec<ListEvent>) -> bool {
        let mut changed = false;
        for event in events {
            match event {
                ListEvent::Activate(id) => {
                    self.state.change_active(id, &mut self.engine);
                    self.set_active_tracking();
                    changed = true;
                }
                ListEvent::Action(action) => {
                    if self.handle_actions(vec![action]) {
                        changed = true;
                    }
                }
                ListEvent::TextEdit {
                    text,
                    anchor,
                    cursor,
                } => {
                    let old_text = self.state.input.text.clone();
                    self.state
                        .update_input_from_text_edit(text, anchor, cursor, &mut self.engine);
                    if self.state.input.text != old_text {
                        changed = true;
                    }
                }
                ListEvent::CopyResult(text) => {
                    self.palette.dark.then_some(()); // keep palette referenced in debug builds
                    changed |= false;
                    let _ = text;
                }
                ListEvent::MenuOpen { id, rect } => {
                    if self.menu_for == Some(id) {
                        self.menu_for = None;
                        self.menu_anchor = None;
                    } else {
                        self.menu_for = Some(id);
                        self.menu_anchor = Some(rect);
                    }
                }
                ListEvent::Reorder { id, target_index } => {
                    self.state.move_calculation(id, target_index);
                    changed = true;
                }
            }
        }
        changed
    }

    fn active_keypad(&self) -> &KeypadDefinition {
        let idx = self
            .state
            .settings
            .active_keypad_index
            .min(self.keypads.len().saturating_sub(1));
        &self.keypads[idx]
    }

    fn keypad_height(&self, width: f32) -> f32 {
        let keypad = self.active_keypad();
        let inner_w = (width - 6.0).max(1.0);
        let mut total = 6.0 + 6.0;
        for (i, section) in keypad.sections.iter().enumerate() {
            if i > 0 {
                total += 3.0;
            }
            total += section_height(section, inner_w);
        }
        total.max(40.0)
    }

    // ------------------------------------------------------------------------
    // Top app bar
    // ------------------------------------------------------------------------

    fn draw_top_bar(&mut self, ui: &mut Ui, rect: Rect) {
        let pal = self.palette;
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, pal.surface_container);

        let menu_rect = Rect::from_min_size(
            Pos2::new(rect.left(), rect.center().y - 24.0),
            Vec2::new(48.0, 48.0),
        );
        let menu_resp = ui.interact(
            menu_rect,
            Id::new("top_menu_button"),
            Sense::click(),
        );
        let menu_color = if menu_resp.is_pointer_button_down_on() {
            with_alpha(pal.on_surface_variant, 32)
        } else {
            Color32::TRANSPARENT
        };
        if menu_color != Color32::TRANSPARENT {
            painter.circle_filled(menu_rect.center(), 20.0, menu_color);
        }
        paint_icon(&painter, menu_rect.center(), 24.0, Icon::Menu, pal.on_surface_variant);
        if menu_resp.clicked() {
            self.drawer_open = true;
        }

        let chip_font = 11.0;
        let chip_height = 28.0;
        let chip_gap = 6.0;
        let items = [
            (self.state.settings.angle_chip().to_string(), Dialog::Angle, false),
            (self.state.settings.numerical_chip().to_string(), Dialog::Numerical, false),
            (self.state.settings.fraction_chip().to_string(), Dialog::Fraction, false),
            (self.state.settings.approximation_chip().to_string(), Dialog::Approximation, true),
        ];
        let mut widths = Vec::new();
        for (text, _, _) in &items {
            let w = measure_text(&painter, text, chip_font) + 16.0;
            widths.push(w.max(32.0));
        }
        let total_w: f32 = widths.iter().sum::<f32>() + chip_gap * (items.len() - 1) as f32;
        let mut x = (rect.right() - 12.0 - total_w).max(menu_rect.right() + 4.0);
        let y = rect.center().y - chip_height / 2.0;
        for (idx, (text, dialog, highlight)) in items.iter().enumerate() {
            let chip_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(widths[idx], chip_height));
            let resp = ui.interact(
                chip_rect,
                Id::new(("top_chip", idx)),
                Sense::click(),
            );
            if *highlight {
                painter.rect_filled(chip_rect, CornerRadius::same(8), pal.tertiary);
                let text_color = pal.on_tertiary;
                paint_text_centered(&painter, chip_rect, text, chip_font, text_color);
            } else {
                let fill = if resp.is_pointer_button_down_on() {
                    with_alpha(pal.tertiary, 24)
                } else if resp.hovered() {
                    with_alpha(pal.tertiary, 12)
                } else {
                    Color32::TRANSPARENT
                };
                if fill != Color32::TRANSPARENT {
                    painter.rect_filled(chip_rect, CornerRadius::same(8), fill);
                }
                painter.rect_stroke(
                    chip_rect,
                    CornerRadius::same(8),
                    Stroke::new(1.0, pal.tertiary),
                    StrokeKind::Inside,
                );
                paint_text_centered(&painter, chip_rect, text, chip_font, pal.on_surface_variant);
            }
            if resp.clicked() {
                self.dialog = *dialog;
            }
            x += widths[idx] + chip_gap;
        }
    }

    // ------------------------------------------------------------------------
    // Calculation list
    // ------------------------------------------------------------------------

    fn draw_calculation_list(&mut self, ui: &mut Ui, rect: Rect) -> Vec<ListEvent> {
        let pal = self.palette;
        let calculations = self.state.calculations.clone();
        let active_id = self.state.active_id;
        let active_index = calculations.iter().position(|c| c.id == active_id);
        let mut events = Vec::new();
        let mut do_scroll = self.scroll_to_active;
        let want_focus = !self.drawer_open
            && self.dialog == Dialog::None
            && self.menu_for.is_none();
        let ctx = ui.ctx().clone();
        let mut active_rel_top = 0.0f32;
        let mut active_height = 0.0f32;

        // Sync external selection changes into egui's TextEdit state.
        let input_id = Id::new(("calc_input", active_id));
        if self.state.selection_dirty {
            let anchor = self.state.input.anchor;
            let cursor = self.state.input.cursor;
            let mut te = egui::text_edit::TextEditState::load(&ctx, input_id).unwrap_or_default();
            te.cursor.set_char_range(Some(egui::text::CCursorRange {
                primary: egui::text::CCursor::new(cursor),
                secondary: egui::text::CCursor::new(anchor),
                h_pos: None,
            }));
            te.store(&ctx, input_id);
            self.state.selection_dirty = false;
        }
        let mut active_text = self.state.input.text.clone();
        let focus_guard = self.drawer_open || self.dialog != Dialog::None || self.menu_for.is_some();

        let scroll_out = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(rect);
                    ScrollArea::vertical()
                        .id_salt("calculation_list_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let avail_w = ui.available_width().max(80.0);
                            let row_w = (avail_w - 12.0).max(60.0);
                            // Measure passive rows so stacked inputs/results get the right height.
                            let mut heights: Vec<f32> = Vec::with_capacity(calculations.len());
                            let mut stacked_flags: Vec<bool> = Vec::with_capacity(calculations.len());
                            let row_content_w = (row_w - 40.0 - 1.0 - 48.0).max(20.0);
                            for calc in &calculations {
                                if calc.id == active_id {
                                    heights.push(136.0);
                                    stacked_flags.push(false);
                                } else {
                                    let plain = html::html_to_plain(&calc.input);
                                    let input_w = measure_text(ui.painter(), &plain, 16.0) + 16.0;
                                    let res_job = html::html_to_job(
                                        &calc.result,
                                        16.0,
                                        pal.on_surface,
                                        pal.math_palette(),
                                        f32::INFINITY,
                                        true,
                                        Align::LEFT,
                                    );
                                    let result_w = ui.painter().layout_job(res_job).size().x;
                                    let stacked = input_w + 8.0 + result_w > row_content_w;
                                    let h = if stacked { 82.0 } else { 48.0 };
                                    heights.push(h);
                                    stacked_flags.push(stacked);
                                }
                            }
                            let count = calculations.len() as f32;
                            let gaps = 4.0 * (count - 1.0).max(0.0);
                            let total_h: f32 = heights.iter().sum::<f32>() + gaps + 8.0;
                            let viewport_h = ui.available_height().max(80.0);
                            let content_h = total_h.max(viewport_h);
                            let (canvas, _) = ui.allocate_exact_size(
                                Vec2::new(avail_w, content_h),
                                Sense::hover(),
                            );
                            let x0 = canvas.left() + 6.0;
                            let start_y = canvas.top() + (content_h - total_h).max(0.0) + 4.0;
                            let mut y = start_y;
                            let mut active_screen_rect: Option<Rect> = None;
                            let mut row_centers: Vec<f32> = Vec::with_capacity(calculations.len());
                            let mut center_y = start_y;
                            for h in &heights {
                                row_centers.push(center_y + h / 2.0);
                                center_y += h + 4.0;
                            }

                            for (idx, calc) in calculations.iter().enumerate() {
                                let h = heights[idx];
                                let row_rect = Rect::from_min_size(
                                    Pos2::new(x0, y),
                                    Vec2::new(row_w, h),
                                );
                                let rel_top = row_rect.top() - canvas.top();
                                if Some(idx) == active_index {
                                    active_rel_top = rel_top;
                                    active_height = h;
                                    active_screen_rect = Some(row_rect);
                                }
                                let is_active = calc.id == active_id;
                                let header_paint = ui.painter().with_clip_rect(canvas.intersect(rect));
                                if is_active {
                                    self.paint_active_row(
                                        ui,
                                        &header_paint,
                                        row_rect,
                                        calc,
                                        &mut active_text,
                                        input_id,
                                        &mut events,
                                        pal,
                                        want_focus && !focus_guard,
                                        &ctx,
                                        idx,
                                        &row_centers,
                                    );
                                } else {
                                    self.paint_passive_row(
                                        ui,
                                        &header_paint,
                                        row_rect,
                                        calc,
                                        stacked_flags[idx],
                                        &mut events,
                                        pal,
                                        idx == 0,
                                        idx + 1 == calculations.len(),
                                    );
                                }
                                y += h + 4.0;
                            }
                            if do_scroll {
                                if let Some(active_rect) = active_screen_rect {
                                    ui.scroll_to_rect(active_rect, Some(Align::Max));
                                }
                            }
                            let _ = active_screen_rect;
                        })
            });

        if do_scroll {
            do_scroll = false;
            self.scroll_to_active = false;
        }
        let inner = scroll_out.inner;
        let offset = inner.state.offset().y;
        let active_top_screen = inner.inner_rect.top() + active_rel_top - offset;
        let active_bottom_screen = active_top_screen + active_height;
        self.snapped = active_bottom_screen <= inner.inner_rect.bottom() + 2.0
            && active_bottom_screen >= inner.inner_rect.bottom() - 96.0
            && active_top_screen >= inner.inner_rect.top() - 4.0
            && active_top_screen <= inner.inner_rect.bottom() - 20.0;
        if do_scroll {
            self.snapped = true;
        }
        if self.scroll_to_active {
            ctx.request_repaint();
        }
        events
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_active_row(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        row_rect: Rect,
        calc: &Calculation,
        active_text: &mut String,
        input_id: Id,
        events: &mut Vec<ListEvent>,
        pal: Palette,
        want_focus: bool,
        ctx: &Context,
        current_idx: usize,
        row_centers: &[f32],
    ) {
        painter.rect_filled(row_rect, CornerRadius::same(16), pal.secondary_container);

        // Execution number / bullet.
        let number_text = self
            .state
            .execution_order_number(calc.id)
            .map(|n| n.to_string())
            .unwrap_or_else(|| "•".to_string());
        painter.text(
            Pos2::new(row_rect.left() + 20.0, row_rect.top() + 10.0),
            Align2::CENTER_TOP,
            number_text,
            egui::FontId::proportional(11.0),
            pal.on_surface_variant,
        );
        // Drag handle for reordering calculations.
        let handle_rect = Rect::from_min_size(
            Pos2::new(row_rect.left(), row_rect.top()),
            Vec2::new(40.0, row_rect.height()),
        );
        let handle_resp = ui.interact(
            handle_rect,
            Id::new(("drag_handle", calc.id)),
            Sense::click_and_drag(),
        );
        paint_icon(
            painter,
            Pos2::new(row_rect.left() + 20.0, row_rect.top() + row_rect.height() * 0.44),
            20.0,
            Icon::DragIndicator,
            if handle_resp.dragged() || handle_resp.is_pointer_button_down_on() {
                pal.on_surface
            } else {
                with_alpha(pal.on_surface_variant, 180)
            },
        );
        if handle_resp.dragged() {
            if let Some(pointer_y) = ctx.input(|i| i.pointer.interact_pos()).map(|p| p.y) {
                let mut nearest = current_idx;
                let mut best = f32::INFINITY;
                for (i, cy) in row_centers.iter().enumerate() {
                    let d = (pointer_y - *cy).abs();
                    if d < best {
                        best = d;
                        nearest = i;
                    }
                }
                if nearest != current_idx {
                    events.push(ListEvent::Reorder {
                        id: calc.id,
                        target_index: nearest,
                    });
                }
            }
        }
        let divider_x = row_rect.left() + 40.5;
        painter.line_segment(
            [
                Pos2::new(divider_x, row_rect.top() + 8.0),
                Pos2::new(divider_x, row_rect.bottom() - 8.0),
            ],
            Stroke::new(1.0, pal.outline_variant),
        );

        let content_x = row_rect.left() + 41.0 + 8.0;
        let content_right = row_rect.right() - 8.0;
        let content_w = (content_right - content_x).max(20.0);
        let input_row_h = 48.0;
        let input_w = (content_w - 40.0).max(20.0);
        let input_rect = Rect::from_min_size(
            Pos2::new(content_x, row_rect.top()),
            Vec2::new(input_w, input_row_h),
        );

        let menu_rect = Rect::from_min_size(
            Pos2::new(content_x + content_w - 40.0, row_rect.top() + 4.0),
            Vec2::new(40.0, 40.0),
        );
        let menu_resp = ui.interact(
            menu_rect,
            Id::new(("row_menu_button", calc.id)),
            Sense::click(),
        );
        if menu_resp.is_pointer_button_down_on() || menu_resp.hovered() {
            painter.circle_filled(
                menu_rect.center(),
                18.0,
                with_alpha(pal.on_secondary_container, if menu_resp.hovered() { 24 } else { 40 }),
            );
        }
        paint_icon(
            painter,
            menu_rect.center(),
            22.0,
            Icon::MoreVert,
            pal.on_surface_variant,
        );
        if menu_resp.clicked() {
            events.push(ListEvent::MenuOpen {
                id: calc.id,
                rect: menu_rect,
            });
        }

        // Input field.
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(input_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(input_rect);
                let output = egui::TextEdit::singleline(active_text)
                    .id(input_id)
                    .frame(Frame::NONE)
                    .margin(Margin::symmetric(0, 10))
                    .font(egui::FontId::proportional(16.0))
                    .text_color(pal.on_surface)
                    .hint_text(
                        RichText::new("Enter expression")
                            .font(egui::FontId::proportional(16.0))
                            .color(pal.on_surface_variant),
                    )
                    .desired_width(input_rect.width())
                    .show(ui);
                if want_focus && !output.response.has_focus() {
                    output.response.request_focus();
                }
                if output.response.has_focus()
                    && ctx.input(|i| i.key_pressed(Key::Enter))
                {
                    events.push(ListEvent::Action(CalculatorAction::SubmitCalculation));
                }
                let range = output
                    .state
                    .cursor
                    .char_range()
                    .or(output.cursor_range);
                let (anchor, cursor) = match range {
                    Some(r) => (r.secondary.index.0, r.primary.index.0),
                    None => (active_text.chars().count(), active_text.chars().count()),
                };
                if *active_text != self.state.input.text
                    || anchor != self.state.input.anchor
                    || cursor != self.state.input.cursor
                {
                    events.push(ListEvent::TextEdit {
                        text: active_text.clone(),
                        anchor,
                        cursor,
                    });
                }
            },
        );

        // Divider across the content column.
        let div_y = row_rect.top() + input_row_h;
        painter.line_segment(
            [
                Pos2::new(content_x, div_y),
                Pos2::new(content_right, div_y),
            ],
            Stroke::new(1.0, pal.outline_variant),
        );

        // Parsed expression line.
        let parsed_rect = Rect::from_min_size(
            Pos2::new(content_x, div_y + 2.0),
            Vec2::new(content_w, 18.0),
        );
        if !calc.parsed.trim().is_empty() {
            let job = html::html_to_job(
                &calc.parsed,
                12.0,
                pal.on_surface_variant,
                pal.math_palette(),
                parsed_rect.width(),
                true,
                Align::LEFT,
            );
            let galley = painter.layout_job(job);
            painter.galley(
                Pos2::new(parsed_rect.left(), parsed_rect.top()),
                galley,
                pal.on_surface_variant,
            );
        }

        // Result line.
        let result_rect = Rect::from_min_size(
            Pos2::new(content_x, div_y + 24.0),
            Vec2::new(content_w, (row_rect.bottom() - (div_y + 24.0) - 6.0).max(24.0)),
        );
        if !calc.result.trim().is_empty() {
            let result_text = if calc.is_error && calc.result.trim().is_empty() {
                calc.messages.clone()
            } else {
                calc.result.clone()
            };
            let galley = html::fitted_math_galley(
                painter,
                &result_text,
                pal.on_surface,
                pal.math_palette(),
                (result_rect.width() - 16.0).max(10.0),
                40.0,
                14.0,
                true,
                Align::RIGHT,
            );
            let pos = Pos2::new(
                result_rect.right() - 8.0,
                result_rect.center().y - galley.size().y / 2.0,
            );
            let clipped = painter.with_clip_rect(result_rect);
            clipped.galley(pos, galley, pal.on_surface);
        }
        let result_resp = ui.interact(
            result_rect,
            Id::new(("active_result", calc.id)),
            Sense::click(),
        );
        if (result_resp.secondary_clicked() || result_resp.long_touched())
            && !calc.result.trim().is_empty()
        {
            ctx.copy_text(html::html_to_plain(&calc.result));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_passive_row(
        &self,
        ui: &mut Ui,
        painter: &Painter,
        row_rect: Rect,
        calc: &Calculation,
        stacked: bool,
        events: &mut Vec<ListEvent>,
        pal: Palette,
        top_rounded: bool,
        bottom_rounded: bool,
    ) {
        let row_resp = ui.interact(
            row_rect,
            Id::new(("passive_row", calc.id)),
            Sense::click(),
        );
        let fill = if row_resp.is_pointer_button_down_on() || row_resp.hovered() {
            pal.blended(pal.surface_container_low, pal.dark, 0.06)
        } else {
            pal.surface_container_low
        };
        let radius = CornerRadius {
            nw: if top_rounded { 16 } else { 4 },
            ne: if top_rounded { 16 } else { 4 },
            sw: if bottom_rounded { 16 } else { 4 },
            se: if bottom_rounded { 16 } else { 4 },
        };
        painter.rect_filled(row_rect, radius, fill);

        let number_text = self
            .state
            .execution_order_number(calc.id)
            .map(|n| n.to_string())
            .unwrap_or_else(|| "•".to_string());
        painter.text(
            Pos2::new(row_rect.left() + 20.0, row_rect.center().y),
            Align2::CENTER_CENTER,
            number_text,
            egui::FontId::proportional(11.0),
            pal.on_surface_variant,
        );
        let divider_x = row_rect.left() + 40.5;
        painter.line_segment(
            [
                Pos2::new(divider_x, row_rect.top() + 8.0),
                Pos2::new(divider_x, row_rect.bottom() - 8.0),
            ],
            Stroke::new(1.0, pal.outline_variant),
        );

        let content_x = row_rect.left() + 41.0;
        let more_w = 48.0;
        let content_w = (row_rect.width() - 41.0 - more_w).max(20.0);
        let leading_rect = Rect::from_min_size(
            Pos2::new(content_x, row_rect.top()),
            Vec2::new(content_w, row_rect.height()),
        );
        let input_plain = html::html_to_plain(&calc.input);
        let result_job = html::html_to_job(
            &calc.result,
            16.0,
            pal.on_surface,
            pal.math_palette(),
            f32::INFINITY,
            true,
            Align::RIGHT,
        );
        let result_galley = painter.layout_job(result_job);
        let input_galley = painter.layout_no_wrap(
            input_plain.clone(),
            egui::FontId::proportional(16.0),
            pal.on_surface,
        );
        if stacked {
            let top_rect = Rect::from_min_size(
                Pos2::new(content_x, row_rect.top()),
                Vec2::new(content_w, 40.0),
            );
            let bottom_rect = Rect::from_min_size(
                Pos2::new(content_x, row_rect.top() + 42.0),
                Vec2::new(content_w, 40.0),
            );
            let clipped = painter.with_clip_rect(top_rect);
            clipped.galley(
                Pos2::new(
                    top_rect.left() + 8.0,
                    top_rect.top() + 8.0 + (24.0 - input_galley.size().y) / 2.0,
                ),
                input_galley,
                pal.on_surface,
            );
            let clipped2 = painter.with_clip_rect(bottom_rect);
            clipped2.galley(
                Pos2::new(
                    bottom_rect.right(),
                    bottom_rect.top() + 8.0 + (24.0 - result_galley.size().y) / 2.0,
                ),
                result_galley,
                pal.on_surface,
            );
        } else {
            let clipped = painter.with_clip_rect(leading_rect);
            clipped.galley(
                Pos2::new(
                    leading_rect.left() + 8.0,
                    leading_rect.top() + 8.0 + (24.0 - input_galley.size().y) / 2.0,
                ),
                input_galley,
                pal.on_surface,
            );
            clipped.galley(
                Pos2::new(
                    leading_rect.right(),
                    leading_rect.top() + 8.0 + (24.0 - result_galley.size().y) / 2.0,
                ),
                result_galley,
                pal.on_surface,
            );
        }

        let more_rect = Rect::from_min_size(
            Pos2::new(row_rect.right() - more_w, row_rect.center().y - 20.0),
            Vec2::new(48.0, 40.0),
        );
        let menu_resp = ui.interact(
            more_rect,
            Id::new(("row_menu_button", calc.id)),
            Sense::click(),
        );
        if menu_resp.is_pointer_button_down_on() || menu_resp.hovered() {
            painter.circle_filled(
                more_rect.center(),
                18.0,
                with_alpha(pal.on_surface_variant, if menu_resp.hovered() { 20 } else { 36 }),
            );
        }
        paint_icon(
            painter,
            more_rect.center(),
            22.0,
            Icon::MoreVert,
            pal.on_surface_variant,
        );
        if menu_resp.clicked() {
            events.push(ListEvent::MenuOpen {
                id: calc.id,
                rect: more_rect,
            });
        } else if row_resp.clicked() {
            // Clicks on the menu button should not activate the row.
            if !menu_resp.clicked() {
                events.push(ListEvent::Activate(calc.id));
            }
        }
        if row_resp.secondary_clicked() || row_resp.long_touched() {
            ui.ctx().copy_text(html::html_to_plain(&calc.result));
        }
    }

    // ------------------------------------------------------------------------
    // Row overflow menu
    // ------------------------------------------------------------------------

    fn draw_row_menu(&mut self, ctx: &Context) -> Option<CalculatorAction> {
        let id = self.menu_for?;
        let anchor = self.menu_anchor?;
        let pal = self.palette;
        let mut open = true;
        let width = 230.0;
        let pos = Pos2::new(
            (anchor.right() - width).max(8.0),
            (anchor.bottom() + 4.0).min(ctx.content_rect().bottom() - 170.0),
        );
        let popup = egui::Popup::new(
            Id::new(("row_menu_popup", id)),
            ctx.clone(),
            egui::PopupAnchor::Position(pos),
            LayerId::new(Order::Foreground, Id::new("row_menu_layer")),
        )
        .open_bool(&mut open)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(0.0)
        .frame(Frame::NONE)
        .show(|ui| -> Option<CalculatorAction> {
            let mut action = None;
            Frame::new()
                .fill(pal.surface_container_high)
                .corner_radius(CornerRadius::same(4))
                .shadow(egui::Shadow {
                    offset: [0, 2],
                    blur: 8,
                    spread: 0,
                    color: Color32::from_black_alpha(70),
                })
                .inner_margin(Margin::symmetric(0, 8))
                .show(ui, |ui| {
                    ui.set_width(width);
                    if menu_item(ui, width, Icon::ArrowUp, "Add calculation above", pal, false)
                        .clicked()
                    {
                        action = Some(CalculatorAction::AddCalculation {
                            reference_id: id,
                            direction: crate::actions::AddDirection::Above,
                        });
                    }
                    if menu_item(ui, width, Icon::ArrowDown, "Add calculation below", pal, false)
                        .clicked()
                    {
                        action = Some(CalculatorAction::AddCalculation {
                            reference_id: id,
                            direction: crate::actions::AddDirection::Below,
                        });
                    }
                    let (div_rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
                    ui.painter().line_segment(
                        [
                            Pos2::new(div_rect.left(), div_rect.center().y),
                            Pos2::new(div_rect.right(), div_rect.center().y),
                        ],
                        Stroke::new(1.0, pal.outline_variant),
                    );
                    if menu_item(ui, width, Icon::Delete, "Delete", pal, false).clicked() {
                        action = Some(CalculatorAction::DeleteCalculation(id));
                    }
                });
            action
        });
        let action = popup.and_then(|r| r.inner);
        if action.is_some() || !open {
            self.menu_for = None;
            self.menu_anchor = None;
        }
        action
    }

    // ------------------------------------------------------------------------
    // Sheet header, autocomplete and keypad
    // ------------------------------------------------------------------------

    fn draw_sheet(&mut self, ui: &mut Ui, sheet_rect: Rect) -> SheetEvents {
        let pal = self.palette;
        let mut events = SheetEvents::default();
        let painter = ui.painter();
        let radius = CornerRadius {
            nw: 16,
            ne: 16,
            sw: 0,
            se: 0,
        };
        painter.rect_filled(sheet_rect, radius, pal.surface_container_high);

        let header_rect = Rect::from_min_size(sheet_rect.min, Vec2::new(sheet_rect.width(), 48.0));
        let has_suggestions = !self.state.suggestions.is_empty()
            && !self.state.autocomplete_dismissed;
        let collapse = has_suggestions;
        let show_autocomplete = has_suggestions && self.snapped;

        // Tabs.
        let active_index = self
            .state
            .settings
            .active_keypad_index
            .min(self.keypads.len().saturating_sub(1));
        if self.tab_expanded {
            let mut x = header_rect.left() + 4.0;
            let mut tab_clicked: Option<usize> = None;
            for (idx, kp) in self.keypads.iter().enumerate() {
                let label = kp.name;
                let text_w = if collapse {
                    0.0
                } else {
                    measure_text(&painter, label, 14.0)
                };
                let show_text = !collapse;
                let btn_w = 4.0 + 24.0 + if show_text { 6.0 + text_w } else { 0.0 } + 8.0;
                let btn_rect = Rect::from_min_size(
                    Pos2::new(x, header_rect.top() + 4.0),
                    Vec2::new(btn_w, 40.0),
                );
                if x + btn_w > header_rect.right() - 4.0 {
                    break;
                }
                let resp = ui.interact(
                    btn_rect,
                    Id::new(("sheet_tab", idx)),
                    Sense::click(),
                );
                let color = if idx == active_index {
                    pal.secondary
                } else {
                    pal.on_surface
                };
                if resp.hovered() || resp.is_pointer_button_down_on() {
                    painter.rect_filled(
                        btn_rect,
                        CornerRadius::same(20),
                        with_alpha(pal.on_surface, if resp.hovered() { 16 } else { 32 }),
                    );
                }
                let icon = match kp.icon {
                    KeypadIcon::Calculate => Icon::Calculate,
                    KeypadIcon::Science => Icon::Science,
                    KeypadIcon::Keyboard => Icon::Keyboard,
                };
                paint_icon(
                    &painter,
                    Pos2::new(btn_rect.left() + 4.0 + 12.0, btn_rect.center().y),
                    24.0,
                    icon,
                    color,
                );
                if show_text {
                    painter.text(
                        Pos2::new(btn_rect.left() + 4.0 + 24.0 + 6.0, btn_rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        egui::FontId::proportional(14.0),
                        color,
                    );
                }
                if resp.clicked() {
                    tab_clicked = Some(idx);
                }
                x += btn_w + 6.0;
            }
            if let Some(idx) = tab_clicked {
                events.select_tab = Some(idx);
            }
        } else {
            let kp = &self.keypads[active_index];
            let label = kp.name;
            let text_w = if collapse { 0.0 } else { measure_text(&painter, label, 14.0) };
            let btn_w = 4.0 + 24.0 + if !collapse { 6.0 + text_w } else { 0.0 } + 8.0;
            let btn_rect = Rect::from_min_size(
                Pos2::new(header_rect.left() + 4.0, header_rect.top() + 4.0),
                Vec2::new(btn_w, 40.0),
            );
            let resp = ui.interact(btn_rect, Id::new("sheet_tab_active"), Sense::click());
            if resp.hovered() || resp.is_pointer_button_down_on() {
                painter.rect_filled(
                    btn_rect,
                    CornerRadius::same(20),
                    with_alpha(pal.on_surface, if resp.hovered() { 16 } else { 32 }),
                );
            }
            let icon = match kp.icon {
                KeypadIcon::Calculate => Icon::Calculate,
                KeypadIcon::Science => Icon::Science,
                KeypadIcon::Keyboard => Icon::Keyboard,
            };
            paint_icon(
                &painter,
                Pos2::new(btn_rect.left() + 4.0 + 12.0, btn_rect.center().y),
                24.0,
                icon,
                pal.secondary,
            );
            if !collapse {
                painter.text(
                    Pos2::new(btn_rect.left() + 4.0 + 24.0 + 6.0, btn_rect.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(14.0),
                    pal.secondary,
                );
            }
            if resp.clicked() {
                self.tab_expanded = true;
            }
        }

        if show_autocomplete {
            self.draw_autocomplete_bar(ui, header_rect, &mut events);
        } else {
            self.draw_auxiliary_bar(ui, header_rect, &mut events);
        }

        // Keypad.
        let keypad_rect = Rect::from_min_max(
            Pos2::new(sheet_rect.left(), header_rect.bottom()),
            sheet_rect.max,
        );
        self.draw_keypad(ui, keypad_rect, &mut events);
        events
    }

    fn draw_autocomplete_bar(&mut self, ui: &mut Ui, header_rect: Rect, events: &mut SheetEvents) {
        let pal = self.palette;
        let right_button_w = 40.0;
        let bar_rect = Rect::from_min_max(
            Pos2::new(
                (header_rect.left() + 150.0).min(header_rect.right() - 200.0).max(header_rect.left() + 60.0),
                header_rect.top() + 4.0,
            ),
            Pos2::new(header_rect.right() - right_button_w - 4.0, header_rect.bottom() - 4.0),
        );
        let painter = ui.painter().with_clip_rect(bar_rect);
        let suggestions = self.state.suggestions.clone();
        let inner = ui
            .scope_builder(
                UiBuilder::new()
                    .max_rect(bar_rect)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.set_clip_rect(bar_rect);
                    ScrollArea::horizontal()
                        .id_salt("autocomplete_scroll")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 8.0;
                                for (idx, item) in suggestions.iter().enumerate() {
                                    let text_w = measure_text(ui.painter(), &item.title, 12.0);
                                    let chip_w = text_w + 24.0;
                                    let (chip_rect, resp) = ui.allocate_exact_size(
                                        Vec2::new(chip_w, 32.0),
                                        Sense::click(),
                                    );
                                    let p = ui.painter();
                                    let fill = if resp.is_pointer_button_down_on() {
                                        pal.blended(pal.secondary_container, pal.dark, 0.08)
                                    } else {
                                        pal.secondary_container
                                    };
                                    p.rect_filled(chip_rect, CornerRadius::same(8), fill);
                                    p.rect_stroke(
                                        chip_rect,
                                        CornerRadius::same(8),
                                        Stroke::new(1.0, pal.outline_variant),
                                        StrokeKind::Inside,
                                    );
                                    paint_text_centered(
                                        p,
                                        chip_rect,
                                        &item.title,
                                        12.0,
                                        pal.on_secondary_container,
                                    );
                                    if resp.clicked() {
                                        events.accept_suggestion = Some(idx);
                                    }
                                }
                            });
                        });
                },
            );
        let _ = inner;
        let close_rect = Rect::from_min_size(
            Pos2::new(header_rect.right() - 44.0, header_rect.center().y - 20.0),
            Vec2::new(40.0, 40.0),
        );
        let close_resp = ui.interact(close_rect, Id::new("dismiss_autocomplete"), Sense::click());
        if close_resp.is_pointer_button_down_on() || close_resp.hovered() {
            painter.circle_filled(
                close_rect.center(),
                18.0,
                with_alpha(pal.on_secondary_container, if close_resp.hovered() { 24 } else { 40 }),
            );
        }
        paint_icon(&painter, close_rect.center(), 20.0, Icon::Close, pal.on_surface);
        if close_resp.clicked() {
            events.dismiss_suggestions = true;
        }
    }

    fn draw_auxiliary_bar(&mut self, ui: &mut Ui, header_rect: Rect, events: &mut SheetEvents) {
        let pal = self.palette;
        let painter = ui.painter();
        let btn_size = Vec2::new(48.0, 32.0);
        let right = header_rect.right() - 8.0;
        let cy = header_rect.center().y;
        if self.snapped {
            let left_rect = Rect::from_min_size(
                Pos2::new(right - btn_size.x * 2.0 - 2.0, cy - btn_size.y / 2.0),
                btn_size,
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(right - btn_size.x, cy - btn_size.y / 2.0),
                btn_size,
            );
            let left_resp = ui.interact(left_rect, Id::new("aux_cursor_left"), Sense::click());
            let right_resp = ui.interact(right_rect, Id::new("aux_cursor_right"), Sense::click());
            let left_shape = CornerRadius {
                nw: 50,
                ne: 10,
                sw: 50,
                se: 10,
            };
            let right_shape = CornerRadius {
                nw: 10,
                ne: 50,
                sw: 10,
                se: 50,
            };
            let fill_a = if left_resp.is_pointer_button_down_on() {
                pal.blended(pal.surface_container_high, pal.dark, 0.08)
            } else {
                pal.surface_container_high
            };
            let fill_b = if right_resp.is_pointer_button_down_on() {
                pal.blended(pal.surface_container_high, pal.dark, 0.08)
            } else {
                pal.surface_container_high
            };
            painter.rect_filled(left_rect, left_shape, fill_a);
            painter.rect_filled(right_rect, right_shape, fill_b);
            paint_icon(
                painter,
                left_rect.center(),
                18.0,
                Icon::ArrowLeft,
                pal.on_surface,
            );
            paint_icon(
                painter,
                right_rect.center(),
                18.0,
                Icon::ArrowRight,
                pal.on_surface,
            );
            if left_resp.clicked() {
                events.actions.push(CalculatorAction::MoveCursor(-1));
            }
            if right_resp.clicked() {
                events.actions.push(CalculatorAction::MoveCursor(1));
            }
        } else {
            let left_rect = Rect::from_min_size(
                Pos2::new(right - btn_size.x * 2.0 - 2.0, cy - btn_size.y / 2.0),
                btn_size,
            );
            let right_rect = Rect::from_min_size(
                Pos2::new(right - btn_size.x, cy - btn_size.y / 2.0),
                btn_size,
            );
            let last_resp = ui.interact(left_rect, Id::new("aux_scroll_bottom"), Sense::click());
            let active_resp = ui.interact(right_rect, Id::new("aux_scroll_active"), Sense::click());
            let left_shape = CornerRadius {
                nw: 50,
                ne: 10,
                sw: 50,
                se: 10,
            };
            let right_shape = CornerRadius {
                nw: 10,
                ne: 50,
                sw: 10,
                se: 50,
            };
            painter.rect_filled(left_rect, left_shape, pal.secondary);
            painter.rect_filled(right_rect, right_shape, pal.secondary);
            paint_icon(
                painter,
                left_rect.center(),
                18.0,
                Icon::MoveToBottom,
                pal.on_secondary,
            );
            paint_icon(
                painter,
                right_rect.center(),
                18.0,
                Icon::Input,
                pal.on_secondary,
            );
            if last_resp.clicked() {
                events.activate_last = true;
            }
            if active_resp.clicked() {
                events.scroll_to_active = true;
            }
        }
    }

    fn draw_keypad(&mut self, ui: &mut Ui, keypad_rect: Rect, events: &mut SheetEvents) {
        let pal = self.palette;
        let settings = self.state.settings.clone();
        let keypad: KeypadDefinition = self.active_keypad().clone();
        let inner_left = keypad_rect.left() + 3.0;
        let inner_w = (keypad_rect.width() - 6.0).max(1.0);
        let mut section_y = keypad_rect.top() + 6.0;
        let now = ui.input(|i| i.time);
        let pointer_pos = ui.input(|i| i.pointer.interact_pos());
        let any_released = ui.input(|i| i.pointer.any_released());
        let painter = ui.painter().clone();

        // Update active press state.
        if let Some(pressed) = &mut self.pressed {
            let elapsed = now - pressed.start_time;
            if pressed.selector {
                let delta_y = pointer_pos.map(|p| p.y - pressed.start_y).unwrap_or(0.0);
                if !pressed.selector_active && (elapsed >= 0.35 || delta_y.abs() > 6.0) {
                    pressed.selector_active = true;
                }
                if pressed.selector_active && !pressed.selector_actions.is_empty() {
                    let steps = (-delta_y / 40.0).round() as isize;
                    let max_idx = pressed.selector_actions.len().saturating_sub(1) as isize;
                    let new_idx = (pressed.selector_start as isize + steps).clamp(0, max_idx) as usize;
                    self.selector_selected.insert(pressed.key_id, new_idx);
                }
            } else if !pressed.long_active
                && elapsed >= 0.50
                && pressed.long.is_some()
            {
                pressed.long_active = true;
            }
            if any_released {
                let pressed = self.pressed.take().unwrap();
                if pressed.selector {
                    let idx = *self
                        .selector_selected
                        .get(&pressed.key_id)
                        .unwrap_or(&pressed.selector_start);
                    if let Some(action) = pressed.selector_actions.get(idx) {
                        events.actions.push(action.clone());
                    }
                } else if pressed.long_active {
                    if let Some(action) = pressed.long {
                        events.actions.push(action);
                    }
                } else {
                    events.actions.push(pressed.click);
                }
            }
        }

        for (section_idx, section) in keypad.sections.iter().enumerate() {
            if section_idx > 0 {
                // spacing counted by section_height; placement below
            }
            let cell_w = ((inner_w - 3.0 * (section.cols as f32 - 1.0)) / section.cols as f32).max(1.0);
            let cell_h = cell_w * section.aspect_ratio;
            for (spec, key_id) in &section.keys {
                let cell_rect = Rect::from_min_size(
                    Pos2::new(
                        inner_left + spec.column as f32 * (cell_w + 3.0),
                        section_y + spec.row as f32 * (cell_h + 3.0),
                    ),
                    Vec2::new(
                        cell_w * spec.column_span as f32 + 3.0 * (spec.column_span as f32 - 1.0),
                        cell_h * spec.row_span as f32 + 3.0 * (spec.row_span as f32 - 1.0),
                    ),
                );
                let key = keypads::calc_key(*key_id);
                let role = key.role();
                let (fill, label_color) = match role {
                    KeyRole::Number => (pal.surface_container_high, pal.on_surface),
                    KeyRole::Operator => (pal.surface_container_highest, pal.on_surface),
                    KeyRole::System => (pal.secondary_container, pal.on_secondary_container),
                };
                let resp = ui.interact(
                    cell_rect,
                    Id::new(("keypad_key", section_idx, *key_id as usize, spec.row, spec.column)),
                    Sense::click_and_drag(),
                );
                let is_current_press = self
                    .pressed
                    .as_ref()
                    .map(|p| p.key_id == *key_id && p.rect == cell_rect)
                    .unwrap_or(false);
                let active_down = resp.is_pointer_button_down_on() || is_current_press;
                let fill = if active_down {
                    pal.blended(fill, pal.dark, 0.10)
                } else if resp.hovered() {
                    pal.blended(fill, pal.dark, 0.05)
                } else {
                    fill
                };
                painter.rect_filled(cell_rect, CornerRadius::same(6), fill);

                // Start press tracking.
                if resp.is_pointer_button_down_on() && self.pressed.is_none() {
                    let start_pos = pointer_pos.unwrap_or(cell_rect.center());
                    let press = match &key {
                        CalcKey::Default { click, long, .. } => PressedKey {
                            key_id: *key_id,
                            click: click.clone(),
                            long: long.clone(),
                            start_time: now,
                            start_y: start_pos.y,
                            long_active: false,
                            selector: false,
                            selector_actions: Vec::new(),
                            selector_start: 0,
                            selector_active: false,
                            rect: cell_rect,
                        },
                        CalcKey::Selector { actions: acts, initial, .. } => {
                            let sel = *self
                                .selector_selected
                                .get(key_id)
                                .unwrap_or(initial);
                            PressedKey {
                                key_id: *key_id,
                                click: CalculatorAction::SubmitCalculation,
                                long: None,
                                start_time: now,
                                start_y: start_pos.y,
                                long_active: false,
                                selector: true,
                                selector_actions: acts.clone(),
                                selector_start: sel,
                                selector_active: false,
                                rect: cell_rect,
                            }
                        }
                    };
                    self.pressed = Some(press);
                }

                // Paint label(s).
                match &key {
                    CalcKey::Default { click, long, .. } => {
                        let current = if is_current_press
                            && self.pressed.as_ref().map(|p| p.long_active).unwrap_or(false)
                        {
                            long.as_ref().unwrap_or(click)
                        } else {
                            click
                        };
                        paint_action_label(
                            &painter,
                            cell_rect,
                            current,
                            &settings,
                            label_color,
                            16.0,
                        );
                        if let Some(long_action) = long {
                            let label = action_label(long_action, &settings);
                            let rect = Rect::from_min_size(
                                Pos2::new(cell_rect.right() - 18.0, cell_rect.top() + 2.0),
                                Vec2::new(16.0, 14.0),
                            );
                            paint_action_label_small(
                                &painter,
                                rect,
                                &label,
                                with_alpha(label_color, 155),
                            );
                        }
                    }
                    CalcKey::Selector { actions: acts, initial, .. } => {
                        let sel = *self.selector_selected.get(key_id).unwrap_or(initial);
                        let action = acts.get(sel).or_else(|| acts.first());
                        paint_chevron(&painter, Pos2::new(cell_rect.center().x, cell_rect.top() + 5.0), 4.0, true, with_alpha(label_color, 155));
                        paint_chevron(&painter, Pos2::new(cell_rect.center().x, cell_rect.bottom() - 5.0), 4.0, false, with_alpha(label_color, 155));
                        if let Some(action) = action {
                            paint_action_label(
                                &painter,
                                cell_rect,
                                action,
                                &settings,
                                label_color,
                                16.0,
                            );
                        }
                    }
                }
            }
            section_y += section_height(section, inner_w) + 3.0;
        }

        // Long-press hint bubble.
        if let Some(pressed) = &self.pressed {
            if !pressed.selector {
                let label_action = if pressed.long_active {
                    pressed.long.as_ref().unwrap_or(&pressed.click)
                } else {
                    &pressed.click
                };
                let label = action_label(label_action, &settings);
                let text = match &label {
                    ActionLabel::Text(t) => t.clone(),
                    _ => label.plain(),
                };
                let w = (measure_text(&painter, &text, 14.0) + 24.0).max(32.0);
                let h = 32.0;
                let center_x = pressed.rect.center().x.clamp(w / 2.0 + 4.0, keypad_rect.right() - w / 2.0 - 4.0);
                let bubble = Rect::from_min_size(
                    Pos2::new(center_x - w / 2.0, pressed.rect.top() - h - 8.0),
                    Vec2::new(w, h),
                );
                painter.rect_filled(bubble, CornerRadius::same(16), pal.surface_variant);
                paint_text_centered(&painter, bubble, &text, 14.0, pal.on_surface_variant);
            }
        }

        // Selector popup.
        if let Some(pressed) = &self.pressed {
            if pressed.selector && pressed.selector_active && !pressed.selector_actions.is_empty() {
                let selected = *self
                    .selector_selected
                    .get(&pressed.key_id)
                    .unwrap_or(&pressed.selector_start);
                let item_h = 40.0;
                let n_items = 5usize;
                let popup_w = 160.0;
                let popup_h = item_h * n_items as f32 + 16.0;
                let key_rect = pressed.rect;
                let center_x = key_rect.center().x.clamp(
                    popup_w / 2.0 + 8.0,
                    keypad_rect.right() - popup_w / 2.0 - 8.0,
                );
                let top_y = (key_rect.top() - popup_h - 12.0).max(8.0);
                let popup_rect = Rect::from_min_size(
                    Pos2::new(center_x - popup_w / 2.0, top_y),
                    Vec2::new(popup_w, popup_h),
                );
                // Draw on a foreground layer so it floats above the list/header.
                let layer_painter = ui.ctx().layer_painter(LayerId::new(
                    Order::Foreground,
                    Id::new("selector_popup_layer"),
                ));
                layer_painter.rect_filled(
                    popup_rect,
                    CornerRadius::same(12),
                    Color32::from_black_alpha(217),
                );
                let list_rect = popup_rect.shrink2(Vec2::new(0.0, 8.0));
                let center_y = list_rect.center().y;
                let count = pressed.selector_actions.len();
                // Upstream shows 5 visible items centered on the selected index.
                let max_visible = n_items as isize;
                let mut visible_actions: Vec<(usize, f32)> = Vec::new();
                for i in 0..count {
                    let offset = i as isize - selected as isize;
                    if offset.abs() < max_visible / 2 + 1 {
                        visible_actions.push((i, center_y + offset as f32 * item_h));
                    }
                }
                let clip = layer_painter.with_clip_rect(list_rect);
                for (i, y) in visible_actions {
                    let action = &pressed.selector_actions[i];
                    let label = action_label(action, &settings);
                    let text = match &label {
                        ActionLabel::Text(t) => t.clone(),
                        _ => label.plain(),
                    };
                    let distance = ((y - center_y).abs() / item_h).clamp(0.0, 2.0);
                    let alpha = (255.0 * (1.0 - distance * 0.3)).clamp(128.0, 255.0) as u8;
                    // Center selected item line; others above/below.
                    let rect = Rect::from_min_size(
                        Pos2::new(popup_rect.left() + 8.0, y - 12.0),
                        Vec2::new(popup_w - 16.0, 24.0),
                    );
                    paint_text_centered(
                        &clip,
                        rect,
                        &text,
                        16.0,
                        Color32::from_rgba_unmultiplied(255, 255, 255, alpha),
                    );
                }
                for dy in [-item_h / 2.0, item_h / 2.0] {
                    layer_painter.line_segment(
                        [
                            Pos2::new(popup_rect.left(), center_y + dy),
                            Pos2::new(popup_rect.right(), center_y + dy),
                        ],
                        Stroke::new(1.0, Color32::from_white_alpha(90)),
                    );
                }
            }
        }
    }

    // ------------------------------------------------------------------------
    // Settings screen
    // ------------------------------------------------------------------------

    fn draw_settings_screen(&mut self, ui: &mut Ui, root: Rect) -> bool {
        let pal = self.palette;
        let painter = ui.painter().with_clip_rect(root);
        painter.rect_filled(root, CornerRadius::ZERO, pal.surface);

        // Top app bar with back arrow and "Settings".
        let top_h = 64.0;
        let top_rect = Rect::from_min_size(root.min, Vec2::new(root.width(), top_h));
        painter.rect_filled(top_rect, CornerRadius::ZERO, pal.surface);
        let back_rect = Rect::from_min_size(
            Pos2::new(top_rect.left() + 4.0, top_rect.center().y - 24.0),
            Vec2::new(48.0, 48.0),
        );
        let back_resp = ui.interact(back_rect, Id::new("settings_back"), Sense::click());
        if back_resp.hovered() || back_resp.is_pointer_button_down_on() {
            painter.circle_filled(back_rect.center(), 20.0, with_alpha(pal.on_surface, 24));
        }
        paint_icon(
            &painter,
            back_rect.center(),
            24.0,
            Icon::ArrowLeft,
            pal.on_surface,
        );
        if back_resp.clicked() {
            self.screen = Screen::Calculator;
        }
        painter.text(
            Pos2::new(top_rect.left() + 56.0, top_rect.center().y),
            Align2::LEFT_CENTER,
            "Settings",
            egui::FontId::proportional(22.0),
            pal.on_surface,
        );

        let mut s = self.state.settings.clone();
        let mut changed = false;
        let mut open_dialog: Option<Dialog> = None;
        let body_rect = Rect::from_min_max(
            Pos2::new(root.left(), top_rect.bottom()),
            root.max,
        );

        ui.scope_builder(
            UiBuilder::new()
                .max_rect(body_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(body_rect);
                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let pad = 16.0;
                        let w = (ui.available_width() - pad * 2.0).max(120.0);
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            ui.vertical(|ui| {
                                ui.set_width(w);
                                ui.spacing_mut().item_spacing.y = 3.0;

                                settings_heading(ui, w, "General", pal);
                                if settings_enum_item(
                                    ui,
                                    w,
                                    "Decimal separator",
                                    decimal_label(s.decimal_separator),
                                    true,
                                    false,
                                    pal,
                                    Id::new("setting_decimal_separator"),
                                )
                                .clicked()
                                {
                                    open_dialog = Some(Dialog::SetDecimalSeparator);
                                }
                                if settings_enum_item(
                                    ui,
                                    w,
                                    "Multiplication sign",
                                    mul_label(s.multiplication_sign),
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_multiplication_sign"),
                                )
                                .clicked()
                                {
                                    open_dialog = Some(Dialog::SetMultiplicationSign);
                                }
                                if settings_enum_item(
                                    ui,
                                    w,
                                    "Division sign",
                                    div_label(s.division_sign),
                                    false,
                                    true,
                                    pal,
                                    Id::new("setting_division_sign"),
                                )
                                .clicked()
                                {
                                    open_dialog = Some(Dialog::SetDivisionSign);
                                }

                                settings_heading(ui, w, "Calculation", pal);
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Preserve structure",
                                    Some("Preserve the input structure as much as possible"),
                                    s.preserve_format,
                                    true,
                                    true,
                                    pal,
                                    Id::new("setting_preserve_format"),
                                )
                                .clicked()
                                {
                                    s.preserve_format = !s.preserve_format;
                                    changed = true;
                                }

                                settings_heading(ui, w, "Output", pal);
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Digit grouping",
                                    None,
                                    s.digit_grouping,
                                    true,
                                    false,
                                    pal,
                                    Id::new("setting_digit_grouping"),
                                )
                                .clicked()
                                {
                                    s.digit_grouping = !s.digit_grouping;
                                    changed = true;
                                }
                                let neg_support = format!(
                                    "Print A{}B⁻¹ instead of A{}B",
                                    s.multiplication_sign_string(),
                                    s.division_sign_string()
                                );
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Negative exponents",
                                    Some(&neg_support),
                                    s.negative_exponents,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_negative_exponents"),
                                )
                                .clicked()
                                {
                                    s.negative_exponents = !s.negative_exponents;
                                    changed = true;
                                }
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Abbreviate names",
                                    Some("Print m instead of meter"),
                                    s.abbreviate_names,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_abbreviate_names"),
                                )
                                .clicked()
                                {
                                    s.abbreviate_names = !s.abbreviate_names;
                                    changed = true;
                                }
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Spacious output",
                                    Some("Use more spaces to improve readability"),
                                    s.spacious_output,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_spacious_output"),
                                )
                                .clicked()
                                {
                                    s.spacious_output = !s.spacious_output;
                                    changed = true;
                                }
                                let prefix_support = format!(
                                    "Print km{}ms instead of Mm{}s",
                                    s.division_sign_string(),
                                    s.division_sign_string()
                                );
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Allow prefix in denominator",
                                    Some(&prefix_support),
                                    s.use_denominator_prefix,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_use_denominator_prefix"),
                                )
                                .clicked()
                                {
                                    s.use_denominator_prefix = !s.use_denominator_prefix;
                                    changed = true;
                                }
                                if settings_switch_item(
                                    ui,
                                    w,
                                    "Isolate units",
                                    Some("Place units at the end of the result"),
                                    s.place_units_separately,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_place_units_separately"),
                                )
                                .clicked()
                                {
                                    s.place_units_separately = !s.place_units_separately;
                                    changed = true;
                                }
                                let exp_label = exp_display_label(s.exp_display, &s);
                                if settings_enum_item(
                                    ui,
                                    w,
                                    "Exp display",
                                    &exp_label,
                                    false,
                                    false,
                                    pal,
                                    Id::new("setting_exp_display"),
                                )
                                .clicked()
                                {
                                    open_dialog = Some(Dialog::SetExpDisplay);
                                }
                                if settings_enum_item(
                                    ui,
                                    w,
                                    "Interval display",
                                    interval_label(s.interval_display),
                                    false,
                                    true,
                                    pal,
                                    Id::new("setting_interval_display"),
                                )
                                .clicked()
                                {
                                    open_dialog = Some(Dialog::SetIntervalDisplay);
                                }
                                ui.add_space(24.0);
                            });
                        });
                    });
            },
        );

        if let Some(dialog) = open_dialog {
            self.dialog = dialog;
        }
        if changed {
            self.state.update_settings(s, &mut self.engine);
        }
        changed
    }

    // ------------------------------------------------------------------------
    // Drawer & dialogs
    // ------------------------------------------------------------------------

    fn draw_drawer(&mut self, ctx: &Context, root: Rect) {
        if !self.drawer_open {
            return;
        }
        let pal = self.palette;
        let drawer_w = 360.0f32.min((root.width() - 56.0).max(240.0));
        let mut open = true;
        let mut close = false;
        let mut dialog: Option<Dialog> = None;
        let modal = Modal::new(Id::new("qalc_drawer_modal"))
            .backdrop_color(Color32::from_black_alpha(82))
            .frame(Frame::NONE)
            .area(
                Area::new(Id::new("qalc_drawer_area"))
                    .fixed_pos(root.left_top())
                    .order(Order::Foreground),
            )
            .show(ctx, |ui| {
                let (panel_rect, _) = ui.allocate_exact_size(
                    Vec2::new(drawer_w, root.height()),
                    Sense::click(),
                );
                let painter = ui.painter().with_clip_rect(panel_rect);
                painter.rect_filled(
                    panel_rect,
                    CornerRadius {
                        nw: 0,
                        ne: 16,
                        sw: 0,
                        se: 16,
                    },
                    pal.surface_container_low,
                );
                // Logo (80 dp) with a soft circular shadow like the reference drawer.
                let logo_center = Pos2::new(panel_rect.left() + drawer_w / 2.0, panel_rect.top() + 70.0);
                painter.circle_filled(
                    logo_center + Vec2::new(0.0, 3.0),
                    42.0,
                    Color32::from_black_alpha(60),
                );
                let logo_rect = Rect::from_center_size(logo_center, Vec2::splat(80.0));
                paint_logo(&painter, logo_rect);

                let item_w = (drawer_w - 24.0).max(100.0);
                let item_x = panel_rect.left() + 12.0;
                let mut y = panel_rect.top() + 140.0;
                let calc_resp = drawer_item(
                    ui,
                    &painter,
                    Rect::from_min_size(Pos2::new(item_x, y), Vec2::new(item_w, 56.0)),
                    Icon::Calculate,
                    "Calculator",
                    self.screen == Screen::Calculator,
                    pal,
                );
                if calc_resp.clicked() {
                    self.screen = Screen::Calculator;
                    close = true;
                }
                y += 56.0;
                // Divider with vertical padding 15.
                let div_rect1 = Rect::from_min_size(Pos2::new(item_x + 13.0, y + 15.0), Vec2::new(item_w - 26.0, 1.0));
                painter.line_segment(
                    [div_rect1.left_center(), div_rect1.right_center()],
                    Stroke::new(1.0, pal.outline_variant),
                );
                y += 31.0;

                // Bottom items.
                let bottom_h = 56.0 + 1.0 + 56.0 + 56.0;
                let bottom_y = (panel_rect.bottom() - bottom_h).max(y + 8.0);
                let clear_resp = drawer_item(
                    ui,
                    &painter,
                    Rect::from_min_size(Pos2::new(item_x, bottom_y), Vec2::new(item_w, 56.0)),
                    Icon::Delete,
                    "Clear history",
                    false,
                    pal,
                );
                if clear_resp.clicked() {
                    dialog = Some(Dialog::ClearHistory);
                    close = true;
                }
                let div_y = bottom_y + 56.0;
                painter.line_segment(
                    [
                        Pos2::new(item_x + 13.0, div_y),
                        Pos2::new(item_x + item_w - 13.0, div_y),
                    ],
                    Stroke::new(1.0, pal.outline_variant),
                );
                let settings_resp = drawer_item(
                    ui,
                    &painter,
                    Rect::from_min_size(Pos2::new(item_x, div_y + 1.0), Vec2::new(item_w, 56.0)),
                    Icon::Settings,
                    "Settings",
                    false,
                    pal,
                );
                if settings_resp.clicked() {
                    self.screen = Screen::Settings;
                    close = true;
                }
                let about_resp = drawer_item(
                    ui,
                    &painter,
                    Rect::from_min_size(Pos2::new(item_x, div_y + 57.0), Vec2::new(item_w, 56.0)),
                    Icon::Info,
                    "About",
                    false,
                    pal,
                );
                if about_resp.clicked() {
                    dialog = Some(Dialog::About);
                    close = true;
                }
            });
        if let Some(d) = dialog {
            self.dialog = d;
        }
        if modal.should_close() || close {
            open = false;
        }
        if !open {
            self.drawer_open = false;
        }
    }

    fn draw_dialog(&mut self, ctx: &Context, root: Rect) -> bool {
        if self.dialog == Dialog::None {
            return false;
        }
        let pal = self.palette;
        let dialog = self.dialog;
        let mut changed = false;
        let mut selected_settings: Option<Settings> = None;
        let mut clear_history = false;
        let mut close_dialog = false;

        let card_w = (root.width() - 48.0).clamp(280.0, 560.0);
        let modal = Modal::new(Id::new("qalc_dialog"))
            .backdrop_color(Color32::from_black_alpha(82))
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(pal.surface_container_high)
                    .corner_radius(CornerRadius::same(16))
                    .shadow(egui::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(80),
                    })
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(card_w);
                        match dialog {
                            Dialog::Angle => {
                                dialog_title(ui, card_w, "Angle unit", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (AngleUnit::Degrees, "Degrees"),
                                    (AngleUnit::Radians, "Radians"),
                                    (AngleUnit::Gradians, "Gradians"),
                                ] {
                                    if radio_row(ui, card_w, label, s.angle_unit == value, pal)
                                        .clicked()
                                    {
                                        s.angle_unit = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::Numerical => {
                                dialog_title(ui, card_w, "Numerical display", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (NumericalDisplayMode::Normal, "Normal"),
                                    (NumericalDisplayMode::Scientific, "Scientific"),
                                    (NumericalDisplayMode::Engineering, "Engineering"),
                                ] {
                                    if radio_row(
                                        ui,
                                        card_w,
                                        label,
                                        s.numerical_display_mode == value,
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        s.numerical_display_mode = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::Fraction => {
                                dialog_title(ui, card_w, "Number fraction format", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (NumberFractionFormat::FractionDecimal, "Decimal"),
                                    (NumberFractionFormat::FractionDecimalExact, "Decimal exact"),
                                    (NumberFractionFormat::FractionFractional, "Fractional"),
                                    (NumberFractionFormat::FractionCombined, "Combined"),
                                    (NumberFractionFormat::FractionPercent, "Percent"),
                                    (NumberFractionFormat::FractionPermille, "Permille"),
                                    (NumberFractionFormat::FractionPermyriad, "Permyriad"),
                                ] {
                                    if radio_row(
                                        ui,
                                        card_w,
                                        label,
                                        s.number_fraction_format == value,
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        s.number_fraction_format = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::Approximation => {
                                dialog_title(ui, card_w, "Approximation mode", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (ApproximationMode::Exact, "Always exact"),
                                    (ApproximationMode::TryExact, "Try exact"),
                                    (ApproximationMode::Approximate, "Approximate"),
                                ] {
                                    if radio_row(
                                        ui,
                                        card_w,
                                        label,
                                        s.approximation_mode == value,
                                        pal,
                                    )
                                    .clicked()
                                    {
                                        s.approximation_mode = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::ClearHistory => {
                                // AlertDialog layout.
                                Frame::new()
                                    .inner_margin(Margin::symmetric(24, 24))
                                    .show(ui, |ui| {
                                        ui.set_width(card_w - 48.0);
                                        paint_icon_on_ui(ui, Icon::Delete, 24.0, pal.on_surface_variant);
                                        ui.add_space(16.0);
                                        let title_galley = ui.painter().layout(
                                            "Clear calculation history?".to_string(),
                                            egui::FontId::proportional(24.0),
                                            pal.on_surface,
                                            card_w - 48.0,
                                        );
                                        let h = title_galley.size().y;
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(card_w - 48.0, h),
                                            Sense::hover(),
                                        );
                                        ui.painter().galley(rect.left_top(), title_galley, pal.on_surface);
                                        ui.add_space(16.0);
                                        let body = ui.painter().layout(
                                            "All history entries will be permanently deleted and cannot be recovered."
                                                .to_string(),
                                            egui::FontId::proportional(14.0),
                                            pal.on_surface_variant,
                                            card_w - 48.0,
                                        );
                                        let h = body.size().y;
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(card_w - 48.0, h),
                                            Sense::hover(),
                                        );
                                        ui.painter().galley(rect.left_top(), body, pal.on_surface_variant);
                                        ui.add_space(24.0);
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if text_button(ui, "Clear", pal.primary, pal).clicked() {
                                                clear_history = true;
                                                close_dialog = true;
                                            }
                                            if text_button(ui, "Cancel", pal.primary, pal).clicked() {
                                                close_dialog = true;
                                            }
                                        });
                                    });
                            }
                            Dialog::About => {
                                let version = self.engine.version.clone();
                                draw_about_content(ui, card_w, &version, pal, ctx);
                            }
                            Dialog::SetDecimalSeparator => {
                                dialog_title(ui, card_w, "Decimal separator", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (crate::settings::DecimalSeparator::Dot, "Dot"),
                                    (crate::settings::DecimalSeparator::Comma, "Comma"),
                                ] {
                                    if radio_row(ui, card_w, label, s.decimal_separator == value, pal)
                                        .clicked()
                                    {
                                        s.decimal_separator = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::SetMultiplicationSign => {
                                dialog_title(ui, card_w, "Multiplication sign", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (crate::settings::MultiplicationSign::Dot, "Dot"),
                                    (crate::settings::MultiplicationSign::X, "Times"),
                                    (crate::settings::MultiplicationSign::Asterisk, "Asterisk"),
                                    (crate::settings::MultiplicationSign::AltDot, "Alt. dot"),
                                ] {
                                    if radio_row(ui, card_w, label, s.multiplication_sign == value, pal)
                                        .clicked()
                                    {
                                        s.multiplication_sign = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::SetDivisionSign => {
                                dialog_title(ui, card_w, "Division sign", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (crate::settings::DivisionSign::Division, "Division"),
                                    (crate::settings::DivisionSign::Slash, "Slash"),
                                    (
                                        crate::settings::DivisionSign::DivisionSlash,
                                        "Division slash",
                                    ),
                                ] {
                                    if radio_row(ui, card_w, label, s.division_sign == value, pal)
                                        .clicked()
                                    {
                                        s.division_sign = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::SetExpDisplay => {
                                dialog_title(ui, card_w, "Exp display", pal);
                                let mut s = self.state.settings.clone();
                                let mul = s.multiplication_sign_string();
                                let labels = [
                                    (
                                        crate::settings::ExpDisplay::PowerOf10,
                                        format!("2.3{mul}10³"),
                                    ),
                                    (crate::settings::ExpDisplay::LowercaseE, "2.3e3".to_string()),
                                    (crate::settings::ExpDisplay::UppercaseE, "2.3E3".to_string()),
                                ];
                                for (value, label) in labels {
                                    if radio_row(ui, card_w, &label, s.exp_display == value, pal)
                                        .clicked()
                                    {
                                        s.exp_display = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::SetIntervalDisplay => {
                                dialog_title(ui, card_w, "Interval display", pal);
                                let mut s = self.state.settings.clone();
                                for (value, label) in [
                                    (crate::settings::IntervalDisplay::Concise, "Concise"),
                                    (crate::settings::IntervalDisplay::Interval, "Interval"),
                                    (crate::settings::IntervalDisplay::PlusMinus, "Plus minus"),
                                    (crate::settings::IntervalDisplay::Midpoint, "Midpoint"),
                                    (crate::settings::IntervalDisplay::Relative, "Relative"),
                                    (
                                        crate::settings::IntervalDisplay::SignificantDigits,
                                        "Significant digits",
                                    ),
                                ] {
                                    if radio_row(ui, card_w, label, s.interval_display == value, pal)
                                        .clicked()
                                    {
                                        s.interval_display = value;
                                        selected_settings = Some(s.clone());
                                        close_dialog = true;
                                    }
                                }
                            }
                            Dialog::None => {}
                        }
                    });
            });
        if modal.should_close() {
            close_dialog = true;
        }
        if let Some(settings) = selected_settings {
            self.state.update_settings(settings, &mut self.engine);
            changed = true;
        }
        if clear_history {
            self.state.clear_history(&mut self.engine);
            self.set_active_tracking();
            self.scroll_to_active = true;
            changed = true;
        }
        if close_dialog {
            self.dialog = Dialog::None;
        }
        changed
    }
}

// ----------------------------------------------------------------------------
// Settings screen helpers
// ----------------------------------------------------------------------------

fn decimal_label(value: crate::settings::DecimalSeparator) -> &'static str {
    use crate::settings::DecimalSeparator as V;
    match value {
        V::Dot => "Dot",
        V::Comma => "Comma",
    }
}

fn mul_label(value: crate::settings::MultiplicationSign) -> &'static str {
    use crate::settings::MultiplicationSign as V;
    match value {
        V::Dot => "Dot",
        V::X => "Times",
        V::Asterisk => "Asterisk",
        V::AltDot => "Alt. dot",
    }
}

fn div_label(value: crate::settings::DivisionSign) -> &'static str {
    use crate::settings::DivisionSign as V;
    match value {
        V::DivisionSlash => "Division slash",
        V::Slash => "Slash",
        V::Division => "Division",
    }
}

fn exp_display_label(value: crate::settings::ExpDisplay, settings: &Settings) -> String {
    use crate::settings::ExpDisplay as V;
    match value {
        V::PowerOf10 => format!("2.3{}10³", settings.multiplication_sign_string()),
        V::LowercaseE => "2.3e3".to_string(),
        V::UppercaseE => "2.3E3".to_string(),
    }
}

fn interval_label(value: crate::settings::IntervalDisplay) -> &'static str {
    use crate::settings::IntervalDisplay as V;
    match value {
        V::Concise => "Concise",
        V::Interval => "Interval",
        V::PlusMinus => "Plus minus",
        V::Midpoint => "Midpoint",
        V::Relative => "Relative",
        V::SignificantDigits => "Significant digits",
    }
}

fn segmented_radius(top: bool, bottom: bool) -> CornerRadius {
    let top_r = if top { 16 } else { 6 };
    let bottom_r = if bottom { 16 } else { 6 };
    CornerRadius {
        nw: top_r,
        ne: top_r,
        sw: bottom_r,
        se: bottom_r,
    }
}

fn settings_heading(ui: &mut Ui, width: f32, text: &str, pal: Palette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::hover());
    ui.painter().text(
        Pos2::new(rect.left() + 16.0, rect.top() + 24.0),
        Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(16.0),
        pal.tertiary,
    );
}

fn settings_enum_item(
    ui: &mut Ui,
    width: f32,
    title: &str,
    value: &str,
    top: bool,
    bottom: bool,
    pal: Palette,
    id: Id,
) -> egui::Response {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 72.0), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    let fill = if resp.hovered() || resp.is_pointer_button_down_on() {
        pal.blended(pal.surface_container_lowest, pal.dark, 0.06)
    } else {
        pal.surface_container_lowest
    };
    painter.rect_filled(rect, segmented_radius(top, bottom), fill);
    painter.text(
        Pos2::new(rect.left() + 16.0, rect.top() + 26.0),
        Align2::LEFT_CENTER,
        title,
        egui::FontId::proportional(16.0),
        pal.on_surface,
    );
    painter.text(
        Pos2::new(rect.left() + 16.0, rect.top() + 50.0),
        Align2::LEFT_CENTER,
        value,
        egui::FontId::proportional(14.0),
        pal.on_surface_variant,
    );
    resp
}

fn settings_switch_item(
    ui: &mut Ui,
    width: f32,
    title: &str,
    supporting: Option<&str>,
    checked: bool,
    top: bool,
    bottom: bool,
    pal: Palette,
    id: Id,
) -> egui::Response {
    let height = if supporting.is_some() { 72.0 } else { 56.0 };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    let fill = if resp.hovered() || resp.is_pointer_button_down_on() {
        pal.blended(pal.surface_container_lowest, pal.dark, 0.06)
    } else {
        pal.surface_container_lowest
    };
    painter.rect_filled(rect, segmented_radius(top, bottom), fill);
    if let Some(support) = supporting {
        painter.text(
            Pos2::new(rect.left() + 16.0, rect.top() + 26.0),
            Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(16.0),
            pal.on_surface,
        );
        painter.text(
            Pos2::new(rect.left() + 16.0, rect.top() + 50.0),
            Align2::LEFT_CENTER,
            support,
            egui::FontId::proportional(13.0),
            pal.on_surface_variant,
        );
    } else {
        painter.text(
            Pos2::new(rect.left() + 16.0, rect.center().y),
            Align2::LEFT_CENTER,
            title,
            egui::FontId::proportional(16.0),
            pal.on_surface,
        );
    }
    // Material 3 switch (52 x 32 track, thumb 24 / 16).
    let track = Rect::from_min_size(
        Pos2::new(rect.right() - 16.0 - 52.0, rect.center().y - 16.0),
        Vec2::new(52.0, 32.0),
    );
    if checked {
        painter.rect_filled(track, CornerRadius::same(16), pal.primary);
    } else {
        painter.rect_filled(track, CornerRadius::same(16), pal.surface_container_highest);
        painter.rect_stroke(
            track,
            CornerRadius::same(16),
            Stroke::new(2.0, pal.outline),
            StrokeKind::Inside,
        );
    }
    if checked {
        painter.circle_filled(
            Pos2::new(track.right() - 16.0, track.center().y),
            12.0,
            pal.on_primary,
        );
    } else {
        painter.circle_filled(
            Pos2::new(track.left() + 16.0, track.center().y),
            8.0,
            pal.outline,
        );
    }
    resp
}

fn paint_logo(painter: &Painter, rect: Rect) {
    let w = rect.width();
    let h = rect.height();
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * w, rect.top() + y * h);
    // Left dark half.
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.center().x, rect.bottom())),
        CornerRadius::ZERO,
        rgb(0x4D4D4D),
    );
    // Right pink vertical gradient, drawn as strips.
    let steps = 12;
    let top = rgb(0xD4279F);
    let bottom = rgb(0xFA3DA3);
    let right = Rect::from_min_max(Pos2::new(rect.center().x, rect.top()), rect.max);
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let mix = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        let color = Color32::from_rgb(
            mix(top.r(), bottom.r(), (t0 + t1) / 2.0),
            mix(top.g(), bottom.g(), (t0 + t1) / 2.0),
            mix(top.b(), bottom.b(), (t0 + t1) / 2.0),
        );
        painter.rect_filled(
            Rect::from_min_max(
                Pos2::new(right.left(), right.top() + t0 * h),
                Pos2::new(right.right(), right.top() + t1 * h),
            ),
            CornerRadius::ZERO,
            color,
        );
    }
    // Subtle white overlay on bottom-left quadrant.
    painter.rect_filled(
        Rect::from_min_max(p(0.0, 0.5), p(0.5, 1.0)),
        CornerRadius::ZERO,
        Color32::from_white_alpha(24),
    );
    // Glyphs.
    let white = rgb(0xF2F2F2);
    painter.text(
        p(0.30, 0.27),
        Align2::CENTER_CENTER,
        "x",
        egui::FontId::proportional(h * 0.44),
        white,
    );
    painter.text(
        p(0.30, 0.72),
        Align2::CENTER_CENTER,
        "Q",
        egui::FontId::proportional(h * 0.40),
        white,
    );
    // Two horizontal bars on the right half.
    for y in [0.46, 0.56] {
        painter.rect_filled(
            Rect::from_min_max(p(0.62, y), p(0.94, y + 0.035)),
            CornerRadius::ZERO,
            Color32::WHITE,
        );
    }
}

fn paint_wrapped(
    ui: &mut Ui,
    width: f32,
    text: &str,
    size: f32,
    color: Color32,
    halign: Align,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple(
        text.to_string(),
        egui::FontId::proportional(size),
        color,
        width,
    );
    job.halign = halign;
    let galley = ui.painter().layout_job(job);
    let h = galley.size().y;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, h), Sense::hover());
    ui.painter().galley(rect.left_top(), galley, color);
    rect
}

fn draw_about_content(ui: &mut Ui, card_w: f32, version: &str, pal: Palette, ctx: &Context) {
    let inner_w = (card_w - 40.0).max(120.0);
    Frame::new()
        .inner_margin(Margin::symmetric(20, 20))
        .show(ui, |ui| {
            ui.set_width(inner_w);
            // Header row: logo + app/libqalculate versions.
            let (rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 64.0), Sense::hover());
            let painter = ui.painter();
            let app_ver = format!("App version {}", env!("CARGO_PKG_VERSION"));
            let lib_ver = format!("libqalculate version {version}");
            let title_w = measure_text(painter, "Qalculate!", 24.0)
                .max(measure_text(painter, &app_ver, 11.0))
                .max(measure_text(painter, &lib_ver, 11.0));
            let total = 50.0 + 12.0 + title_w;
            let x = rect.center().x - total / 2.0;
            let logo_rect = Rect::from_min_size(Pos2::new(x, rect.top() + 6.0), Vec2::splat(50.0));
            paint_logo(painter, logo_rect);
            let tx = x + 50.0 + 12.0;
            painter.text(
                Pos2::new(tx, rect.top()),
                Align2::LEFT_TOP,
                "Qalculate!",
                egui::FontId::proportional(24.0),
                pal.on_surface,
            );
            painter.text(
                Pos2::new(tx, rect.top() + 31.0),
                Align2::LEFT_TOP,
                &app_ver,
                egui::FontId::proportional(11.0),
                pal.on_surface_variant,
            );
            painter.text(
                Pos2::new(tx, rect.top() + 45.0),
                Align2::LEFT_TOP,
                &lib_ver,
                egui::FontId::proportional(11.0),
                pal.on_surface_variant,
            );
            ui.add_space(20.0);
            paint_wrapped(
                ui,
                inner_w,
                "Powerful and versatile multi-purpose calculator based on the almighty Qalculate! desktop calculator.",
                12.0,
                pal.on_surface_variant,
                Align::Center,
            );
            ui.add_space(20.0);

            // GitHub link.
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = inner_w;
            job.halign = Align::Center;
            let prefix = "Check out on ";
            job.append(
                prefix,
                0.0,
                egui::text::TextFormat::simple(
                    egui::FontId::proportional(14.0),
                    pal.on_surface,
                ),
            );
            job.append(
                "GitHub",
                0.0,
                egui::text::TextFormat::simple(
                    egui::FontId::proportional(14.0),
                    pal.primary,
                ),
            );
            let galley = ui.painter().layout_job(job);
            let (link_rect, _) = ui.allocate_exact_size(
                Vec2::new(inner_w, galley.size().y),
                Sense::hover(),
            );
            let text_x = link_rect.center().x - galley.size().x / 2.0;
            ui.painter().galley(
                Pos2::new(text_x, link_rect.top()),
                galley,
                pal.primary,
            );
            let resp = ui.interact(
                link_rect,
                Id::new("about_github_link"),
                Sense::click(),
            );
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(
                    "https://github.com/jherkenhoff/qalculate-android",
                ));
            }
            ui.add_space(20.0);
            let (div_rect, _) = ui.allocate_exact_size(Vec2::new(inner_w, 1.0), Sense::hover());
            ui.painter().line_segment(
                [div_rect.left_center(), div_rect.right_center()],
                Stroke::new(1.0, pal.outline_variant),
            );
            ui.add_space(20.0);
            paint_wrapped(
                ui,
                inner_w,
                "Copyright © 2023 - 2025 Jost Herkenhoff",
                12.0,
                pal.on_surface_variant,
                Align::Center,
            );
            ui.add_space(6.0);

            // License text (whole block opens the GPL).
            let mut job = egui::text::LayoutJob::default();
            job.wrap.max_width = inner_w;
            job.halign = Align::Center;
            let body_fmt = egui::text::TextFormat::simple(
                egui::FontId::proportional(12.0),
                pal.on_surface_variant,
            );
            let link_fmt = egui::text::TextFormat::simple(
                egui::FontId::proportional(12.0),
                pal.primary,
            );
            job.append("This program comes with absolutely no warranty. See the ", 0.0, body_fmt.clone());
            job.append("GNU General Public License, version 2 or later", 0.0, link_fmt);
            job.append(" for details.", 0.0, body_fmt);
            let galley = ui.painter().layout_job(job);
            let (lic_rect, _) = ui.allocate_exact_size(
                Vec2::new(inner_w, galley.size().y),
                Sense::hover(),
            );
            ui.painter().galley(lic_rect.left_top(), galley, pal.on_surface_variant);
            let resp = ui.interact(
                lic_rect,
                Id::new("about_license_link"),
                Sense::click(),
            );
            if resp.hovered() {
                ctx.set_cursor_icon(CursorIcon::PointingHand);
            }
            if resp.clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(
                    "https://www.gnu.org/licenses/old-licenses/gpl-2.0.html",
                ));
            }
            ui.add_space(4.0);
        });
}

// ----------------------------------------------------------------------------
// Small UI helpers
// ----------------------------------------------------------------------------

fn section_height(section: &KeypadSection, inner_w: f32) -> f32 {
    let cell_w = ((inner_w - 3.0 * (section.cols as f32 - 1.0)) / section.cols as f32).max(1.0);
    let cell_h = cell_w * section.aspect_ratio;
    cell_h * section.rows as f32 + 3.0 * (section.rows as f32 - 1.0)
}

fn measure_text(painter: &Painter, text: &str, size: f32) -> f32 {
    painter
        .layout_no_wrap(
            text.to_string(),
            egui::FontId::proportional(size),
            Color32::WHITE,
        )
        .size()
        .x
}

fn paint_text_centered(
    painter: &Painter,
    rect: Rect,
    text: &str,
    size: f32,
    color: Color32,
) {
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(size),
        color,
    );
}

fn paint_action_label(
    painter: &Painter,
    rect: Rect,
    action: &CalculatorAction,
    settings: &Settings,
    color: Color32,
    size: f32,
) {
    let label = action_label(action, settings);
    match label {
        ActionLabel::Text(text) => paint_text_centered(painter, rect, &text, size, color),
        other => paint_action_label_icon(painter, rect, &other, color, 20.0, size),
    }
}

fn paint_action_label_small(
    painter: &Painter,
    rect: Rect,
    label: &ActionLabel,
    color: Color32,
) {
    match label {
        ActionLabel::Text(text) => paint_text_centered(painter, rect, text, 10.0, color),
        other => paint_action_label_icon(painter, rect, other, color, 12.0, 10.0),
    }
}

fn paint_action_label_icon(
    painter: &Painter,
    rect: Rect,
    label: &ActionLabel,
    color: Color32,
    icon_size: f32,
    text_size: f32,
) {
    let icon = match label {
        ActionLabel::Backspace => Some(Icon::Backspace),
        ActionLabel::Return => Some(Icon::Return),
        ActionLabel::ArrowLeft => Some(Icon::ArrowLeft),
        ActionLabel::ArrowRight => Some(Icon::ArrowRight),
        ActionLabel::Undo => Some(Icon::Undo),
        ActionLabel::Redo => Some(Icon::Redo),
        ActionLabel::Text(_) => None,
    };
    if let Some(icon) = icon {
        paint_icon(painter, rect.center(), icon_size, icon, color);
    } else {
        paint_text_centered(painter, rect, &label.plain(), text_size, color);
    }
}

fn paint_chevron(
    painter: &Painter,
    center: Pos2,
    size: f32,
    up: bool,
    color: Color32,
) {
    let stroke = Stroke::new(1.5, color);
    let dir = if up { 1.0 } else { -1.0 };
    painter.line_segment(
        [
            Pos2::new(center.x - size, center.y + size * 0.5 * dir),
            Pos2::new(center.x, center.y - size * 0.5 * dir),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x, center.y - size * 0.5 * dir),
            Pos2::new(center.x + size, center.y + size * 0.5 * dir),
        ],
        stroke,
    );
}

fn draw_text_color(ui: &Ui, text: &str, size: f32, color: Color32) {
    let _ = ui.painter().layout_no_wrap(
        text.to_string(),
        egui::FontId::proportional(size),
        color,
    );
}

fn menu_item(
    ui: &mut Ui,
    width: f32,
    icon: Icon,
    label: &str,
    pal: Palette,
    danger: bool,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 48.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() || resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(pal.on_surface, 20));
    }
    let color = if danger { pal.error } else { pal.on_surface };
    paint_icon(
        painter,
        Pos2::new(rect.left() + 12.0 + 12.0, rect.center().y),
        22.0,
        icon,
        pal.on_surface_variant,
    );
    painter.text(
        Pos2::new(rect.left() + 12.0 + 24.0 + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(16.0),
        color,
    );
    resp
}

fn drawer_item(
    ui: &mut Ui,
    painter: &Painter,
    rect: Rect,
    icon: Icon,
    label: &str,
    selected: bool,
    pal: Palette,
) -> egui::Response {
    let resp = ui.interact(rect, Id::new(("drawer_item", label)), Sense::click());
    if selected {
        painter.rect_filled(rect, CornerRadius::same(28), pal.secondary_container);
    } else if resp.hovered() || resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, CornerRadius::same(28), with_alpha(pal.on_surface, 16));
    }
    let color = if selected {
        pal.on_secondary_container
    } else {
        pal.on_surface_variant
    };
    paint_icon(
        painter,
        Pos2::new(rect.left() + 16.0 + 12.0, rect.center().y),
        24.0,
        icon,
        color,
    );
    painter.text(
        Pos2::new(rect.left() + 16.0 + 24.0 + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(14.0),
        color,
    );
    resp
}

fn dialog_title(ui: &mut Ui, width: f32, title: &str, pal: Palette) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 80.0),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(24.0);
            ui.label(
                RichText::new(title)
                    .size(24.0)
                    .color(pal.on_surface),
            );
        },
    );
}

fn radio_row(
    ui: &mut Ui,
    width: f32,
    label: &str,
    selected: bool,
    pal: Palette,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 56.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() || resp.is_pointer_button_down_on() {
        painter.rect_filled(rect, CornerRadius::ZERO, with_alpha(pal.on_surface, 12));
    }
    let center = Pos2::new(rect.left() + 16.0 + 10.0, rect.center().y);
    if selected {
        painter.circle_stroke(center, 10.0, Stroke::new(2.0, pal.primary));
        painter.circle_filled(center, 5.0, pal.primary);
    } else {
        painter.circle_stroke(center, 10.0, Stroke::new(2.0, pal.on_surface_variant));
    }
    painter.text(
        Pos2::new(center.x + 10.0 + 16.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(16.0),
        pal.on_surface,
    );
    resp
}

fn simple_dialog_text(ui: &mut Ui, width: f32, text: &str, pal: Palette) {
    Frame::new()
        .inner_margin(Margin::symmetric(24, 0))
        .show(ui, |ui| {
            ui.set_width(width - 48.0);
            let galley = ui.painter().layout(
                text.to_string(),
                egui::FontId::proportional(14.0),
                pal.on_surface_variant,
                width - 48.0,
            );
            let h = galley.size().y;
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width - 48.0, h), Sense::hover());
            ui.painter().galley(rect.left_top(), galley, pal.on_surface_variant);
        });
    ui.add_space(24.0);
}

fn dialog_buttons(
    ui: &mut Ui,
    width: f32,
    label: &str,
    pal: Palette,
    close: &mut bool,
) {
    Frame::new()
        .inner_margin(Margin::symmetric(24, 24))
        .show(ui, |ui| {
            ui.set_width(width - 48.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if text_button(ui, label, pal.primary, pal).clicked() {
                    *close = true;
                }
            });
        });
}

fn text_button(ui: &mut Ui, label: &str, color: Color32, pal: Palette) -> egui::Response {
    let w = measure_text(ui.painter(), label, 14.0) + 24.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click());
    if resp.hovered() || resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(20),
            with_alpha(pal.primary, 24),
        );
    }
    paint_text_centered(ui.painter(), rect, label, 14.0, color);
    resp
}

fn paint_icon_on_ui(ui: &mut Ui, icon: Icon, size: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_icon(ui.painter(), rect.center(), size, icon, color);
}

// ----------------------------------------------------------------------------
// eframe App
// ----------------------------------------------------------------------------

impl eframe::App for QalculateApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let root = ui.max_rect();
        let pal = self.palette;

        let mut dirty = self.poll_engine();

        // Background.
        ui.painter()
            .rect_filled(root, CornerRadius::ZERO, pal.background);

        let mut ime_enabled = false;
        if self.screen == Screen::Settings {
            if self.draw_settings_screen(ui, root) {
                dirty = true;
            }
        } else {
            // Top app bar (64 dp).
            let top_h = 64.0;
            let top_rect = Rect::from_min_size(root.min, Vec2::new(root.width(), top_h));
            self.draw_top_bar(ui, top_rect);

            // Compute keypad/sheet geometry.
            ime_enabled = self.active_keypad().ime_enabled;
            let keypad_h = self.keypad_height(root.width());
            let sheet_h = 48.0 + keypad_h;
            let sheet_rect = Rect::from_min_max(
                Pos2::new(root.left(), root.bottom() - sheet_h),
                root.max,
            );
            let list_rect = Rect::from_min_max(
                Pos2::new(root.left(), top_rect.bottom()),
                Pos2::new(root.right(), sheet_rect.top()),
            );

            // Calculation list.
            let list_events = self.draw_calculation_list(ui, list_rect);
            if self.handle_list_events(list_events) {
                dirty = true;
            }

            // Sheet + keypad.
            let sheet_events = self.draw_sheet(ui, sheet_rect);
            if self.handle_sheet_events(sheet_events) {
                dirty = true;
            }
        }

        // IME visibility follows keypad setting and overlays.
        let ime_allowed = ime_allowed_for(
            ime_enabled && self.screen == Screen::Calculator,
            self.drawer_open,
            self.dialog != Dialog::None,
            self.menu_for.is_some(),
        );
        if self.last_ime_allowed != Some(ime_allowed) {
            ctx.send_viewport_cmd(ViewportCommand::IMEAllowed(ime_allowed));
            self.last_ime_allowed = Some(ime_allowed);
        }

        // Row overflow menu.
        if let Some(action) = self.draw_row_menu(&ctx) {
            if self.handle_actions(vec![action]) {
                dirty = true;
            }
        }

        // Drawer overlay.
        self.draw_drawer(&ctx, root);

        // Modal dialogs.
        if self.draw_dialog(&ctx, root) {
            dirty = true;
        }

        // egui-winit enables the IME whenever a focused TextEdit emits an IME
        // request. Clear that request on tabs/overlays where the soft keyboard
        // must stay hidden while keeping the field focusable for keypad input.
        if !ime_allowed {
            ctx.output_mut(|output| {
                output.ime = None;
            });
        }

        if dirty {
            self.save_state();
        }

        // Keep cursor/focus/tab interactions responsive.
        if self.state.selection_dirty || self.scroll_to_active {
            ctx.request_repaint();
        }
        // Avoid dead-code warning for palette dark helper when unused.
        let _ = pal.on_background;
        let _ = pal.on_primary;
        let _ = pal.tertiary_container;
        let _ = pal.on_tertiary_container;
        let _ = pal.surface;
        let _ = pal.surface_container_lowest;
        let _ = pal.error;
        let _ = pal.on_error;
        let _ = pal.on_surface_variant;
        let _ = pal.outline;
        let _ = QalcEngine::library_version;
        let _ = state::default_storage_path;
        let _ = keys_dummy(ui);
    }
}

fn ime_allowed_for(
    keypad_ime_enabled: bool,
    drawer_open: bool,
    dialog_open: bool,
    menu_open: bool,
) -> bool {
    keypad_ime_enabled && !drawer_open && !dialog_open && !menu_open
}

fn keys_dummy(_ui: &mut Ui) -> bool {
    let _ = Key::Escape;
    let _ = CursorIcon::Default;
    let _: Option<Arc<Galley>> = None;
    true
}

#[cfg(test)]
mod tests {
    use super::ime_allowed_for;

    #[test]
    fn ime_only_for_keyboard_tab_without_overlays() {
        assert!(!ime_allowed_for(false, false, false, false));
        assert!(ime_allowed_for(true, false, false, false));
        assert!(!ime_allowed_for(true, true, false, false));
        assert!(!ime_allowed_for(true, false, true, false));
        assert!(!ime_allowed_for(true, false, false, true));
    }
}
