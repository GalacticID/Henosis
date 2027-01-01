//! Tampilan live chat: dipakai di tab LiveChat dan di jendela pop-out.
use super::images::Image;
use super::{theme, App, Edge, LiveTab, Page, Tab};
use crate::config::{ChatMode, LogoPos, RoleStyle};
use crate::hub::active_toasts;
use crate::model::{Kind, Message, Platform, Status};
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Color32, CornerRadius, Rect, Sense, Stroke, TextFormat,
    TextureHandle, ViewportCommand,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use theme::{bold, rgb, Icon};

/// Baris yang digambar per panel; sisanya tetap ada untuk pencarian.
const RENDER_LIMIT: usize = 200;
const FRAME: Duration = Duration::from_millis(33);
const AVATAR_COLORS: [Color32; 8] = [
    Color32::from_rgb(196, 76, 120),
    Color32::from_rgb(90, 110, 210),
    Color32::from_rgb(46, 140, 120),
    Color32::from_rgb(180, 110, 40),
    Color32::from_rgb(130, 80, 200),
    Color32::from_rgb(70, 130, 180),
    Color32::from_rgb(160, 70, 70),
    Color32::from_rgb(100, 130, 60),
];

fn uv() -> Rect {
    Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Logo platform, emoji ikon peran, dan gambar milik pengguna.
pub struct Icons {
    /// Nama -> (berwarna, hitam-putih).
    textures: HashMap<String, (TextureHandle, TextureHandle)>,
    /// Emoji, kotak ikon peran, dan gambar pengguna; dibuat saat pertama dipakai.
    cache: RefCell<HashMap<String, Option<TextureHandle>>>,
    pub mono: Cell<bool>,
    /// Pakai logo asli Saweria/Tako, bukan koin.
    pub brand: Cell<bool>,
}

fn upload(ctx: &egui::Context, name: &str, img: &image::RgbaImage) -> TextureHandle {
    let size = [img.width() as usize, img.height() as usize];
    let pixels = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
}

/// Gambar milik pengguna di folder data; dibatasi supaya tidak memakan RAM.
fn user_image(path: &std::path::Path) -> Option<image::DynamicImage> {
    if std::fs::metadata(path).ok()?.len() > 1_000_000 {
        return None;
    }
    image::open(path).ok()
}

/// Geseran salinan hitam di belakang teks pop-out tanpa latar.
fn text_effect(a: &crate::config::Appearance, bubbles: bool) -> Vec<egui::Vec2> {
    let d = a.effect_size;
    if bubbles {
        return vec![vec2(1.0, 1.0)];
    }
    if d <= 0.0 {
        Vec::new()
    } else if a.text_effect == "outline" {
        [-1.0, 0.0, 1.0]
            .into_iter()
            .flat_map(|x: f32| [-1.0, 0.0, 1.0].map(|y: f32| vec2(x * d, y * d)))
            .filter(|v| *v != egui::Vec2::ZERO)
            .collect()
    } else {
        vec![vec2(d * 0.5, d * 0.5), vec2(d, d)]
    }
}

impl Icons {
    pub fn load(ctx: &egui::Context, dir: &std::path::Path) -> Self {
        // `tone` memilih cara membuat versi hitam-putih; gambar pengguna memakai cara umum.
        let styled = |name: &str, tone: &str, img: image::DynamicImage| {
            let img = img.thumbnail(64, 64).to_rgba8();
            let pair = (
                upload(ctx, name, &img),
                upload(
                    ctx,
                    &format!("{name}-mono"),
                    &crate::model::mono_logo(tone, &img),
                ),
            );
            (name.to_string(), pair)
        };
        let pair = |name: &str, img: image::DynamicImage| styled(name, "", img);
        let mut textures: HashMap<_, _> = Platform::CONNECTABLE
            .into_iter()
            .filter_map(|p| {
                let img = image::load_from_memory(p.logo()?).ok()?;
                Some(styled(p.id(), p.id(), img))
            })
            .collect();
        textures.extend(Platform::CONNECTABLE.into_iter().filter_map(|p| {
            Some(pair(
                p.id(),
                user_image(&dir.join(format!("{}.png", p.id())))?,
            ))
        }));
        textures.extend(Platform::CONNECTABLE.into_iter().filter_map(|p| {
            let img = image::load_from_memory(p.brand_logo()?).ok()?;
            let name = format!("{}-brand", p.id());
            Some(styled(&name, &name, img))
        }));
        // Ikon koin: bawaan, bisa diganti per platform lewat coin-<platform>.png.
        if let Ok(img) = image::load_from_memory(include_bytes!("../../assets/platforms/coin.png"))
        {
            textures.extend([pair("coin", img)]);
        }
        if let Ok(img) =
            image::load_from_memory(include_bytes!("../../assets/platforms/coin-tiktok.png"))
        {
            textures.extend([pair("coin-tiktok", img)]);
        }
        textures.extend(Platform::CHAT.into_iter().filter_map(|p| {
            let name = format!("coin-{}", p.id());
            let img = user_image(&dir.join(format!("{name}.png")))?;
            Some(pair(&name, img))
        }));
        Self {
            textures,
            cache: RefCell::default(),
            mono: Cell::new(false),
            brand: Cell::new(false),
        }
    }

    pub fn coin(&self, p: Platform) -> Option<egui::TextureId> {
        self.textures
            .get(&format!("coin-{}", p.id()))
            .or_else(|| self.textures.get("coin"))
            .map(|t| t.0.id())
    }

    fn cached(
        &self,
        ctx: &egui::Context,
        key: &str,
        make: impl FnOnce() -> Option<egui::ColorImage>,
    ) -> Option<egui::TextureId> {
        let mut cache = self.cache.borrow_mut();
        // Warna peran bisa digeser terus di pengaturan; jangan biarkan cache membengkak.
        if cache.len() > 200 {
            cache.clear();
        }
        if !cache.contains_key(key) {
            let texture =
                make().map(|img| ctx.load_texture(key, img, egui::TextureOptions::LINEAR));
            cache.insert(key.to_string(), texture);
        }
        cache.get(key)?.as_ref().map(TextureHandle::id)
    }

    /// Buang gambar yang sudah dibuat (dipakai setelah paket emoji berubah).
    pub fn forget(&self) {
        self.cache.borrow_mut().clear();
    }

    /// Emoji berwarna (font Google).
    pub fn emoji(&self, ctx: &egui::Context, icon: &str) -> Option<egui::TextureId> {
        self.cached(ctx, icon, || {
            super::images::decode(crate::model::emoji_png(icon))
        })
    }

    /// Ikon peran: gambar pengguna, ikon bawaan dalam kotak berwarna, atau emoji.
    pub fn role(
        &self,
        ctx: &egui::Context,
        role: &str,
        style: &RoleStyle,
    ) -> Option<egui::TextureId> {
        if !style.image.is_empty() {
            let custom = self.cached(ctx, &style.image, || {
                let bytes = std::fs::read(&style.image)
                    .ok()
                    .filter(|b| b.len() <= 5_000_000)?;
                super::images::decode(&bytes)
            });
            if custom.is_some() {
                return custom;
            }
        }
        if style.icon == crate::config::BUILTIN_ICON {
            let key = format!("role-{role}-{:?}", style.color);
            return self.cached(ctx, &key, || {
                let img = crate::model::role_badge(role, style.color)?;
                Some(egui::ColorImage::from_rgba_unmultiplied(
                    [img.width() as usize, img.height() as usize],
                    img.as_raw(),
                ))
            });
        }
        self.emoji(ctx, &style.icon)
    }

    /// Pilihan logo mengikuti pengaturan tampilan.
    pub fn look(&self, a: &crate::config::Appearance) {
        self.mono.set(a.mono_logos);
        self.brand.set(a.donation_logos);
    }

    pub fn paint_platform(&self, painter: &egui::Painter, rect: Rect, p: Platform) {
        let brand = (self.brand.get() && p.brand_logo().is_some())
            .then(|| self.textures.get(&format!("{}-brand", p.id())))
            .flatten();
        if let Some((color, gray)) = brand.or_else(|| self.textures.get(p.id())) {
            let t = if self.mono.get() { gray } else { color };
            painter.image(t.id(), rect, uv(), Color32::WHITE);
        } else {
            painter.circle_filled(rect.center(), rect.width() / 2.0, rgb(p.color()));
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                p.short(),
                bold(rect.height() * 0.45),
                Color32::WHITE,
            );
        }
    }

    pub fn platform(&self, ui: &mut egui::Ui, p: Platform, size: f32) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        self.paint_platform(ui.painter(), rect, p);
        response.on_hover_text(p.name())
    }
}

