//! Contoh overlay di dalam aplikasi. Meniru tema di `web/overlay.html`; kalau tema di sana
//! diubah, ubah juga di sini. CSS unggahan pengguna tidak bisa digambar di sini.
use super::{theme, App};
use crate::config::{Overlay, RoleStyle};
use crate::model::Platform;
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Color32, CornerRadius, FontFamily, FontId, Rect, Stroke,
    StrokeKind, TextFormat, Ui,
};

/// "#rrggbb"; teks lain dianggap "ikut tema".
pub fn parse_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6)?;
    let v = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = v.to_be_bytes();
    Some([r, g, b])
}

fn rgba(c: [u8; 3], a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// Bentuk satu baris setelah tema dan pilihan pengguna digabung.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub fill: Color32,
    pub alt: Color32,
    pub border: f32,
    /// `None` = ikut warna sorotan (atau aksen).
    pub border_color: Option<Color32>,
    pub radius: f32,
    pub gap: f32,
    pub text: Color32,
    pub name: Option<Color32>,
    /// Garis warna di sisi kiri untuk baris yang disorot.
    pub bar: bool,
    /// Lebar mengikuti isi.
    pub hug: bool,
    pub outline: bool,
}

pub fn row_style(o: &Overlay) -> Row {
    let em = o.font_size as f32;
    let accent = parse_hex(&o.accent).unwrap_or([145, 66, 255]);
    let text = parse_hex(&o.text_color).unwrap_or([255; 3]);
    let base = Row {
        fill: rgba([12, 11, 15], 235),
        alt: rgba([28, 27, 31], 235),
        border: 0.0,
        border_color: None,
        radius: 0.0,
        gap: 0.0,
        text: rgba(text, 255),
        name: None,
        bar: false,
        hug: false,
        outline: false,
    };
    let same = |fill: Color32, row: Row| Row {
        fill,
        alt: fill,
        ..row
    };
    let mut row = match o.theme.as_str() {
        "bubble" => same(
            rgba([22, 20, 28], 235),
            Row {
                border: 1.0,
                radius: em * 1.1,
                gap: em * 0.45,
                hug: true,
                ..base
            },
        ),
        "minimal" => same(
            Color32::TRANSPARENT,
            Row {
                outline: true,
                ..base
            },
        ),
        "neon" => same(
            rgba([10, 0, 24], 200),
            Row {
                border: 1.5,
                border_color: Some(rgba(accent, 255)),
                radius: em * 0.6,
                gap: em * 0.55,
                ..base
            },
        ),
        "card" => same(
            Color32::WHITE,
            Row {
                text: Color32::from_rgb(27, 29, 36),
                name: Some(Color32::from_rgb(27, 29, 36)),
                radius: em * 0.8,
                gap: em * 0.5,
                bar: true,
                ..base
            },
        ),
        "terminal" => same(
            rgba([0, 0, 0], 210),
            Row {
                text: Color32::from_rgb(92, 255, 122),
                name: Some(Color32::from_rgb(182, 255, 196)),
                ..base
            },
        ),
        "glass" => same(
            rgba([255, 255, 255], 38),
            Row {
                border: 1.0,
                border_color: Some(rgba([255, 255, 255], 70)),
                radius: em,
                gap: em * 0.45,
                bar: true,
                ..base
            },
        ),
        "pill" => same(
            rgba([12, 11, 15], 230),
            Row {
                radius: em * 2.0,
                gap: em * 0.5,
                hug: true,
                ..base
            },
        ),
        _ => Row {
            border: 1.0,
            border_color: Some(Color32::BLACK),
            bar: true,
            ..base
        },
    };
    let alpha = o
        .row_opacity
        .map_or(235, |v| (v.min(100) * 255 / 100) as u8);
    if let Some(c) = parse_hex(&o.row_color) {
        row.fill = rgba(c, alpha);
        row.alt = rgba(c, (u32::from(alpha) * 85 / 100) as u8);
    } else if let Some(v) = o.row_opacity {
        let factor = (v.min(100) as f32 / 100.0).max(0.05);
        row.fill = row.fill.gamma_multiply(factor);
        row.alt = row.alt.gamma_multiply(factor);
    }
    if let Some(c) = parse_hex(&o.row_alt_color) {
        row.alt = rgba(c, alpha);
    }
    if let Some(c) = parse_hex(&o.border_color) {
        row.border_color = Some(rgba(c, 255));
        row.border = row.border.max(1.0);
    }
    if let Some(w) = o.border_width {
        row.border = w as f32;
        row.border_color.get_or_insert(Color32::BLACK);
    }
    if let Some(r) = o.radius {
        row.radius = r as f32;
    }
    if let Some(g) = o.gap {
        row.gap = g as f32;
    }
    if let Some(c) = parse_hex(&o.name_color) {
        row.name = Some(rgba(c, 255));
    }
    row.outline |= o.text_outline;
    row
}

