//! Converts libqalculate's colorized HTML output into egui layout jobs.
// SPDX-License-Identifier: GPL-2.0-or-later

use eframe::egui::text::{LayoutJob, TextFormat, TextWrapping};
use eframe::egui::{Align, Color32, FontId, Painter};

#[derive(Clone, Copy, Debug)]
pub struct MathPalette {
    pub red: Color32,
    pub teal: Color32,
    pub olive: Color32,
    pub green: Color32,
}

#[derive(Clone, Debug)]
struct StyleState {
    color: Option<Color32>,
    italic: bool,
    scale: f32,
    valign: Align,
}

impl Default for StyleState {
    fn default() -> Self {
        Self {
            color: None,
            italic: false,
            scale: 1.0,
            valign: Align::BOTTOM,
        }
    }
}

fn find_byte(s: &str, from: usize, needle: char) -> Option<usize> {
    s[from..].find(needle).map(|i| from + i)
}

/// Build a layout job for the HTML-ish markup emitted by libqalculate.
pub fn html_to_job(
    html: &str,
    font_size: f32,
    color: Color32,
    palette: MathPalette,
    wrap_width: f32,
    single_line: bool,
    halign: Align,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.halign = halign;
    job.wrap = TextWrapping {
        max_width: wrap_width,
        max_rows: if single_line { 1 } else { usize::MAX },
        break_anywhere: single_line,
        overflow_character: Some('…'),
    };

    let mut style = StyleState::default();
    let mut stack: Vec<StyleState> = Vec::new();
    let mut i = 0usize;
    let bytes = html.as_bytes();
    while i < html.len() {
        if bytes[i] == b'<' {
            if let Some(rel_end) = html[i..].find('>') {
                let end = i + rel_end;
                let tag = &html[i..=end];
                match tag {
                    "<i>" => {
                        stack.push(style.clone());
                        style.italic = true;
                    }
                    "</i>" | "</sup>" | "</sub>" | "</small>" => {
                        style = stack.pop().unwrap_or_default();
                    }
                    "<sup>" => {
                        stack.push(style.clone());
                        style.scale *= 0.7;
                        style.valign = Align::TOP;
                    }
                    "<sub>" => {
                        stack.push(style.clone());
                        style.scale *= 0.7;
                        style.valign = Align::BOTTOM;
                    }
                    "<small>" => {
                        stack.push(style.clone());
                        style.scale *= 0.7;
                    }
                    "</span>" => {
                        style = stack.pop().unwrap_or_default();
                    }
                    _ if tag.starts_with("<span") => {
                        stack.push(style.clone());
                        if tag.contains("#800000") {
                            style.color = Some(palette.red);
                        } else if tag.contains("#005858") {
                            style.color = Some(palette.teal);
                        } else if tag.contains("#585800") {
                            style.color = Some(palette.olive);
                        } else if tag.contains("#008000") {
                            style.color = Some(palette.green);
                        }
                    }
                    _ => {}
                }
                i = end + 1;
                continue;
            }
        }
        if bytes[i] == b'&' {
            if let Some(semi) = find_byte(html, i, ';') {
                let entity = &html[i..=semi];
                let replacement = match entity {
                    "&nbsp;" => Some(""),
                    "&lt;" => Some("<"),
                    "&gt;" => Some(">"),
                    "&amp;" => Some("&"),
                    "&quot;" => Some("\""),
                    _ => None,
                };
                if let Some(text) = replacement {
                    append_run(&mut job, text, font_size, color, &style);
                    i = semi + 1;
                    continue;
                }
            }
        }
        let next_tag = find_byte(html, i, '<').unwrap_or(html.len());
        let next_entity = find_byte(html, i, '&')
            .filter(|&p| p > i)
            .unwrap_or(html.len());
        let next = next_tag.min(next_entity).max(i + 1);
        let end = next.min(html.len());
        append_run(&mut job, &html[i..end], font_size, color, &style);
        i = end;
    }
    job
}