/// Potongan gambar yang diperbesar di tengah.
pub fn zoomed(zoom: f32) -> Rect {
    let half = 0.5 / zoom.max(1.0);
    Rect::from_min_max(pos2(0.5 - half, 0.5 - half), pos2(0.5 + half, 0.5 + half))
}

/// Posisi kode emote; emote pihak ketiga hanya cocok sebagai kata utuh.
fn find_code(text: &str, e: &crate::model::Emote) -> Option<usize> {
    if !e.word {
        return text.find(&e.code);
    }
    text.match_indices(&e.code).map(|(i, _)| i).find(|&i| {
        let before = text[..i].chars().next_back();
        let after = text[i + e.code.len()..].chars().next();
        before.is_none_or(char::is_whitespace) && after.is_none_or(char::is_whitespace)
    })
}

/// Teks berisi gambar sisipan (emote, ikon, gift).
struct Rich {
    job: LayoutJob,
    chars: usize,
    /// Posisi karakter, ukuran, tekstur, potongan.
    images: Vec<(usize, f32, egui::TextureId, Rect)>,
}

impl Rich {
    fn new() -> Self {
        Self {
            job: LayoutJob::default(),
            chars: 0,
            images: Vec::new(),
        }
    }

    fn text(&mut self, text: &str, format: TextFormat) {
        self.chars += text.chars().count();
        self.job.append(text, 0.0, format);
    }

    /// Spasi selebar `size` disediakan untuk gambar; `None` = masih diunduh.
    fn image(&mut self, texture: Option<egui::TextureId>, size: f32, uv: Rect) {
        if let Some(t) = texture {
            self.images.push((self.chars, size, t, uv));
        }
        self.text("\u{2003}", format(size, Color32::TRANSPARENT, false));
    }

    fn paint(
        painter: &egui::Painter,
        galley: &egui::Galley,
        at: egui::Pos2,
        images: &[(usize, f32, egui::TextureId, Rect)],
    ) {
        for &(index, size, texture, uv) in images {
            let cursor = galley.pos_from_cursor(egui::text::CCursor::new(index + 1));
            if cursor.center().y > galley.size().y {
                continue;
            }
            let center = at + vec2(cursor.min.x - size / 2.0, cursor.center().y);
            let rect = Rect::from_center_size(center, vec2(size, size));
            painter.image(texture, rect, uv, Color32::WHITE);
        }
    }
}

/// Jam:menit menurut zona waktu komputer.
fn local_time(time_ms: u64) -> String {
    chrono::DateTime::from_timestamp_millis(time_ms as i64).map_or_else(String::new, |t| {
        t.with_timezone(&chrono::Local).format("%H:%M").to_string()
    })
}

/// Kata pencarian dan pesan yang dibekukan.
type Snapshot = (String, Arc<Vec<Arc<Message>>>);

/// Huruf isi chat (font sekunder).
fn chat_font(size: f32, strong: bool) -> egui::FontId {
    let name = if strong { "chat-bold" } else { "chat" };
    egui::FontId::new(size, egui::FontFamily::Name(name.into()))
}

fn format(size: f32, color: Color32, strong: bool) -> TextFormat {
    TextFormat {
        font_id: chat_font(size, strong),
        color,
        valign: egui::Align::Center,
        ..Default::default()
    }
}

fn lighten(c: [u8; 3], t: f32) -> [u8; 3] {
    c.map(|v| (f32::from(v) + (255.0 - f32::from(v)) * t) as u8)
}

fn tint(c: [u8; 3], alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha)
}

enum Action {
    Favorite(String, bool),
    Bot(String, bool),
    Hide(String),
}