struct Sample {
    platform: Platform,
    name: &'static str,
    note: &'static str,
    text: &'static str,
    amount: &'static str,
    /// Peran untuk warna nama dan sorotan: moderator atau member.
    role: Option<fn(&crate::config::Appearance) -> &RoleStyle>,
    gift: bool,
    bot: bool,
    system: bool,
}

const PLAIN: Sample = Sample {
    platform: Platform::Youtube,
    name: "",
    note: "",
    text: "",
    amount: "",
    role: None,
    gift: false,
    bot: false,
    system: false,
};

fn samples() -> [Sample; 6] {
    [
        Sample {
            platform: Platform::Twitch,
            name: "budi_mod",
            text: "ingat baca aturan ya",
            role: Some(|a| &a.moderator),
            ..PLAIN
        },
        Sample {
            platform: Platform::Kick,
            name: "agus",
            text: "gas terus bang",
            ..PLAIN
        },
        Sample {
            platform: Platform::Tiktok,
            name: "Dewi",
            note: "Rose x5",
            amount: "5",
            gift: true,
            ..PLAIN
        },
        Sample {
            platform: Platform::Twitch,
            name: "Nightbot",
            text: "jangan lupa follow!",
            bot: true,
            ..PLAIN
        },
        Sample {
            platform: Platform::System,
            name: "Henosis",
            text: "YouTube tersambung",
            system: true,
            ..PLAIN
        },
        Sample {
            name: "Sari",
            text: "halo semua",
            role: Some(|a| &a.member),
            ..PLAIN
        },
    ]
}

/// Latar kotak-kotak supaya bagian tembus pandang kelihatan.
fn checkerboard(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, 8.0, Color32::from_gray(52));
    let cell = 12.0;
    let (columns, rows) = (
        (rect.width() / cell).ceil() as i32,
        (rect.height() / cell).ceil() as i32,
    );
    for y in 0..rows {
        for x in (y % 2..columns).step_by(2) {
            let at = rect.min + vec2(x as f32 * cell, y as f32 * cell);
            let square = Rect::from_min_size(at, vec2(cell, cell)).intersect(rect);
            painter.rect_filled(square, 0.0, Color32::from_gray(66));
        }
    }
}

impl App {
    fn overlay_font(&self, o: &Overlay, size: f32, strong: bool) -> FontId {
        if o.theme == "terminal" && o.font.is_empty() {
            return FontId::monospace(size);
        }
        if o.font == "montserrat" {
            return if strong {
                theme::bold(size)
            } else {
                FontId::proportional(size)
            };
        }
        let name = if strong { "chat-bold" } else { "chat" };
        FontId::new(size, FontFamily::Name(name.into()))
    }