fn append_run(
    job: &mut LayoutJob,
    text: &str,
    base_size: f32,
    base_color: Color32,
    style: &StyleState,
) {
    if text.is_empty() {
        return;
    }
    let format = TextFormat {
        font_id: FontId::proportional(base_size * style.scale),
        color: style.color.unwrap_or(base_color),
        italics: style.italic,
        valign: style.valign,
        ..Default::default()
    };
    job.append(text, 0.0, format);
}

/// Strip libqalculate markup for clipboard and key insertion.
pub fn html_to_plain(html: &str) -> String {
    let mut out = String::new();
    let mut i = 0usize;
    let bytes = html.as_bytes();
    while i < html.len() {
        if bytes[i] == b'<' {
            if let Some(rel_end) = html[i..].find('>') {
                let end = i + rel_end;
                let tag = &html[i..=end];
                match tag {
                    "<sup>" => out.push_str("^("),
                    "</sup>" => out.push(')'),
                    "<i>" | "</i>" | "</span>" | "<sub>" | "</sub>" | "<small>" | "</small>" => {}
                    _ if tag.starts_with("<span") => {}
                    _ => {}
                }
                i = end + 1;
                continue;
            }
        }
        if bytes[i] == b'&' {
            if let Some(semi) = find_byte(html, i, ';') {
                let entity = &html[i..=semi];
                let replacement = match entity {
                    "&nbsp;" => Some(""),
                    "&lt;" => Some("<"),
                    "&gt;" => Some(">"),
                    "&amp;" => Some("&"),
                    "&quot;" => Some("\""),
                    _ => None,
                };
                if let Some(text) = replacement {
                    out.push_str(text);
                    i = semi + 1;
                    continue;
                }
            }
        }
        let next_tag = find_byte(html, i, '<').unwrap_or(html.len());
        let next_entity = find_byte(html, i, '&')
            .filter(|&p| p > i)
            .unwrap_or(html.len());
        let next = next_tag.min(next_entity).max(i + 1);
        let end = next.min(html.len());
        out.push_str(&html[i..end]);
        i = end;
    }
    out
}

/// Lay out a math string at the largest font size that fits within `max_width`.
pub fn fitted_math_galley(
    painter: &Painter,
    html: &str,
    base_color: Color32,
    palette: MathPalette,
    max_width: f32,
    max_size: f32,
    min_size: f32,
    single_line: bool,
    halign: Align,
) -> std::sync::Arc<eframe::egui::Galley> {
    let mut size = max_size;
    loop {
        let job = html_to_job(
            html,
            size,
            base_color,
            palette,
            f32::INFINITY,
            false,
            halign,
        );
        let galley = painter.layout_job(job);
        if galley.size().x <= max_width || size <= min_size {
            let final_job = html_to_job(
                html,
                size,
                base_color,
                palette,
                max_width.max(1.0),
                single_line,
                halign,
            );
            return painter.layout_job(final_job);
        }
        size = (size - 4.0).max(min_size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_conversion() {
        assert_eq!(html_to_plain("<i>x</i><sup>2</sup> &lt; 5"), "x^(2) < 5");
        assert_eq!(
            html_to_plain("<span style=\"color:#800000\">km</span>/h"),
            "km/h"
        );
        assert_eq!(html_to_plain("a&nbsp;b &amp; c"), "ab & c");
    }

    #[test]
    fn html_job_keeps_text() {
        let job = html_to_job(
            "<sup>2</sup>+<span style=\"color:#005858\">m</span>",
            20.0,
            Color32::WHITE,
            MathPalette {
                red: Color32::RED,
                teal: Color32::GREEN,
                olive: Color32::YELLOW,
                green: Color32::BLUE,
            },
            200.0,
            true,
            Align::RIGHT,
        );
        assert_eq!(job.text, "2+m");
        assert!(job.sections.len() >= 3);
    }
}