impl App {
    fn avatar(&self, painter: &egui::Painter, rect: Rect, m: &Message, badge_logo: bool) {
        let hash = m
            .user
            .bytes()
            .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b.into()));
        let center = rect.center();
        painter.circle_filled(
            center,
            rect.width() / 2.0,
            AVATAR_COLORS[hash % AVATAR_COLORS.len()],
        );
        let initial: String = m
            .user
            .chars()
            .find(|c| c.is_alphanumeric())
            .map(|c| c.to_uppercase().collect())
            .unwrap_or_else(|| "?".into());
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            initial,
            bold(rect.height() * 0.48),
            Color32::WHITE,
        );
        if !badge_logo {
            return;
        }
        // Lencana platform di kanan bawah avatar.
        let side = rect.width() * 0.55;
        let badge = Rect::from_center_size(rect.right_bottom() - vec2(2.0, 2.0), vec2(side, side));
        self.icons.paint_platform(painter, badge, m.platform);
    }

    /// Teks pesan dengan emote channel digambar sebagai gambar.
    fn message_text(
        &self,
        ctx: &egui::Context,
        out: &mut Rich,
        m: &Message,
        size: f32,
        color: Color32,
    ) {
        let mut rest = m.text.as_str();
        let emotes: &[crate::model::Emote] = if self.cfg.appearance.show_emotes {
            &m.emotes
        } else {
            &[]
        };
        let animate = self.cfg.appearance.animate_emotes;
        loop {
            let next = emotes
                .iter()
                .filter(|e| !e.code.is_empty())
                .filter_map(|e| find_code(rest, e).map(|i| (i, e)))
                .min_by_key(|(i, e)| (*i, std::cmp::Reverse(e.code.len())));
            let Some((at, emote)) = next else { break };
            out.text(&rest[..at], format(size, color, false));
            let side = size * 1.45;
            match self.images.animated(ctx, &emote.url, animate) {
                Image::Ready(t) => out.image(Some(t), side, uv()),
                Image::Loading => out.image(None, side, uv()),
                // Penanda internal TikTok ("[e123]") tidak boleh terlihat.
                Image::Failed if emote.code.starts_with("[e") => {
                    out.text("▫", format(size, color, false));
                }
                Image::Failed => out.text(&emote.code, format(size, color, false)),
            }
            rest = &rest[at + emote.code.len()..];
        }
        out.text(rest, format(size, color, false));
    }

    fn remote(&self, ctx: &egui::Context, url: Option<&String>) -> Option<egui::TextureId> {
        match self.images.get(ctx, url?) {
            Image::Ready(t) => Some(t),
            _ => None,
        }
    }

    /// Warna kartu/baris gift; member mengikuti warna member.
    fn gift_tint(&self, m: &Message) -> [u8; 3] {
        let a = &self.cfg.appearance;
        if m.event == crate::model::Event::Member {
            a.member.color
        } else {
            a.gift_color
        }
    }

    /// Gambar untuk label gift: gambar dari platform, kalau tidak ada ikon sesuai jenisnya.
    /// Donasi dan Super Chat tanpa gambar cukup nominalnya.
    fn gift_picture(&self, ctx: &egui::Context, m: &Message) -> Option<(egui::TextureId, Rect)> {
        use crate::model::Event;
        if m.kind != Kind::Gift {
            return None;
        }
        let a = &self.cfg.appearance;
        if a.show_gift_images {
            if let Some(t) = self.remote(ctx, m.image.as_ref()) {
                return Some((t, uv()));
            }
        }
        let emoji = |icon: &str| self.icons.emoji(ctx, icon).map(|t| (t, uv()));
        match m.event {
            Event::Member => a
                .member_badges
                .then(|| self.remote(ctx, m.badge.as_ref()))
                .flatten()
                .map(|t| (t, uv()))
                .or_else(|| {
                    let style = &a.member;
                    let part = if style.image.is_empty() {
                        uv()
                    } else {
                        zoomed(style.zoom)
                    };
                    self.icons.role(ctx, "member", style).map(|t| (t, part))
                }),
            Event::Raid => emoji("\u{2694}"),
            Event::Gift => emoji("\u{1f381}"),
            Event::SuperChat | Event::Donation => None,
        }
    }

    /// Satu baris: jam, avatar, nama: pesan, dan nilai gift di kanan.
    pub(super) fn row(&self, ui: &mut egui::Ui, m: &Message, compact: bool) -> egui::Response {
        let a = &self.cfg.appearance;
        let size = a.font_size;
        let width = ui.available_width();
        let pad = 8.0;
        let muted = theme::muted(ui);

        let active: Vec<(&str, &RoleStyle)> = a
            .role_order
            .iter()
            .filter_map(|role| {
                let (on, style) = match role.as_str() {
                    "favorite" => (m.roles.favorite, &a.favorite),
                    "moderator" => (m.roles.moderator, &a.moderator),
                    "member" => (m.roles.member, &a.member),
                    "verified" => (m.roles.verified, &a.verified),
                    _ => return None,
                };
                (on && style.enabled).then_some((role.as_str(), style))
            })
            .collect();
        let gift_color = self.gift_tint(m);
        self.icons.look(a);
        let name_color = match (m.kind, active.first()) {
            (Kind::System, _) => Color32::from_rgb(255, 190, 80),
            (_, Some(r)) => rgb(r.1.color),
            _ => rgb(a.name_color),
        };

        let time_width = if a.show_time && !compact {
            size * 2.9
        } else {
            0.0
        };
        // Panel sempit: avatar dibuang karena judul panel sudah menyebut platformnya.
        let system = m.kind == Kind::System;
        let show_avatar = a.show_avatar && !compact && !system;
        // Logo sendiri di awal baris; tanpa avatar, pilihan "di foto" jatuh ke sini juga.
        let lead_logo = !system
            && (a.logo_pos == LogoPos::RowStart
                || (a.logo_pos == LogoPos::OnAvatar && !show_avatar));
        let logo_width = if lead_logo { size * 1.1 + 6.0 } else { 0.0 };
        let avatar = if show_avatar {
            size * 1.7
        } else if system {
            size * 1.15
        } else {
            0.0
        };
        let gap = if avatar > 0.0 { pad + 2.0 } else { 0.0 };
        let text_x = pad + time_width + logo_width + avatar + gap;
        let line_height = avatar.max(size * 1.3);

        let ctx = ui.ctx().clone();
        // Label gift (gambar + jumlah) di kanan bila cukup lebar, selain itu menyatu dengan teks.
        let picture = self.gift_picture(&ctx, m);
        let wide = width >= 340.0;
        let price = m.price(&a.price_hidden);
        let coin = self
            .icons
            .coin(m.platform)
            .filter(|_| m.coins && price.is_some());
        let amount = price.filter(|_| wide).map(|amount| {
            ui.painter().layout(
                amount.to_string(),
                bold(size * 0.85),
                rgb(gift_color),
                width * 0.35,
            )
        });
        let icon_side = picture.filter(|_| wide).map_or(0.0, |_| size * 1.6);
        let amount_width = amount.as_ref().map_or(0.0, |g| g.size().x);
        let between = if icon_side > 0.0 && amount_width > 0.0 {
            5.0
        } else {
            0.0
        };
        let coin_side = coin.filter(|_| wide).map_or(0.0, |_| size);
        let coin_width = if coin_side > 0.0 {
            coin_side + 3.0
        } else {
            0.0
        };
        let label_width = icon_side + between + coin_width + amount_width;
        let pill_height = if label_width > 0.0 {
            icon_side.max(amount.as_ref().map_or(0.0, |g| g.size().y)) + 4.0
        } else {
            0.0
        };
        let badge_width = if label_width > 0.0 {
            label_width + 16.0 + pad
        } else {
            0.0
        };

        let mut out = Rich::new();
        if a.role_icons {
            for (role, style) in &active {
                let side = size * a.role_icon_size;
                let channel = (*role == "member" && a.member_badges)
                    .then(|| self.remote(&ctx, m.badge.as_ref()))
                    .flatten();
                match channel {
                    Some(t) => out.image(Some(t), side, uv()),
                    None => out.image(
                        self.icons.role(&ctx, role, style),
                        side,
                        if style.image.is_empty() {
                            uv()
                        } else {
                            zoomed(style.zoom)
                        },
                    ),
                }
                out.text(" ", format(size * 0.8, muted, false));
            }
        }
        let mut name = m.user.clone();
        if a.truncate_names && name.chars().count() > a.name_chars as usize {
            name = name.chars().take(a.name_chars as usize).collect();
            name.push('…');
        }
        if a.at_names && !system && !name.starts_with('@') {
            name.insert(0, '@');
        }
        out.text(&name, format(size, name_color, true));
        if a.two_lines {
            out.text("\n", format(size, muted, false));
        } else {
            out.text(": ", format(size, muted, false));
        }
        if !wide {
            if let Some((t, part)) = picture {
                out.image(Some(t), size * 1.6, part);
                out.text(" ", format(size, muted, false));
            }
            if let Some(amount) = price {
                if let Some(t) = coin {
                    out.image(Some(t), size, uv());
                }
                out.text(&format!("{amount}  "), format(size, rgb(gift_color), true));
            }
        }
        let note = m.shown_note(&a.price_hidden);
        if !note.is_empty() {
            // Keterangan platform lebih redup daripada pesan yang ditulis orangnya.
            out.text(note, format(size, muted, false));
            if !m.text.is_empty() {
                out.text("  ", format(size, muted, false));
            }
        }
        self.message_text(&ctx, &mut out, m, size, rgb(a.text_color));
        let Rich {
            mut job, images, ..
        } = out;
        job.wrap.max_width = (width - text_x - badge_width - pad).max(40.0);
        if compact {
            job.wrap.max_rows = 3;
        }
        let galley = ui.painter().layout_job(job);
        let truncated = galley.elided;

        // Label gift tidak boleh terpotong tepi bawah baris.
        let height = galley.size().y.max(line_height).max(pill_height) + 12.0;
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        let response = if truncated {
            response.on_hover_text(format!("{}: {}", m.user, m.full_text()))
        } else {
            response
        };
        if !ui.is_rect_visible(rect) {
            return response;
        }

        // Pesan baru memudar masuk dari kiri.
        let mut painter = ui.painter().clone();
        let mut shift = 0.0;
        let duration = u64::from(self.cfg.animation.chat_ms());
        let age = now_ms().saturating_sub(m.time_ms);
        if age < duration {
            let t = (age as f32 / duration as f32).clamp(0.05, 1.0);
            painter.multiply_opacity(t);
            shift = (1.0 - t) * -12.0;
            ui.ctx().request_repaint_after(FRAME);
        }
        let mut rect = rect.translate(vec2(shift, 0.0));
        let bubbles = self.in_popout && a.bubbles;
        if bubbles {
            // Gelembung selebar isinya.
            let content = text_x + galley.size().x + badge_width + pad;
            rect.set_width(content.min(width));
        }

        // Tembus pandang dan kepekatan hanya milik jendela pop-out.
        let clear = self.in_popout && a.full_transparent;
        if !clear || bubbles {
            let alpha = if bubbles {
                (a.bubble_opacity * 255.0) as u8
            } else if self.in_popout {
                (a.opacity * 255.0) as u8
            } else {
                255
            };
            let base = if a.alternate_rows && m.seq % 2 == 1 {
                lighten(a.row_color, 0.07)
            } else {
                a.row_color
            };
            let radius = if bubbles { 14.0 } else { 0.0 };
            painter.rect_filled(rect, radius, tint(base, alpha));
            let highlight = if m.kind == Kind::Gift {
                Some(gift_color)
            } else {
                active
                    .first()
                    .filter(|_| a.highlight_roles)
                    .map(|r| r.1.color)
            };
            if let Some(c) = highlight {
                let strength = if bubbles {
                    56.0 * a.bubble_opacity
                } else {
                    26.0
                };
                painter.rect_filled(rect, radius, tint(c, strength as u8));
                if !bubbles {
                    let bar = Rect::from_min_size(rect.min, vec2(3.0, rect.height()));
                    painter.rect_filled(bar, 0.0, rgb(c));
                }
            }
            if a.show_grid && !bubbles {
                let grid = Stroke::new(1.0, tint(a.grid_color, alpha));
                for x in [rect.min.x, rect.min.x + text_x - pad / 2.0, rect.max.x] {
                    painter.vline(x, rect.y_range(), grid);
                }
                painter.hline(rect.x_range(), rect.min.y, grid);
                painter.hline(rect.x_range(), rect.max.y, grid);
            }
        }

        // Kepekatan teks hanya berlaku di jendela pop-out.
        if self.in_popout {
            painter.multiply_opacity(a.text_opacity);
        }
        // Isi baris berada di tengah walau label gift lebih tinggi dari teks.
        let main_height = galley.size().y.max(line_height);
        let top = rect.min.y + 6.0 + (rect.height() - 12.0 - main_height).max(0.0) / 2.0;
        if time_width > 0.0 {
            painter.text(
                pos2(rect.min.x + pad, top + line_height / 2.0),
                egui::Align2::LEFT_CENTER,
                local_time(m.time_ms),
                egui::FontId::proportional(size * 0.8),
                muted,
            );
        }
        if lead_logo {
            let side = size * 1.1;
            let logo = Rect::from_min_size(
                pos2(
                    rect.min.x + pad + time_width,
                    top + (line_height - side) / 2.0,
                ),
                vec2(side, side),
            );
            self.icons.paint_platform(&painter, logo, m.platform);
        }
        let circle = Rect::from_min_size(
            pos2(rect.min.x + pad + time_width + logo_width, top),
            vec2(avatar, avatar),
        );
        if system {
            painter.text(
                circle.center(),
                egui::Align2::CENTER_CENTER,
                "ℹ",
                bold(size * 1.2),
                name_color,
            );
        } else if show_avatar {
            self.avatar(&painter, circle, m, a.logo_pos == LogoPos::OnAvatar);
        }
        let text_height = galley.size().y;
        let position = pos2(
            rect.min.x + text_x,
            top + (line_height - text_height).max(0.0) / 2.0,
        );
        if clear {
            for offset in text_effect(a, bubbles) {
                painter.galley_with_override_text_color(
                    position + offset,
                    galley.clone(),
                    Color32::BLACK,
                );
            }
        }
        painter.galley(position, galley.clone(), Color32::WHITE);
        Rich::paint(&painter, &galley, position, &images);
        if badge_width > 0.0 {
            let pill = Rect::from_min_size(
                pos2(
                    rect.max.x - label_width - 16.0 - pad,
                    rect.center().y - pill_height / 2.0,
                ),
                vec2(label_width + 16.0, pill_height),
            );
            painter.rect_filled(pill, pill.height() / 2.0, tint(gift_color, 44));
            let mut x = pill.min.x + 8.0;
            if let Some((t, part)) = picture {
                let area = Rect::from_min_size(
                    pos2(x, pill.center().y - icon_side / 2.0),
                    vec2(icon_side, icon_side),
                );
                painter.image(t, area, part, Color32::WHITE);
                x += icon_side + between;
            }
            if let Some(t) = coin.filter(|_| coin_side > 0.0) {
                let area = Rect::from_min_size(
                    pos2(x, pill.center().y - coin_side / 2.0),
                    vec2(coin_side, coin_side),
                );
                painter.image(t, area, uv(), Color32::WHITE);
                x += coin_width;
            }
            if let Some(amount) = amount {
                let at = pos2(x, pill.center().y - amount.size().y / 2.0);
                painter.galley(at, amount, Color32::WHITE);
            }
        }
        response
    }

    fn menu(&self, response: &egui::Response, m: &Message, action: &mut Option<Action>) {
        response.context_menu(|ui| {
            if theme::button(ui, self.t("copy"), self.t("tip_copy")) {
                ui.ctx().copy_text(format!("{}: {}", m.user, m.full_text()));
                ui.close();
            }
            if m.kind == Kind::System {
                return;
            }
            let entry = format!("{}:{}", m.platform.id(), m.user);
            let key = if m.roles.favorite {
                "fav_remove"
            } else {
                "fav_add"
            };
            if theme::button(ui, self.t(key), self.t("tip_fav")) {
                *action = Some(Action::Favorite(entry.clone(), !m.roles.favorite));
                ui.close();
            }
            let key = if m.bot { "bot_remove" } else { "bot_add" };
            if theme::button(ui, self.t(key), self.t("tip_bot")) {
                *action = Some(Action::Bot(entry.clone(), !m.bot));
                ui.close();
            }
            if theme::button(ui, self.t("hide_user"), self.t("tip_hide_user")) {
                *action = Some(Action::Hide(entry));
                ui.close();
            }
        });
    }

    fn run_action(&mut self, action: Option<Action>) {
        let Some(action) = action else { return };
        let (list, entry, add) = match action {
            Action::Favorite(e, add) => (&mut self.cfg.favorites, e, add),
            Action::Bot(e, add) => (&mut self.cfg.bots, e, add),
            Action::Hide(e) => (&mut self.cfg.hidden, e, true),
        };
        if add {
            list.push(entry);
        } else if let Some((platform, user)) = entry.split_once(':') {
            if let Some(p) = Platform::from_id(platform) {
                list.retain(|e| !crate::hub::matches_user(std::slice::from_ref(e), p, user));
            }
        }
        let (favorites, bots) = (self.cfg.favorites.clone(), self.cfg.bots.clone());
        self.hub
            .update_config(|s| (s.favorites, s.bots) = (favorites, bots));
        self.hub.retag();
    }

    fn list(
        &self,
        ui: &mut egui::Ui,
        id: &str,
        messages: &[&Arc<Message>],
        height: f32,
        compact: bool,
        action: &mut Option<Action>,
    ) {
        let jump_id = egui::Id::unique(("jump", id));
        let jump = ui
            .data_mut(|d| d.remove_temp::<bool>(jump_id))
            .unwrap_or(false);
        // Selama mencari atau membaca pesan lama, daftar dibekukan supaya tidak bergeser.
        let frozen_id = egui::Id::unique(("frozen", id));
        let held_id = egui::Id::unique(("held", id));
        let searching = self.search_open && !self.search.is_empty();
        let held = ui
            .data_mut(|d| d.get_temp::<bool>(held_id))
            .unwrap_or(false);
        let key = if searching {
            self.search.clone()
        } else {
            String::new()
        };
        let mut waiting = 0;
        let frozen = if (searching || held) && !jump {
            let saved = ui.data_mut(|d| d.get_temp::<Snapshot>(frozen_id));
            let saved = saved.filter(|s| s.0 == key);
            let snapshot = saved.unwrap_or_else(|| {
                let start = messages.len().saturating_sub(RENDER_LIMIT);
                let list = messages[start..].iter().map(|m| Arc::clone(m)).collect();
                let made: Snapshot = (key.clone(), Arc::new(list));
                ui.data_mut(|d| d.insert_temp(frozen_id, made.clone()));
                made
            });
            let last = snapshot.1.last().map_or(0, |m| m.seq);
            waiting = messages.iter().filter(|m| m.seq > last).count();
            Some(snapshot.1)
        } else {
            ui.data_mut(|d| d.remove_temp::<Snapshot>(frozen_id));
            None
        };
        let deleted = self.hub.store().deleted.clone();
        let start = messages.len().saturating_sub(RENDER_LIMIT);
        let shown: Vec<&Arc<Message>> = match &frozen {
            Some(list) => list.iter().filter(|m| !deleted.contains(&m.seq)).collect(),
            None => messages[start..].to_vec(),
        };
        let output = egui::ScrollArea::vertical()
            .id_salt(id)
            .max_height(height)
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                for m in &shown {
                    let response = self.row(ui, m, compact);
                    self.menu(&response, m, action);
                }
                if jump {
                    ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                }
            });
        let below =
            output.content_size.y - output.state.clamped_offset().y - output.inner_rect.height();
        ui.data_mut(|d| d.insert_temp(held_id, below > 40.0 && !jump));
        // Kembali sendiri ke pesan terbaru setelah pengguna berhenti menggulir.
        let away_id = egui::Id::unique(("away", id));
        let now = ui.input(|i| i.time);
        let a = &self.cfg.appearance;
        if below > 40.0 && a.auto_return {
            let touched = ui.rect_contains_pointer(output.inner_rect)
                && ui.input(|i| i.pointer.any_down() || i.smooth_scroll_delta().y != 0.0);
            let since = ui.data_mut(|d| {
                let since = d.get_temp_mut_or(away_id, now);
                if touched {
                    *since = now;
                }
                *since
            });
            if now - since >= f64::from(a.auto_return_seconds) {
                ui.data_mut(|d| d.insert_temp(jump_id, true));
                ui.ctx().request_repaint();
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            }
        } else {
            ui.data_mut(|d| d.remove_temp::<f64>(away_id));
        }
        if (below > 40.0 || waiting > 0) && !self.locked {
            let position = output.inner_rect.center_bottom() - vec2(45.0, 36.0);
            egui::Area::new(egui::Id::unique(("latest", id)))
                .fixed_pos(position)
                .show(ui.ctx(), |ui| {
                    let label = if waiting > 0 {
                        format!("{} ({waiting})", self.t("jump_latest"))
                    } else {
                        self.tr("jump_latest")
                    };
                    if theme::primary_button(ui, &label, self.t("tip_latest")) {
                        ui.data_mut(|d| d.remove_temp::<Snapshot>(frozen_id));
                        ui.data_mut(|d| d.insert_temp(jump_id, true));
                        ui.ctx().request_repaint();
                    }
                });
        }
    }

    fn status_of(&self, status: &Status) -> (Color32, &str, String) {
        match status {
            Status::Connected => (
                Color32::from_rgb(70, 210, 110),
                self.t("st_connected"),
                String::new(),
            ),
            Status::Connecting => (
                Color32::from_rgb(240, 190, 60),
                self.t("st_connecting"),
                String::new(),
            ),
            Status::Error(e) => (rgb(self.cfg.theme.danger), self.t("st_error"), e.clone()),
            Status::Off => (Color32::GRAY, self.t("st_off"), String::new()),
        }
    }

    /// Judul panel pada mode atas-bawah / kiri-kanan.
    fn panel_header(&self, ui: &mut egui::Ui, p: Platform) {
        let status = self.hub.store().status.get(&p).cloned().unwrap_or_default();
        let (dot, label, detail) = self.status_of(&status);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            self.icons.platform(ui, p, 16.0);
            let (rect, _) = ui.allocate_exact_size(vec2(6.0, 14.0), Sense::hover());
            ui.painter().circle_filled(rect.center(), 3.0, dot);
            let text = egui::RichText::new(label).small().color(theme::muted(ui));
            let response = ui.add(egui::Label::new(text).truncate());
            if !detail.is_empty() {
                response.on_hover_text(detail);
            }
        });
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        let mut messages = self.visible_messages();
        let lifetime = u64::from(self.cfg.appearance.disappear_seconds) * 1000;
        if self.in_popout && lifetime > 0 {
            let now = now_ms();
            messages.retain(|m| now.saturating_sub(m.time_ms) < lifetime);
            if !messages.is_empty() {
                ui.ctx().request_repaint_after(Duration::from_millis(500));
            } else if self.locked {
                return;
            }
        }
        if messages.is_empty() && self.search.is_empty() && self.tab == Tab::All {
            ui.vertical_centered(|ui| {
                ui.add_space(32.0);
                ui.label(egui::RichText::new(self.t("empty")).color(theme::muted(ui)));
                ui.add_space(8.0);
                if !self.locked && theme::button(ui, self.t("sample"), self.t("tip_sample")) {
                    self.samples();
                }
            });
            return;
        }
        let mut action = None;
        let platforms: Vec<Platform> = {
            let status = &self.hub.store().status;
            Platform::CHAT
                .into_iter()
                .filter(|p| {
                    status.get(p).is_some_and(|s| *s != Status::Off)
                        || messages.iter().any(|m| m.platform == *p)
                })
                .collect()
        };
        let mode = if platforms.len() < 2 || self.tab != Tab::All {
            ChatMode::Combined
        } else {
            self.cfg.appearance.mode
        };
        // Donasi bisa punya panel sendiri atau digabung ke panel platform; pesan sistem
        // hanya di panel pertama supaya tidak dobel.
        let a = &self.cfg.appearance;
        let mut platforms = platforms;
        let mut merged: Vec<(Platform, Platform)> = Vec::new();
        for (donation, target) in [
            (Platform::Saweria, &a.saweria_panel),
            (Platform::Tako, &a.tako_panel),
        ] {
            let used = self
                .hub
                .store()
                .status
                .get(&donation)
                .is_some_and(|s| *s != Status::Off)
                || messages.iter().any(|m| m.platform == donation);
            if !used || mode == ChatMode::Combined {
                continue;
            }
            match Platform::from_id(target).filter(|t| platforms.contains(t)) {
                Some(t) => merged.push((donation, t)),
                None => platforms.push(donation),
            }
        }
        let panel = |p: Platform| -> Vec<&Arc<Message>> {
            let first = platforms.first() == Some(&p);
            messages
                .iter()
                .filter(|m| {
                    m.platform == p
                        || merged.contains(&(m.platform, p))
                        || (first && m.platform == Platform::System)
                })
                .collect()
        };
        let height = ui.available_height();
        match mode {
            ChatMode::Combined => {
                let all: Vec<_> = messages.iter().collect();
                self.list(ui, "all", &all, height, false, &mut action);
            }
            ChatMode::Columns => ui.columns(platforms.len(), |columns| {
                for (ui, p) in columns.iter_mut().zip(&platforms) {
                    self.panel_header(ui, *p);
                    let height = ui.available_height();
                    self.list(ui, p.id(), &panel(*p), height, true, &mut action);
                }
            }),
            ChatMode::Stacked => {
                let each = (height / platforms.len() as f32 - 8.0).max(48.0);
                for p in &platforms {
                    ui.allocate_ui(vec2(ui.available_width(), each), |ui| {
                        ui.set_min_height(each);
                        self.panel_header(ui, *p);
                        let height = ui.available_height();
                        self.list(ui, p.id(), &panel(*p), height, false, &mut action);
                    });
                }
            }
        }
        self.run_action(action);
    }

    fn gifts(&mut self, ui: &mut egui::Ui) {
        let messages = self.visible_messages();
        let (read, unread) = {
            let store = self.hub.store();
            (store.read_gifts.clone(), store.unread_gifts())
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(format!("{unread} {}", self.t("unread"))).font(bold(13.0)),
            );
            if theme::button(ui, self.t("mark_all"), self.t("tip_mark_all")) {
                self.hub.store().mark_all_read();
                self.hub.wake();
            }
        });
        ui.label(
            egui::RichText::new(self.t("gift_hint"))
                .small()
                .color(theme::muted(ui)),
        );
        let mut action = None;
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt("gifts")
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                // Terbaru di atas.
                for m in messages.iter().rev().take(RENDER_LIMIT) {
                    let is_read = read.contains(&m.seq);
                    let response = ui
                        .scope(|ui| {
                            if is_read {
                                ui.multiply_opacity(0.45);
                            }
                            self.row(ui, m, false)
                        })
                        .inner;
                    if response.clicked() {
                        clicked = Some(m.seq);
                    }
                    self.menu(&response, m, &mut action);
                }
            });
        if let Some(seq) = clicked {
            let mut store = self.hub.store();
            if !store.read_gifts.remove(&seq) {
                store.read_gifts.insert(seq);
            }
            drop(store);
            self.hub.wake();
        }
        self.run_action(action);
    }

    /// Satu kartu gift: latar terisi sesuai sisa waktu.
    pub(super) fn gift_card(
        &self,
        ui: &egui::Ui,
        painter: &egui::Painter,
        rect: Rect,
        m: &Message,
        left: f32,
    ) {
        let gift = self.gift_tint(m);
        self.icons.look(&self.cfg.appearance);
        let dark = |f: f32| {
            let [r, g, b] = gift.map(|v| (f32::from(v) * f) as u8);
            Color32::from_rgb(r, g, b)
        };
        let radius = CornerRadius::same(theme::RADIUS);
        painter.rect_filled(rect, radius, dark(0.22));
        let mut filled = rect;
        filled.set_width(rect.width() * left.clamp(0.0, 1.0));
        painter
            .with_clip_rect(filled.intersect(painter.clip_rect()))
            .rect_filled(rect, radius, dark(0.45));
        // Kiri selalu logo platform; gambar gift ada di label kanan.
        let logo =
            Rect::from_center_size(pos2(rect.min.x + 24.0, rect.center().y), vec2(26.0, 26.0));
        self.icons.paint_platform(painter, logo, m.platform);

        let white = Color32::WHITE;
        let a = &self.cfg.appearance;
        let price = m.price(&a.price_hidden);
        let coin = self
            .icons
            .coin(m.platform)
            .filter(|_| m.coins && price.is_some());
        let amount = price.map(|v| {
            ui.painter()
                .layout_no_wrap(v.to_string(), bold(13.0), white)
        });
        let picture = self.gift_picture(ui.ctx(), m);
        let icon_side = if picture.is_some() { 30.0 } else { 0.0 };
        let amount_width = amount.as_ref().map_or(0.0, |g| g.size().x);
        let between = if icon_side > 0.0 && amount_width > 0.0 {
            5.0
        } else {
            0.0
        };
        let coin_width = if coin.is_some() { 17.0 } else { 0.0 };
        let label_width = icon_side + between + coin_width + amount_width;
        let pill_width = if label_width > 0.0 {
            label_width + 16.0
        } else {
            0.0
        };
        let dim = Color32::from_white_alpha(150);
        let mut out = Rich::new();
        out.text(&m.user, format(13.0, white, true));
        out.text("  ", format(13.0, white, false));
        let note = m.shown_note(&a.price_hidden);
        if !note.is_empty() {
            out.text(note, format(13.0, dim, false));
            out.text("  ", format(13.0, dim, false));
        }
        self.message_text(ui.ctx(), &mut out, m, 13.0, white);
        let Rich {
            mut job, images, ..
        } = out;
        job.wrap.max_width = (rect.width() - 46.0 - pill_width - 16.0).max(40.0);
        job.wrap.max_rows = 2;
        let title = ui.painter().layout_job(job);
        let at = pos2(rect.min.x + 46.0, rect.center().y - title.size().y / 2.0);
        painter.galley(at, title.clone(), white);
        Rich::paint(painter, &title, at, &images);
        if pill_width > 0.0 {
            let size = vec2(pill_width, icon_side.max(20.0) + 6.0);
            let pill = Rect::from_min_size(
                pos2(rect.max.x - size.x - 8.0, rect.center().y - size.y / 2.0),
                size,
            );
            painter.rect_filled(pill, pill.height() / 2.0, dark(0.75));
            let mut x = pill.min.x + 8.0;
            if let Some((t, part)) = picture {
                let area = Rect::from_min_size(
                    pos2(x, pill.center().y - icon_side / 2.0),
                    vec2(icon_side, icon_side),
                );
                painter.image(t, area, part, white);
                x += icon_side + between;
            }
            if let Some(t) = coin {
                let area = Rect::from_min_size(pos2(x, pill.center().y - 7.0), vec2(14.0, 14.0));
                painter.image(t, area, uv(), white);
                x += coin_width;
            }
            if let Some(amount) = amount {
                let at = pos2(x, pill.center().y - amount.size().y / 2.0);
                painter.galley(at, amount, white);
            }
        }
    }

    /// Notifikasi gift/donasi/Super Chat melayang di atas chat.
    fn toasts(&self, ui: &mut egui::Ui, area: Rect) {
        let a = &self.cfg.appearance;
        if !a.toasts || self.tab == Tab::Gift {
            return;
        }
        let now = now_ms();
        let toasts = active_toasts(&self.hub.store(), now, &self.cfg, self.hidden_here());
        if toasts.is_empty() {
            return;
        }
        let lifetime = u64::from(a.toast_seconds) * 1000;
        let duration = u64::from(self.cfg.animation.chat_ms());
        let width = (area.width() - 16.0).min(420.0);
        let height = 52.0;
        let mut y = area.min.y + 8.0;
        let mut read = None;
        for m in &toasts {
            let age = now.saturating_sub(m.time_ms);
            let t = if age < duration {
                (age as f32 / duration as f32).clamp(0.05, 1.0)
            } else {
                1.0
            };
            let rect = Rect::from_min_size(
                pos2(area.center().x - width / 2.0, y - (1.0 - t) * 16.0),
                vec2(width, height),
            );
            if rect.max.y > area.max.y {
                break;
            }
            let mut painter = ui.painter().clone();
            painter.multiply_opacity(t);
            let left = 1.0 - age as f32 / lifetime as f32;
            self.gift_card(ui, &painter, rect, m, left);
            if !self.locked {
                let response = ui
                    .interact(rect, egui::Id::unique(("toast", m.seq)), Sense::click())
                    .on_hover_text(self.t("tip_toast"));
                if response.clicked() {
                    read = Some(m.seq);
                }
            }
            y += height + 6.0;
        }
        if let Some(seq) = read {
            self.hub.store().read_gifts.insert(seq);
        }
        let step = if duration > 0 {
            FRAME
        } else {
            Duration::from_millis(500)
        };
        ui.ctx().request_repaint_after(step);
    }

    /// Status koneksi + penonton per platform.
    fn footer(&self, ui: &mut egui::Ui) {
        self.icons.look(&self.cfg.appearance);
        let (status, viewers, obs) = {
            let store = self.hub.store();
            (
                store.status.clone(),
                store.viewers.clone(),
                store.obs_status.clone(),
            )
        };
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let mut total = 0;
            let entries = Platform::CONNECTABLE
                .iter()
                .filter_map(|p| Some((Some(*p), p.name(), status.get(p)?.clone())))
                .chain(std::iter::once((None, "OBS", obs)));
            for (platform, name, state) in entries {
                if state == Status::Off {
                    continue;
                }
                let (dot, label, detail) = self.status_of(&state);
                let hint = format!("{name}: {label} {detail}");
                let (rect, response) = ui.allocate_exact_size(vec2(8.0, 16.0), Sense::hover());
                ui.painter().circle_filled(rect.center(), 3.5, dot);
                response.on_hover_text(&hint);
                if let Some(p) = platform {
                    self.icons.platform(ui, p, 16.0);
                } else {
                    ui.small(name).on_hover_text(&hint);
                }
                if let Some(n) = platform.and_then(|p| viewers.get(&p)) {
                    total += n;
                    ui.small(n.to_string())
                        .on_hover_text(format!("{n} {}", self.t("watching")));
                }
                ui.add_space(10.0);
            }
            if viewers.len() > 1 {
                ui.small(format!("{total} {}", self.t("watching")));
            }
        });
    }

    /// Jumlah penonton di atas pop-out: total, rincian per platform saat disentuh.
    fn viewer_bar(&self, ui: &mut egui::Ui) {
        let viewers = self.hub.store().viewers.clone();
        self.icons.look(&self.cfg.appearance);
        egui::Frame::new()
            .fill(Color32::from_black_alpha(150))
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let total: u64 = viewers.values().sum();
                    // Belum ada angka dari platform mana pun.
                    let total = if viewers.is_empty() {
                        "-".to_string()
                    } else {
                        total.to_string()
                    };
                    let text = format!("{total} {}", self.t("watching"));
                    ui.label(
                        egui::RichText::new(text)
                            .font(bold(12.0))
                            .color(Color32::WHITE),
                    );
                    for p in Platform::CHAT {
                        if let Some(n) = viewers.get(&p) {
                            ui.add_space(6.0);
                            self.icons.platform(ui, p, 14.0);
                            let text = egui::RichText::new(n.to_string()).small();
                            ui.label(text.color(Color32::WHITE));
                        }
                    }
                });
            });
    }

    fn tabs(&mut self, ui: &mut egui::Ui) {
        let [all, gift, bot, tip_all, tip_gift, tip_bot] = [
            "tab_all",
            "tab_gift",
            "tab_bot",
            "tip_tab_all",
            "tip_tab_gift",
            "tip_tab_bot",
        ]
        .map(|k| self.tr(k));
        theme::tab(ui, &mut self.tab, Tab::All, all, &tip_all);
        if self.cfg.gift_tab {
            let unread = self.hub.store().unread_gifts();
            let label = if unread > 0 {
                format!("{gift} ({unread})")
            } else {
                gift
            };
            theme::tab(ui, &mut self.tab, Tab::Gift, label, &tip_gift);
        }
        if self.cfg.bot_tab {
            theme::tab(ui, &mut self.tab, Tab::Bot, bot, &tip_bot);
        }
    }

    fn mode_and_search(&mut self, ui: &mut egui::Ui) {
        let size = vec2(28.0, 26.0);
        if self.cfg.search_enabled {
            let tip = format!("{} ({})", self.t("search"), self.cfg.search_key);
            if theme::icon_button(ui, Icon::Search, self.search_open, size, &tip).clicked() {
                self.toggle_search();
            }
        }
        let modes = [
            (ChatMode::Combined, "mode_combined"),
            (ChatMode::Stacked, "mode_stacked"),
            (ChatMode::Columns, "mode_columns"),
        ];
        let current = modes
            .iter()
            .find(|m| m.0 == self.cfg.appearance.mode)
            .map_or("mode_combined", |m| m.1);
        egui::ComboBox::from_id_salt("mode")
            .selected_text(self.tr(current))
            .width(90.0)
            .show_ui(ui, |ui| {
                for (mode, key) in modes {
                    let label = self.tr(key);
                    ui.selectable_value(&mut self.cfg.appearance.mode, mode, label)
                        .on_hover_text(self.tr(&format!("tip_{key}")));
                }
            })
            .response
            .on_hover_text(self.tr("mode"));
    }

    /// Kontrol jendela pop-out: judul/geser, pin, transparan, kunci, tempel, kepekatan.
    fn window_controls(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let size = vec2(28.0, 26.0);
        ui.horizontal(|ui| {
            let title = egui::RichText::new("⠿  Henosis Chat").font(bold(13.0));
            let handle = ui
                .add(
                    egui::Label::new(title)
                        .sense(Sense::click_and_drag())
                        .selectable(false),
                )
                .on_hover_text(self.t("drag"));
            if handle.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if theme::icon_button(ui, Icon::Close, false, size, self.t("tip_dock")).clicked() {
                    self.cfg.popout_open = false;
                }
                if theme::icon_button(ui, Icon::Gear, false, size, self.t("tip_popout_settings"))
                    .clicked()
                    && self.can_leave()
                {
                    (self.page, self.live_tab) = (Page::Live, LiveTab::Popout);
                    let main = egui::ViewportId::ROOT;
                    ctx.send_viewport_cmd_to(main, ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd_to(main, ViewportCommand::Focus);
                    ctx.request_repaint_of(main);
                }
                let ready = self.hotkey.is_some();
                let tip = if ready {
                    format!(
                        "{}. {}: {}",
                        self.t("lock"),
                        self.t("lock_help"),
                        self.cfg.lock_hotkey
                    )
                } else {
                    self.tr("lock_need_hotkey")
                };
                let lock = ui
                    .add_enabled_ui(ready, |ui| {
                        theme::icon_button(ui, Icon::Lock, false, size, &tip)
                    })
                    .inner;
                if lock.clicked() {
                    self.set_locked(&ctx, true);
                }
                let (pinned, clear) = (
                    self.cfg.appearance.always_on_top,
                    self.cfg.appearance.full_transparent,
                );
                if theme::icon_button(ui, Icon::Ghost, clear, size, self.t("transparent")).clicked()
                {
                    self.cfg.appearance.full_transparent = !clear;
                }
                if theme::icon_button(ui, Icon::Pin, pinned, size, self.t("on_top")).clicked() {
                    self.cfg.appearance.always_on_top = !pinned;
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (edge, icon, key) in [
                (Edge::Left, Icon::SnapLeft, "left"),
                (Edge::Right, Icon::SnapRight, "right"),
                (Edge::Top, Icon::SnapTop, "top"),
                (Edge::Bottom, Icon::SnapBottom, "bottom"),
            ] {
                let tip = format!("{} {}", self.t("snap"), self.t(key));
                if theme::icon_button(ui, icon, false, size, &tip).clicked() {
                    self.snap(&ctx, edge);
                }
            }
            ui.add_space(8.0);
            ui.spacing_mut().slider_width = 90.0;
            let tip = self.tr("opacity");
            ui.add(
                egui::Slider::new(&mut self.cfg.appearance.opacity, 0.0..=1.0)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            )
            .on_hover_text(tip);
        });
    }

    /// Seluruh isi chat. `popout` menambah kontrol jendela.
    pub(super) fn chat_view(&mut self, ui: &mut egui::Ui, popout: bool) {
        self.in_popout = popout;
        // Tanpa latar: tombol hanya muncul saat kursor ada di jendela, supaya benar-benar bersih.
        let quiet = popout
            && self.cfg.appearance.full_transparent
            && !ui.input(|i| i.pointer.has_pointer());
        if !self.locked && !quiet {
            if popout {
                self.window_controls(ui);
            }
            ui.horizontal_wrapped(|ui| {
                self.tabs(ui);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.mode_and_search(ui);
                    if !popout && theme::primary_button(ui, self.t("popout"), self.t("tip_popout"))
                    {
                        self.cfg.popout_open = true;
                    }
                });
            });
        }
        if popout && self.cfg.appearance.popout_viewers && self.cfg.viewer_counts {
            self.viewer_bar(ui);
        }
        if self.search_open && self.cfg.search_enabled && !self.locked {
            ui.horizontal(|ui| {
                let hint = self.tr("search_hint");
                let field = ui.add(
                    egui::TextEdit::singleline(&mut self.search)
                        .hint_text(hint)
                        .desired_width(ui.available_width() - 36.0),
                );
                if std::mem::take(&mut self.search_focus) {
                    field.request_focus();
                }
                let close =
                    theme::icon_button(ui, Icon::Close, false, vec2(24.0, 24.0), self.t("close"));
                if close.clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    self.toggle_search();
                }
            });
        }
        let footer = self.cfg.appearance.show_footer && !quiet;
        // Sisakan tinggi footer sebenarnya (bisa dua baris) supaya tidak terpotong.
        let reserve = if footer {
            self.footer_height + ui.spacing().item_spacing.y
        } else {
            0.0
        };
        let height = (ui.available_height() - reserve).max(40.0);
        let area = ui
            .allocate_ui(vec2(ui.available_width(), height), |ui| {
                ui.set_min_size(vec2(ui.available_width(), height));
                let area = ui.max_rect();
                if self.tab == Tab::Gift {
                    self.gifts(ui);
                } else {
                    self.body(ui);
                }
                area
            })
            .inner;
        self.toasts(ui, area);
        if footer {
            let used = ui.scope(|ui| self.footer(ui)).response.rect.height();
            if (used - self.footer_height).abs() > 0.5 {
                self.footer_height = used;
                ui.ctx().request_repaint();
            }
        }
        self.in_popout = false;
    }
}