    /// Contoh overlay chat, ikut berubah mengikuti pengaturan yang sedang diubah.
    pub(super) fn chat_preview(&self, ui: &mut Ui, height: f32) {
        let o = &self.cfg.overlay;
        let a = &self.cfg.appearance;
        let style = row_style(o);
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        checkerboard(&painter, rect);
        self.icons.look(a);
        let size = (o.font_size as f32).min(32.0);
        let (pad_x, pad_y) = (size * 0.65, size * 0.35);
        let inner = rect.shrink(8.0);
        let gift = parse_hex(&o.gift_color).unwrap_or(a.gift_color);

        let shown = samples()
            .into_iter()
            .filter(|s| {
                let has = |key: &str| self.cfg.show.overlay.iter().any(|h| h == key);
                !(s.gift && has("gift") || s.bot && has("bot") || s.system && has("system"))
                    && !(!s.system && has(s.platform.id()))
            })
            .take(o.max_messages.max(1) as usize);
        let rows: Vec<_> = shown
            .map(|s| {
                let format = |color: Color32, strong: bool, font_size: f32| TextFormat {
                    font_id: self.overlay_font(o, font_size, strong),
                    color,
                    valign: egui::Align::Center,
                    ..Default::default()
                };
                let role = s.role.map(|pick| pick(a)).filter(|r| r.enabled);
                let mut job = LayoutJob::default();
                let name_color = role
                    .map(|r| rgba(r.color, 255))
                    .or(style.name)
                    .unwrap_or(Color32::from_rgb(196, 199, 212));
                let name = if o.theme == "terminal" {
                    format!("{} > ", s.name)
                } else {
                    format!("{}  ", s.name)
                };
                job.append(&name, 0.0, format(name_color, true, size));
                if !s.amount.is_empty() {
                    let amount = format!("{}  ", s.amount);
                    job.append(&amount, 0.0, format(rgba(gift, 255), true, size * 0.8));
                }
                if !s.note.is_empty() {
                    let dim = style.text.gamma_multiply(0.6);
                    job.append(s.note, 0.0, format(dim, false, size));
                }
                job.append(s.text, 0.0, format(style.text, false, size));
                let logo = if o.show_platform && !s.system {
                    size * 1.2 + size * 0.5
                } else {
                    0.0
                };
                let picture = if s.gift { size * 1.5 } else { 0.0 };
                job.wrap.max_width = (inner.width() - pad_x * 2.0 - logo - picture).max(40.0);
                let galley = painter.layout_job(job);
                let highlight = if s.gift {
                    Some(gift)
                } else {
                    role.filter(|_| a.highlight_roles).map(|r| r.color)
                };
                (s, galley, logo, highlight)
            })
            .collect();

        let total: f32 = rows
            .iter()
            .map(|r| r.1.size().y + pad_y * 2.0 + style.gap)
            .sum();
        let mut y = if o.align_bottom {
            inner.max.y - total + style.gap
        } else {
            inner.min.y
        };
        let accent = parse_hex(&o.accent).unwrap_or([145, 66, 255]);
        for (i, (s, galley, logo, highlight)) in rows.into_iter().enumerate() {
            let width = if style.hug {
                let picture = if s.gift { size * 1.5 } else { 0.0 };
                (galley.size().x + logo + picture + pad_x * 2.0).min(inner.width())
            } else {
                inner.width()
            };
            let row = Rect::from_min_size(
                pos2(inner.min.x, y),
                vec2(width, galley.size().y + pad_y * 2.0),
            );
            let radius = style.radius.min(row.height() / 2.0);
            painter.rect_filled(row, radius, if i % 2 == 1 { style.alt } else { style.fill });
            if style.border > 0.0 {
                let color = style
                    .border_color
                    .unwrap_or_else(|| rgba(highlight.unwrap_or(accent), 110));
                painter.rect_stroke(
                    row,
                    radius,
                    Stroke::new(style.border, color),
                    StrokeKind::Inside,
                );
            }
            if style.bar {
                if let Some(c) = highlight {
                    let bar = Rect::from_min_size(row.min, vec2(3.0, row.height()));
                    painter.rect_filled(bar, CornerRadius::ZERO, rgba(c, 255));
                }
            }
            if logo > 0.0 {
                let side = size * 1.2;
                let at = Rect::from_min_size(
                    pos2(row.min.x + pad_x, row.center().y - side / 2.0),
                    vec2(side, side),
                );
                self.icons.paint_platform(&painter, at, s.platform);
            }
            let at = pos2(row.min.x + pad_x + logo, row.min.y + pad_y);
            if style.outline {
                painter.galley_with_override_text_color(
                    at + vec2(1.0, 1.0),
                    galley.clone(),
                    Color32::BLACK,
                );
            }
            let end = at.x + galley.size().x;
            painter.galley(at, galley, style.text);
            if s.gift {
                if let Some(texture) = self.icons.emoji(ui.ctx(), "\u{1f381}") {
                    let box_ = Rect::from_min_size(
                        pos2(end + size * 0.3, row.center().y - size * 0.6),
                        vec2(size * 1.2, size * 1.2),
                    );
                    painter.image(texture, box_, super::chat::zoomed(1.0), Color32::WHITE);
                }
            }
            y += row.height() + style.gap;
        }
    }

    /// Contoh overlay alert gift (link terpisah).
    pub(super) fn alert_preview(&self, ui: &mut Ui, height: f32) {
        let o = &self.cfg.alert;
        let a = &self.cfg.appearance;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        checkerboard(&painter, rect);
        self.icons.look(a);
        let size = (o.alert_size as f32).min(32.0);
        let gift = parse_hex(&o.gift_color).unwrap_or(a.gift_color);
        let height = size * 3.0;
        let top = match o.alert_position.as_str() {
            "center" => rect.center().y - height / 2.0,
            "bottom" => rect.max.y - height - 8.0,
            _ => rect.min.y + 8.0,
        };
        let card = Rect::from_min_size(
            pos2(rect.min.x + rect.width() * 0.06, top),
            vec2(rect.width() * 0.88, height),
        );
        // Tema klasik = kartu gelap bergaris; tema lain meniru baris overlay chat.
        let themed = (o.theme != crate::config::ALERT_THEME).then(|| row_style(o));
        let (radius, fill, stroke, text) = match &themed {
            Some(r) => (
                r.radius.min(card.height() / 2.0),
                r.fill,
                Stroke::new(r.border, r.border_color.unwrap_or_else(|| rgba(gift, 180))),
                r.text,
            ),
            None => (
                16.0,
                rgba([22, 17, 32], 247),
                Stroke::new(2.0, rgba(gift, 255)),
                Color32::WHITE,
            ),
        };
        painter.rect_filled(card, radius, fill);
        painter.rect_stroke(card, radius, stroke, StrokeKind::Inside);
        let logo = Rect::from_min_size(
            pos2(card.min.x + size, card.center().y - size * 0.9),
            vec2(size * 1.8, size * 1.8),
        );
        self.icons.paint_platform(&painter, logo, Platform::Tiktok);
        let format = |color: Color32, strong: bool| TextFormat {
            font_id: self.overlay_font(o, size, strong),
            color,
            ..Default::default()
        };
        let mut job = LayoutJob::default();
        let name = parse_hex(&o.name_color).map_or(text, |c| rgba(c, 255));
        job.append("Dewi  ", 0.0, format(name, true));
        job.append("Rose x5", 0.0, format(text.gamma_multiply(0.6), false));
        job.wrap.max_width = (card.width() - size * 8.0).max(40.0);
        let galley = painter.layout_job(job);
        let at = pos2(
            logo.max.x + size * 0.6,
            card.center().y - galley.size().y / 2.0,
        );
        painter.galley(at, galley, Color32::WHITE);
        let amount = painter.layout_no_wrap(
            "5".into(),
            self.overlay_font(o, size, true),
            rgba(gift, 255),
        );
        let pill_size = amount.size() + vec2(size, size * 0.4);
        let pill = Rect::from_min_size(
            pos2(
                card.max.x - pill_size.x - size * 0.6,
                card.center().y - pill_size.y / 2.0,
            ),
            pill_size,
        );
        painter.rect_filled(pill, pill.height() / 2.0, rgba(gift, 60));
        painter.galley(pill.center() - amount.size() / 2.0, amount, Color32::WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_replace_theme_values() {
        assert_eq!(parse_hex("#0a0B0c"), Some([10, 11, 12]));
        assert_eq!(parse_hex("merah"), None);
        assert_eq!(parse_hex("#+1+2+3"), None);
        let mut o = Overlay::default();
        assert_eq!(row_style(&o).border, 1.0);
        o.row_color = "#ff0000".into();
        o.row_opacity = Some(100);
        o.border_width = Some(0);
        o.radius = Some(9);
        let row = row_style(&o);
        assert_eq!(row.fill, Color32::from_rgb(255, 0, 0));
        assert_eq!((row.border, row.radius), (0.0, 9.0));
        for name in crate::config::THEMES {
            o.theme = name.into();
            assert_eq!(row_style(&o).radius, 9.0);
        }
    }
}
