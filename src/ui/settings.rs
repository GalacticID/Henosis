//! Halaman Pengaturan (seluruh aplikasi) dan halaman LiveChat (khusus live chat).
mod system;

use super::widgets::{checklist, search_combo, tags, TagText};
use super::{chat, search, theme, App, KeyTarget, LiveTab, SettingsTab};
use crate::config::{self, ChatMode, LogoPos, RoleStyle, Settings, Theme, NAME_COLOR};
use crate::model::{Message, Platform, Status};
use crate::supervisor::Command;
use eframe::egui::{self, DragValue, Slider, TextEdit, Ui};
use theme::{button, card, copy_button, primary_button, reset, segmented, setting, sub, switch};

/// Isi halaman dibatasi lebarnya supaya label dan kontrol tidak berjauhan.
const MAX_WIDTH: f32 = 640.0;
const NAV_WIDTH: f32 = 148.0;
/// Nama, favorit, moderator, member, verified.
const PALETTES: [(&str, [[u8; 3]; 5]); 4] = [
    (
        "p_default",
        [
            NAME_COLOR,
            [255, 71, 71],
            [91, 157, 255],
            [92, 214, 120],
            [154, 121, 255],
        ],
    ),
    (
        "p_soft",
        [
            [255, 196, 84],
            [255, 209, 120],
            [110, 170, 255],
            [110, 214, 160],
            [240, 150, 175],
        ],
    ),
    (
        "p_vivid",
        [
            [255, 110, 180],
            [255, 209, 71],
            [91, 157, 255],
            [92, 214, 120],
            [180, 160, 255],
        ],
    ),
    (
        // Palet Okabe-Ito: tetap terbedakan bagi buta warna.
        "p_colorblind",
        [
            [230, 159, 0],
            [240, 228, 66],
            [86, 180, 233],
            [0, 158, 115],
            [204, 121, 167],
        ],
    ),
];

/// Emoji siap pakai untuk ikon peran.
const ROLE_EMOJI: [&str; 16] = [
    "❤", "🛡", "⭐", "✅", "👑", "💎", "🔥", "⚡", "🎮", "🎵", "🌸", "🍀", "🐱", "🚀", "🎁", "⚔",
];
const BUG_EMAIL: &str = "henosis.app+bugreport@gmail.com";

const FEEDBACK_EMAIL: &str = "henosis.app+feedback@gmail.com";

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'@' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Nama dan versi sistem operasi, ditanyakan sekali.
fn os_version() -> &'static str {
    static OS: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let out = std::process::Command::new("cmd")
                .args(["/C", "ver"])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            if let Ok(out) = out {
                // Keluaran "ver" bisa berbahasa lokal; ambil angka versinya saja.
                let text = String::from_utf8_lossy(&out.stdout);
                let digits = |c: char| c.is_ascii_digit() || c == '.';
                if let Some(v) = text
                    .split(|c| !digits(c))
                    .find(|p| p.matches('.').count() >= 2)
                {
                    return format!("Windows {v}");
                }
            }
        }
        std::env::consts::OS.to_string()
    });
    &OS
}

/// Alamat email berisi judul dan isi. `gmail` = tulis lewat Gmail di browser,
/// karena di banyak PC `mailto:` hanya membuka browser tanpa hasil.
fn mail_link(gmail: bool, to: &str, body: &str) -> String {
    if gmail {
        format!(
            "https://mail.google.com/mail/?view=cm&fs=1&to={}&body={}",
            encode(to),
            encode(body)
        )
    } else {
        format!("mailto:{}?body={}", encode(to), encode(body))
    }
}

/// Nilai bawaan untuk tombol reset.
fn defaults() -> &'static Settings {
    static DEFAULTS: std::sync::LazyLock<Settings> = std::sync::LazyLock::new(Settings::default);
    &DEFAULTS
}

fn color(ui: &mut Ui, label: &str, tip: &str, value: &mut [u8; 3], default: [u8; 3]) {
    setting(ui, label, tip, |ui| {
        ui.color_edit_button_srgb(value).on_hover_text(tip);
        reset(ui, value, &default);
    });
}

/// `true` setelah selesai diketik (Enter atau pindah fokus).
fn field(ui: &mut Ui, label: &str, tip: &str, value: &mut String, secret: bool) -> bool {
    let mut done = false;
    setting(ui, label, tip, |ui| {
        let width = (ui.available_width() - 8.0).clamp(80.0, 300.0);
        done = ui
            .add(
                TextEdit::singleline(value)
                    .password(secret)
                    .desired_width(width),
            )
            .on_hover_text(tip)
            .lost_focus();
    });
    done
}

fn number<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    tip: &str,
    value: &mut T,
    default: T,
    range: std::ops::RangeInclusive<T>,
) {
    setting(ui, label, tip, |ui| {
        ui.add(DragValue::new(value).range(range))
            .on_hover_text(tip);
        reset(ui, value, &default);
    });
}

fn slider<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    tip: &str,
    value: &mut T,
    default: T,
    range: std::ops::RangeInclusive<T>,
) {
    setting(ui, label, tip, |ui| {
        ui.add(Slider::new(value, range)).on_hover_text(tip);
        reset(ui, value, &default);
    });
}

/// Warna yang boleh dibiarkan "ikut tema" (teks kosong).
fn theme_color(
    ui: &mut Ui,
    label: &(String, String),
    value: &mut String,
    start: [u8; 3],
    follow: &str,
) {
    setting(ui, &label.0, &label.1, |ui| {
        if value.is_empty() {
            if button(ui, follow, &label.1) {
                *value = to_hex(start);
            }
            return;
        }
        let mut rgb = hex_color(value);
        if ui
            .color_edit_button_srgb(&mut rgb)
            .on_hover_text(&label.1)
            .changed()
        {
            *value = to_hex(rgb);
        }
        reset(ui, value, &String::new());
    });
}

/// Angka yang boleh dibiarkan "ikut tema".
fn theme_number(
    ui: &mut Ui,
    label: &(String, String),
    value: &mut Option<u32>,
    start: u32,
    range: std::ops::RangeInclusive<u32>,
    follow: &str,
) {
    setting(ui, &label.0, &label.1, |ui| {
        let Some(mut number) = *value else {
            if button(ui, follow, &label.1) {
                *value = Some(start.clamp(*range.start(), *range.end()));
            }
            return;
        };
        if ui
            .add(Slider::new(&mut number, range))
            .on_hover_text(&label.1)
            .changed()
        {
            *value = Some(number);
        }
        reset(ui, value, &None);
    });
}

/// Nama tampil file font.
fn file_option(path: &std::path::Path) -> (String, String) {
    let value = path.to_string_lossy().into_owned();
    let name = path
        .file_stem()
        .map_or_else(|| value.clone(), |s| s.to_string_lossy().into_owned());
    (value, name)
}

/// Pilihan font overlay: ikut tema, font bawaan, atau easter egg.
fn font_row(ui: &mut Ui, text: &(String, String), value: &mut String, follow: &str) {
    let options = [
        (String::new(), follow.to_string()),
        ("inter".into(), "Inter".into()),
        ("montserrat".into(), "Montserrat".into()),
    ];
    setting(ui, &text.0, &text.1, |ui| {
        reset(ui, value, &String::new());
        search_combo(
            ui,
            "overlay-font",
            value,
            &options,
            Some(("jakarta", "Plus Jakarta Sans ✨")),
            "🔍",
            &text.1,
        );
    });
}

fn yellow(ui: &Ui) -> egui::Color32 {
    if ui.visuals().dark_mode {
        egui::Color32::from_rgb(250, 204, 21)
    } else {
        egui::Color32::from_rgb(146, 104, 0)
    }
}

fn to_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Jam komputer pengguna saat batas harian relay direset (00:00 UTC).
fn reset_clock() -> String {
    chrono::Utc::now()
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap_or_default()
        .and_utc()
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string()
}

fn capitalized(name: &str) -> String {
    let mut chars = name.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn hint(ui: &mut Ui, text: &str) {
    let color = theme::muted(ui);
    ui.add(egui::Label::new(egui::RichText::new(text).small().color(color)).wrap());
}

/// Kode QR digambar langsung (hitam di atas putih supaya mudah dipindai).
fn qr(ui: &mut Ui, text: &str, tip: &str) {
    let Ok(code) = qrcodegen::QrCode::encode_text(text, qrcodegen::QrCodeEcc::Medium) else {
        return;
    };
    let cell = (180.0 / (code.size() + 4) as f32).floor().max(2.0);
    let side = cell * (code.size() + 4) as f32;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
    ui.painter().rect_filled(rect, 6.0, egui::Color32::WHITE);
    for y in 0..code.size() {
        for x in 0..code.size() {
            if code.get_module(x, y) {
                let at = rect.min + egui::vec2((x + 2) as f32, (y + 2) as f32) * cell;
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(at, egui::vec2(cell, cell)),
                    0.0,
                    egui::Color32::BLACK,
                );
            }
        }
    }
    response.on_hover_text(tip);
}

fn page(ui: &mut Ui, id: &str, body: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.set_max_width(MAX_WIDTH.min(ui.available_width()));
            body(ui);
        });
}

fn theme_png(name: &str) -> &'static [u8] {
    match name {
        "bubble" => include_bytes!("../../assets/themes/bubble.png"),
        "minimal" => include_bytes!("../../assets/themes/minimal.png"),
        "neon" => include_bytes!("../../assets/themes/neon.png"),
        "card" => include_bytes!("../../assets/themes/card.png"),
        "terminal" => include_bytes!("../../assets/themes/terminal.png"),
        "glass" => include_bytes!("../../assets/themes/glass.png"),
        "pill" => include_bytes!("../../assets/themes/pill.png"),
        _ => include_bytes!("../../assets/themes/spreadsheet.png"),
    }
}

/// Tombol "gambar sendiri": dialog file di Windows, kotak path di sistem lain.
fn pick_icon(ui: &mut Ui, id: &str, role: &mut RoleStyle, label: &str, tip: &str) {
    #[cfg(windows)]
    if button(ui, label, tip) {
        let file = rfd::FileDialog::new()
            .add_filter(
                "PNG, JPG, GIF, WEBP",
                &["png", "jpg", "jpeg", "gif", "webp"],
            )
            .pick_file();
        if let Some(path) = file.and_then(|f| import_icon(&f, id)) {
            role.image = path;
            role.zoom = 1.0;
        }
    }
    #[cfg(not(windows))]
    ui.menu_button(label, |ui| {
        let key = egui::Id::unique(("icon-path", id));
        let mut text: String = ui.data_mut(|d| d.get_temp(key).unwrap_or_default());
        ui.add(TextEdit::singleline(&mut text).desired_width(220.0))
            .on_hover_text(tip);
        ui.data_mut(|d| d.insert_temp(key, text.clone()));
        if button(ui, "OK", tip) {
            if let Some(path) = import_icon(std::path::Path::new(text.trim()), id) {
                role.image = path;
                role.zoom = 1.0;
                ui.close();
            }
        }
    })
    .response
    .on_hover_text(tip);
}

/// Salin gambar ke folder data setelah dipastikan bisa dibaca.
fn import_icon(source: &std::path::Path, id: &str) -> Option<String> {
    if std::fs::metadata(source).ok()?.len() > 5_000_000 {
        return None;
    }
    let bytes = std::fs::read(source).ok()?;
    super::images::decode(&bytes)?;
    let dir = config::data_dir().join("icons");
    std::fs::create_dir_all(&dir).ok()?;
    let target = dir.join(format!("{id}-{}.img", crate::hub::now_ms()));
    std::fs::write(&target, bytes).ok()?;
    Some(target.to_string_lossy().into_owned())
}

/// File relay yang ikut ditanam di aplikasi supaya pengguna tidak perlu membuka GitHub.
const RELAY_CLOUDFLARE: [(&str, &str); 3] = [
    ("worker.js", include_str!("../../relay/worker.js")),
    ("wrangler.toml", include_str!("../../relay/wrangler.toml")),
    ("deploy.bat", include_str!("../../relay/deploy.bat")),
];
const RELAY_NODE: [(&str, &str); 2] = [
    ("server.js", include_str!("../../relay/node/server.js")),
    (
        "package.json",
        include_str!("../../relay/node/package.json"),
    ),
];
const STYLE_TUTORIAL: [(&str, &str); 3] = [
    (
        "overlay-id.md",
        include_str!("../../assets/tutorial/overlay-id.md"),
    ),
    (
        "overlay-en.md",
        include_str!("../../assets/tutorial/overlay-en.md"),
    ),
    (
        "example.css",
        include_str!("../../assets/tutorial/example.css"),
    ),
];

/// Tulis file ke subfolder pilihan pengguna (Windows) atau folder data, lalu buka foldernya.
/// `None` = dibatalkan pengguna.
fn export(folder: &str, files: &[(&str, &str)]) -> Option<std::io::Result<std::path::PathBuf>> {
    #[cfg(windows)]
    let base = rfd::FileDialog::new().pick_folder()?;
    #[cfg(not(windows))]
    let base = config::data_dir().join("export");
    let dir = base.join(folder);
    let written = std::fs::create_dir_all(&dir).and_then(|()| {
        files
            .iter()
            .try_for_each(|(name, text)| std::fs::write(dir.join(name), text))
    });
    Some(written.map(|()| {
        let _ = open::that_detached(&dir);
        dir
    }))
}

/// Pasang CSS pengguna setelah diperiksa ukuran dan isinya.
fn import_css(source: &std::path::Path, target: &std::path::Path) -> Result<(), &'static str> {
    let size = std::fs::metadata(source)
        .map_err(|_| "css_unreadable")?
        .len();
    if size > crate::server::MAX_CSS_BYTES {
        return Err("css_too_big");
    }
    let text = std::fs::read_to_string(source).map_err(|_| "css_unreadable")?;
    target
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(target, text))
        .map_err(|_| "css_unreadable")
}

impl App {
    /// Judul halaman, navigasi samping, lalu isi.
    fn with_nav<T: PartialEq + Copy>(
        &mut self,
        ui: &mut Ui,
        items: &[(T, &str)],
        current: &mut T,
        body: impl FnOnce(&mut Self, &mut Ui, T),
    ) {
        let full = ui.max_rect();
        let nav = egui::Rect::from_min_size(full.min, egui::vec2(NAV_WIDTH, full.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(nav), |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if self.search_box(ui) {
                return;
            }
            for &(value, key) in items {
                let tip = self.tr(&format!("tip_{key}"));
                if theme::nav_item(ui, *current == value, self.t(key), &tip)
                    && *current != value
                    && self.can_leave()
                {
                    *current = value;
                }
            }
        });
        let content = egui::Rect::from_min_max(
            egui::pos2(nav.max.x + f32::from(theme::PAD), full.min.y),
            full.max,
        );
        ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| {
            let title = items.iter().find(|i| i.0 == *current).map_or("", |i| i.1);
            ui.label(egui::RichText::new(self.tr(title)).font(theme::bold(18.0)));
            ui.separator();
            body(self, ui, *current);
        });
    }

    /// Kotak cari pengaturan di atas navigasi. `true` = sedang menampilkan hasil.
    fn search_box(&mut self, ui: &mut Ui) -> bool {
        let hint_text = self.tr("search_settings");
        ui.add(
            TextEdit::singleline(&mut self.settings_query)
                .hint_text(hint_text)
                .char_limit(40)
                .desired_width(NAV_WIDTH - 8.0),
        )
        .on_hover_text(self.tr("tip_search_settings"));
        ui.add_space(4.0);
        if self.settings_query.trim().is_empty() {
            return false;
        }
        let found = search::find(&self.i18n, &self.cfg.language, &self.settings_query);
        if found.is_empty() {
            hint(ui, self.t("search_none"));
        }
        let mut go = None;
        egui::ScrollArea::vertical()
            .id_salt("search-results")
            .show(ui, |ui| {
                for (at, key) in found {
                    let text = format!("{}\n{}", self.t(key), self.t(at.name()));
                    let text = egui::RichText::new(text).small();
                    let button = egui::Button::new(text)
                        .frame(false)
                        .wrap()
                        .min_size(egui::vec2(NAV_WIDTH - 8.0, 30.0));
                    if ui.add(button).clicked() {
                        go = Some((at, key));
                    }
                    ui.separator();
                }
            });
        if let Some((at, key)) = go {
            if self.can_leave() {
                self.settings_query.clear();
                self.page = at.page();
                match at {
                    search::At::Live(tab) => self.live_tab = tab,
                    search::At::Set(tab) => self.settings_tab = tab,
                }
                self.tiktok_advanced |= key == "tiktok_login";
                self.youtube_advanced |= key == "youtube_shorts";
                theme::goto(ui.ctx(), self.tr(key));
            }
        }
        true
    }

    pub(super) fn live_page(&mut self, ui: &mut Ui) {
        if !self.cfg.livechat_enabled {
            ui.vertical_centered(|ui| {
                ui.add_space(64.0);
                ui.label(self.tr("module_off"));
                ui.add_space(8.0);
                if primary_button(ui, self.t("module_enable"), self.t("tip_livechat_module")) {
                    // Berlaku langsung, tanpa bilah simpan.
                    self.hub.update_config(|s| s.livechat_enabled = true);
                    self.cfg.livechat_enabled = true;
                    self.apply();
                }
            });
            return;
        }
        let items = [
            (LiveTab::Chat, "live_chat"),
            (LiveTab::Account, "live_account"),
            (LiveTab::Look, "live_look"),
            (LiveTab::Filter, "live_filter"),
            (LiveTab::Gifts, "live_gifts"),
            (LiveTab::Overlay, "live_overlay"),
            (LiveTab::Popout, "live_popout"),
            (LiveTab::Obs, "obs"),
            (LiveTab::Phone, "live_phone"),
        ];
        let mut current = self.live_tab;
        let opened = current;
        self.with_nav(ui, &items, &mut current, |app, ui, tab| match tab {
            LiveTab::Chat if app.cfg.popout_open => app.popped_out(ui),
            LiveTab::Chat => app.chat_view(ui, false),
            LiveTab::Account => page(ui, "account", |ui| app.connection_settings(ui)),
            LiveTab::Look => page(ui, "look", |ui| app.chat_look_settings(ui)),
            LiveTab::Filter => page(ui, "filter", |ui| app.filter_settings(ui)),
            LiveTab::Gifts => page(ui, "gifts", |ui| app.gift_settings(ui)),
            LiveTab::Overlay => page(ui, "overlay", |ui| app.overlay_settings(ui)),
            LiveTab::Popout => page(ui, "popout", |ui| app.popout_settings(ui)),
            LiveTab::Obs => page(ui, "obs", |ui| app.obs_settings(ui)),
            LiveTab::Phone => page(ui, "phone", |ui| app.phone_settings(ui)),
        });
        // Pintasan cari bisa memindahkan halaman selama menggambar.
        if current != opened {
            self.live_tab = current;
        }
    }

    fn popped_out(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(64.0);
            ui.label(self.tr("popped_out"));
            hint(
                ui,
                &format!("{}: {}", self.t("lock_help"), self.cfg.lock_hotkey),
            );
            ui.add_space(8.0);
            if primary_button(ui, self.t("dock"), self.t("tip_dock")) {
                self.cfg.popout_open = false;
            }
            if button(ui, self.t("reset_window"), self.t("tip_reset_window")) {
                // Ditutup lalu dibuka lagi di posisi bawaan.
                self.cfg.popout_rect = None;
                self.cfg.popout_open = false;
                self.popout_start = None;
            }
        });
    }

    /// Baris status di bawah sebuah platform: tersambung atau alasan gagal.
    fn status_line(&self, ui: &mut Ui, p: Platform) {
        let blocked = self.hub.store().blocked.get(&p).cloned();
        if let Some(country) = blocked {
            let text = self.tr("blocked_in").replace("{country}", &country);
            ui.colored_label(yellow(ui), format!("⚠ {text}"));
        }
        let status = self.hub.store().status.get(&p).cloned().unwrap_or_default();
        let (color, text) = match &status {
            Status::Off => return,
            Status::Connected => (
                egui::Color32::from_rgb(70, 210, 110),
                self.tr("st_connected"),
            ),
            Status::Connecting => (
                egui::Color32::from_rgb(240, 190, 60),
                self.tr("st_connecting"),
            ),
            Status::Error(e) => (
                ui.visuals().error_fg_color,
                format!("{}: {e}", self.t("st_error")),
            ),
        };
        ui.horizontal(|ui| {
            // Sejajar dengan nama platform (logo + sakelar + jarak).
            ui.add_space(64.0);
            let label = egui::RichText::new(format!("• {text}"))
                .small()
                .color(color);
            ui.add(egui::Label::new(label).truncate())
                .on_hover_text(text);
        });
    }

    fn platform_row(&mut self, ui: &mut Ui, p: Platform) {
        let placeholder = self.tr(&format!("target_{}", p.id()));
        let tip = self.tr("tip_platform");
        let advanced = self.tr("advanced");
        let advanced_tip = self.tr("tip_advanced");
        self.icons.look(&self.cfg.appearance);
        // Di tab Akun logo asli layanan donasi selalu tampil.
        self.icons.brand.set(true);
        ui.horizontal(|ui| {
            self.icons.platform(ui, p, 20.0);
            let Some(channel) = self.cfg.channel_mut(p) else {
                return;
            };
            theme::toggle(ui, &mut channel.enabled).on_hover_text(&tip);
            ui.label(p.name());
            let open = match p {
                Platform::Youtube => Some(&mut self.youtube_advanced),
                Platform::Kick => Some(&mut self.kick_advanced),
                Platform::Tiktok => Some(&mut self.tiktok_advanced),
                _ => None,
            };
            if let Some(open) = open {
                let arrow = if *open { "▲" } else { "▼" };
                let text = egui::RichText::new(format!("{advanced} {arrow}")).small();
                if ui
                    .selectable_label(*open, text)
                    .on_hover_text(&advanced_tip)
                    .clicked()
                {
                    *open = !*open;
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let width = (ui.available_width() - 8.0).clamp(80.0, 300.0);
                ui.add(
                    TextEdit::singleline(&mut channel.target)
                        .hint_text(&placeholder)
                        .password(p == Platform::Saweria)
                        .desired_width(width),
                )
                .on_hover_text(&placeholder);
            });
        });
        if p == Platform::Youtube && self.youtube_advanced {
            self.youtube_shorts(ui);
        }
        if p == Platform::Kick && self.kick_advanced {
            let (label, tip) = (self.tr("kick_room"), self.tr("tip_kick_room"));
            ui.indent("kick-advanced", |ui| {
                field(ui, &label, &tip, &mut self.cfg.kick_chatroom_id, false);
            });
        }
        if p == Platform::Tiktok && self.tiktok_advanced {
            self.tiktok_login(ui);
        }
        self.status_line(ui, p);
    }

    /// Double live: chat live kedua (biasanya Shorts) ikut dibaca.
    fn youtube_shorts(&mut self, ui: &mut Ui) {
        let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
        let [on, link] = ["youtube_shorts", "shorts_link"].map(l);
        let auto = self.tr("shorts_auto");
        let shorts = &mut self.cfg.youtube_shorts;
        sub(ui, |ui| {
            switch(ui, &mut shorts.enabled, false, &on.0, &on.1);
            if shorts.enabled {
                sub(ui, |ui| {
                    field(ui, &link.0, &link.1, &mut shorts.target, false);
                    hint(ui, &auto);
                });
            }
        });
    }

    /// Jalur lanjutan: sambung memakai sesi login TikTok milik pengguna.
    fn tiktok_login(&mut self, ui: &mut Ui) {
        let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
        let [on, session, idc] = ["tiktok_login", "tiktok_session", "tiktok_idc"].map(l);
        let warning = self.tr("tiktok_login_warning");
        let steps = self.tr("tiktok_login_steps");
        let yellow = yellow(ui);
        let login = &mut self.cfg.tiktok_login;
        sub(ui, |ui| {
            switch(ui, &mut login.enabled, false, &on.0, &on.1);
            if !login.enabled {
                return;
            }
            sub(ui, |ui| {
                ui.colored_label(yellow, format!("⚠ {warning}"));
                field(ui, &session.0, &session.1, &mut login.session, true);
                field(ui, &idc.0, &idc.1, &mut login.idc, false);
                hint(ui, &steps);
            });
        });
    }

    fn connection_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("platforms"), |ui| {
            for p in Platform::CHAT {
                self.platform_row(ui, p);
            }
            let (label, tip) = (self.tr("viewers"), self.tr("tip_viewers"));
            switch(
                ui,
                &mut self.cfg.viewer_counts,
                defaults().viewer_counts,
                &label,
                &tip,
            );
            if button(ui, self.t("reconnect"), self.t("tip_reconnect")) {
                let _ = self.commands.send(Command::ReconnectAll);
            }
        });
        card(ui, &self.tr("donations"), |ui| {
            let (label, tip) = (self.tr("donation_logos"), self.tr("tip_donation_logos"));
            switch(
                ui,
                &mut self.cfg.appearance.donation_logos,
                defaults().appearance.donation_logos,
                &label,
                &tip,
            );
            ui.separator();
            self.platform_row(ui, Platform::Saweria);
            ui.separator();
            self.tako_settings(ui);
        });
    }

    fn tako_settings(&mut self, ui: &mut Ui) {
        self.icons.brand.set(true);
        let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
        let [relay, token] = ["relay_url", "tako_token"].map(l);
        let tip = self.tr("tip_tako");
        ui.horizontal(|ui| {
            self.icons.platform(ui, Platform::Tako, 20.0);
            theme::toggle(ui, &mut self.cfg.tako.enabled).on_hover_text(&tip);
            theme::label(ui, "Tako (webhook)").on_hover_text(&tip);
        });
        self.status_line(ui, Platform::Tako);
        if !self.cfg.tako.enabled {
            return;
        }
        let (kind, kind_tip) = (self.tr("link_type"), self.tr("tip_link_type"));
        let (public, private) = (self.tr("link_public"), self.tr("link_private"));
        setting(ui, &kind, &kind_tip, |ui| {
            let options = [(false, public.as_str()), (true, private.as_str())];
            segmented(ui, &mut self.cfg.tako.private, &options, &kind_tip);
        });
        if !self.cfg.tako.private {
            let yellow = yellow(ui);
            let warning = self.t("public_warning").replace("{time}", &reset_clock());
            ui.colored_label(yellow, format!("⚠ {warning}"));
        } else {
            field(ui, &relay.0, &relay.1, &mut self.cfg.tako.relay_url, false);
            hint(ui, self.t("relay_url_hint"));
            self.relay_guide(ui);
        }
        let url = crate::platforms::tako::webhook_url(self.cfg.tako.relay(), &self.cfg.tako.secret);
        match url {
            Some(url) => {
                hint(ui, &url);
                ui.horizontal_wrapped(|ui| {
                    let (label, tip) = (self.t("copy_webhook"), self.t("tip_copy_webhook"));
                    copy_button(ui, true, label, tip, &url);
                    if button(ui, self.t("new_url"), self.t("tip_new_url")) {
                        self.cfg.tako.secret = config::random_token();
                    }
                });
            }
            None => hint(
                ui,
                self.t(if self.cfg.tako.private {
                    "relay_missing"
                } else {
                    "public_missing"
                }),
            ),
        }
        field(ui, &token.0, &token.1, &mut self.cfg.tako.token, true);
        if !self.cfg.tako.private && self.cfg.tako.token.trim().is_empty() {
            ui.colored_label(yellow(ui), self.t("token_missing"));
        }
        hint(ui, self.t("tako_steps"));
    }

    /// Panduan membuat relay sendiri, pilihan penyedia lewat drop down.
    fn relay_guide(&mut self, ui: &mut Ui) {
        egui::CollapsingHeader::new(self.tr("relay_guide"))
            .id_salt("relay-guide")
            .show(ui, |ui| {
                let id = egui::Id::unique("relay-provider");
                let mut node: bool = ui.data_mut(|d| d.get_temp(id).unwrap_or_default());
                let names = [self.tr("provider_cloudflare"), self.tr("provider_node")];
                let (label, tip) = (self.tr("provider"), self.tr("tip_provider"));
                setting(ui, &label, &tip, |ui| {
                    egui::ComboBox::from_id_salt("provider")
                        .selected_text(&names[usize::from(node)])
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut node, false, &names[0]);
                            ui.selectable_value(&mut node, true, &names[1]);
                        });
                });
                ui.data_mut(|d| d.insert_temp(id, node));
                ui.add(
                    egui::Label::new(self.tr(if node {
                        "steps_node"
                    } else {
                        "steps_cloudflare"
                    }))
                    .wrap(),
                );
                let links: &[(&str, &str)] = if node {
                    &[("render.com", "https://render.com")]
                } else {
                    &[
                        ("nodejs.org", "https://nodejs.org"),
                        ("dash.cloudflare.com", "https://dash.cloudflare.com/sign-up"),
                    ]
                };
                ui.horizontal_wrapped(|ui| {
                    if primary_button(
                        ui,
                        self.t("save_relay_files"),
                        self.t("tip_save_relay_files"),
                    ) {
                        let files: &[(&str, &str)] =
                            if node { &RELAY_NODE } else { &RELAY_CLOUDFLARE };
                        self.report_export(export("henosis-relay", files));
                    }
                    for (name, url) in links {
                        if button(ui, name, url) {
                            let _ = open::that_detached(url);
                        }
                    }
                });
                if !self.file_notice.is_empty() {
                    hint(ui, &self.file_notice);
                }
            });
    }

    fn report_export(&mut self, result: Option<std::io::Result<std::path::PathBuf>>) {
        self.file_notice = match result {
            Some(Ok(dir)) => format!("{} {}", self.t("saved_to"), dir.display()),
            Some(Err(e)) => format!("{}: {e}", self.t("save_failed")),
            None => return,
        };
    }

    /// Baris contoh memakai penggambar yang sama dengan chat asli.
    fn preview(&mut self, ui: &mut Ui) {
        let mut a = Message::new(Platform::Youtube, "dimas04", "gas ranked bang");
        let mut b = Message::new(Platform::Youtube, "Nadia Putri", "pin jadwalnya ya");
        b.roles.moderator = true;
        let mut c = Message::new(Platform::Tiktok, "rizky_gaming_panjang", "clutch parah 🔥");
        c.roles.favorite = true;
        for (i, m) in [&mut a, &mut b, &mut c].into_iter().enumerate() {
            m.seq = i as u64;
            m.time_ms = 0;
        }
        card(ui, self.t("preview"), |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for m in [&a, &b, &c] {
                self.row(ui, m, false);
            }
        });
    }

    fn chat_look_settings(&mut self, ui: &mut Ui) {
        self.preview(ui);
        card(ui, &self.tr("layout"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [row_style, mode, background, logo, panel] = [
                "row_style",
                "mode",
                "row_background",
                "platform_logo",
                "donation_panel",
            ]
            .map(l);
            let (own, into) = (self.tr("panel_own"), self.tr("panel_into"));
            let t = |k: &str| self.tr(k);
            let (one, two) = (t("one_line"), t("two_lines"));
            let (combined, stacked, columns) =
                (t("mode_combined"), t("mode_stacked"), t("mode_columns"));
            let (plain, alternating) = (t("plain"), t("alternating"));
            let (none, start, on_avatar) = (t("logo_none"), t("logo_start"), t("logo_avatar"));
            let a = &mut self.cfg.appearance;
            setting(ui, &row_style.0, &row_style.1, |ui| {
                let options = [(false, one.as_str()), (true, two.as_str())];
                segmented(ui, &mut a.two_lines, &options, &row_style.1);
                reset(ui, &mut a.two_lines, &defaults().appearance.two_lines);
            });
            setting(ui, &mode.0, &mode.1, |ui| {
                let options = [
                    (ChatMode::Combined, combined.as_str()),
                    (ChatMode::Stacked, stacked.as_str()),
                    (ChatMode::Columns, columns.as_str()),
                ];
                segmented(ui, &mut a.mode, &options, &mode.1);
                reset(ui, &mut a.mode, &defaults().appearance.mode);
            });
            let donations = [
                (self.cfg.saweria.enabled, "Saweria", &mut a.saweria_panel),
                (self.cfg.tako.enabled, "Tako", &mut a.tako_panel),
            ];
            if a.mode != ChatMode::Combined && donations.iter().any(|d| d.0) {
                let available: Vec<Platform> = [
                    (Platform::Youtube, self.cfg.youtube.enabled),
                    (Platform::Tiktok, self.cfg.tiktok.enabled),
                    (Platform::Twitch, self.cfg.twitch.enabled),
                    (Platform::Kick, self.cfg.kick.enabled),
                ]
                .into_iter()
                .filter_map(|(p, on)| on.then_some(p))
                .collect();
                sub(ui, |ui| {
                    theme::label(ui, &panel.0).on_hover_text(&panel.1);
                    for (_, name, value) in donations.into_iter().filter(|d| d.0) {
                        setting(ui, name, &panel.1, |ui| {
                            let selected = available
                                .iter()
                                .find(|p| p.id() == value.as_str())
                                .map_or(own.as_str(), |p| p.name());
                            egui::ComboBox::from_id_salt(("panel", name))
                                .selected_text(selected)
                                .width(160.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(value, "own".into(), &own);
                                    for p in &available {
                                        let text = format!("{into} {}", p.name());
                                        ui.selectable_value(value, p.id().into(), text);
                                    }
                                });
                        });
                    }
                });
            }
            setting(ui, &background.0, &background.1, |ui| {
                let options = [(false, plain.as_str()), (true, alternating.as_str())];
                segmented(ui, &mut a.alternate_rows, &options, &background.1);
                reset(
                    ui,
                    &mut a.alternate_rows,
                    &defaults().appearance.alternate_rows,
                );
            });
            setting(ui, &logo.0, &logo.1, |ui| {
                let options = [
                    (LogoPos::None, none.as_str()),
                    (LogoPos::RowStart, start.as_str()),
                    (LogoPos::OnAvatar, on_avatar.as_str()),
                ];
                segmented(ui, &mut a.logo_pos, &options, &logo.1);
                reset(ui, &mut a.logo_pos, &defaults().appearance.logo_pos);
            });
        });
        card(ui, &self.tr("row_content"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [font, time, avatar, icons, at, truncate, chars, back, seconds, footer] = [
                "font_size",
                "show_time",
                "show_avatar",
                "role_icons",
                "at_names",
                "truncate_names",
                "name_chars",
                "auto_return",
                "auto_return_seconds",
                "show_footer",
            ]
            .map(l);
            let [emotes, images, badges, mono, icon_size, chat_font] = [
                "show_emotes",
                "show_gift_images",
                "member_badges",
                "mono_logos",
                "role_icon_size",
                "chat_font",
            ]
            .map(l);
            let [third, animate] = ["emote_providers", "animate_emotes"].map(l);
            let search_font = self.tr("search_font");
            let a = &mut self.cfg.appearance;
            slider(
                ui,
                &font.0,
                &font.1,
                &mut a.font_size,
                defaults().appearance.font_size,
                8.0..=40.0,
            );
            let list = self
                .font_list
                .get_or_insert_with(|| theme::font_choices(&config::data_dir()));
            let mut options = vec![
                ("inter".to_string(), "Inter".to_string()),
                ("montserrat".to_string(), "Montserrat".to_string()),
            ];
            options.extend(list.iter().map(|p| file_option(p)));
            setting(ui, &chat_font.0, &chat_font.1, |ui| {
                reset(ui, &mut a.chat_font, &defaults().appearance.chat_font);
                search_combo(
                    ui,
                    "chat-font",
                    &mut a.chat_font,
                    &options,
                    Some(("jakarta", "Plus Jakarta Sans ✨")),
                    &search_font,
                    &chat_font.1,
                );
            });
            switch(
                ui,
                &mut a.show_emotes,
                defaults().appearance.show_emotes,
                &emotes.0,
                &emotes.1,
            );
            if a.show_emotes {
                let providers = &mut self.cfg.emote_providers;
                sub(ui, |ui| {
                    theme::label(ui, &third.0).on_hover_text(&third.1);
                    let d = &defaults().emote_providers;
                    for (on, default, name) in [
                        (&mut providers.seventv, d.seventv, "7TV"),
                        (&mut providers.bttv, d.bttv, "BetterTTV"),
                        (&mut providers.ffz, d.ffz, "FrankerFaceZ"),
                    ] {
                        switch(ui, on, default, name, &third.1);
                    }
                    switch(
                        ui,
                        &mut a.animate_emotes,
                        defaults().appearance.animate_emotes,
                        &animate.0,
                        &animate.1,
                    );
                });
            }
            switch(
                ui,
                &mut a.show_gift_images,
                defaults().appearance.show_gift_images,
                &images.0,
                &images.1,
            );
            switch(
                ui,
                &mut a.member_badges,
                defaults().appearance.member_badges,
                &badges.0,
                &badges.1,
            );
            switch(
                ui,
                &mut a.mono_logos,
                defaults().appearance.mono_logos,
                &mono.0,
                &mono.1,
            );
            switch(
                ui,
                &mut a.show_time,
                defaults().appearance.show_time,
                &time.0,
                &time.1,
            );
            switch(
                ui,
                &mut a.show_avatar,
                defaults().appearance.show_avatar,
                &avatar.0,
                &avatar.1,
            );
            switch(
                ui,
                &mut a.role_icons,
                defaults().appearance.role_icons,
                &icons.0,
                &icons.1,
            );
            if a.role_icons {
                sub(ui, |ui| {
                    slider(
                        ui,
                        &icon_size.0,
                        &icon_size.1,
                        &mut a.role_icon_size,
                        defaults().appearance.role_icon_size,
                        0.8..=2.0,
                    );
                });
            }
            switch(
                ui,
                &mut a.at_names,
                defaults().appearance.at_names,
                &at.0,
                &at.1,
            );
            switch(
                ui,
                &mut a.truncate_names,
                defaults().appearance.truncate_names,
                &truncate.0,
                &truncate.1,
            );
            if a.truncate_names {
                sub(ui, |ui| {
                    number(
                        ui,
                        &chars.0,
                        &chars.1,
                        &mut a.name_chars,
                        defaults().appearance.name_chars,
                        4..=60,
                    );
                });
            }
            switch(
                ui,
                &mut a.auto_return,
                defaults().appearance.auto_return,
                &back.0,
                &back.1,
            );
            if a.auto_return {
                sub(ui, |ui| {
                    number(
                        ui,
                        &seconds.0,
                        &seconds.1,
                        &mut a.auto_return_seconds,
                        defaults().appearance.auto_return_seconds,
                        2..=120,
                    );
                });
            }
            switch(
                ui,
                &mut a.show_footer,
                defaults().appearance.show_footer,
                &footer.0,
                &footer.1,
            );
        });
        card(ui, &self.tr("palette"), |ui| {
            hint(ui, self.t("tip_palette"));
            let names = PALETTES.map(|p| self.tr(p.0));
            let who = [
                "viewer",
                "role_favorite",
                "role_moderator",
                "role_member",
                "role_verified",
            ]
            .map(|k| self.tr(k));
            let columns = if ui.available_width() >= 440.0 { 4 } else { 2 };
            let width = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
            let surface = theme::rgb(self.cfg.appearance.row_color);
            let a = &mut self.cfg.appearance;
            egui::Grid::new("palettes")
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    for (i, ((_, colors), name)) in PALETTES.iter().zip(&names).enumerate() {
                        let active = [
                            a.name_color,
                            a.favorite.color,
                            a.moderator.color,
                            a.member.color,
                            a.verified.color,
                        ] == *colors;
                        let size = egui::vec2(width, 24.0 + 17.0 * 5.0 + 8.0);
                        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                        let border = if active {
                            theme::accent(ui)
                        } else if response.hovered() {
                            theme::muted(ui)
                        } else {
                            ui.visuals().widgets.noninteractive.bg_stroke.color
                        };
                        ui.painter().rect(
                            rect,
                            8.0,
                            surface,
                            egui::Stroke::new(if active { 2.0 } else { 1.0 }, border),
                            egui::StrokeKind::Inside,
                        );
                        let painter = ui.painter().with_clip_rect(rect.shrink(4.0));
                        painter.text(
                            rect.min + egui::vec2(10.0, 8.0),
                            egui::Align2::LEFT_TOP,
                            name,
                            theme::bold(11.0),
                            theme::muted(ui),
                        );
                        for (line, (label, color)) in who.iter().zip(colors).enumerate() {
                            painter.text(
                                rect.min + egui::vec2(10.0, 28.0 + 17.0 * line as f32),
                                egui::Align2::LEFT_TOP,
                                label,
                                theme::bold(12.0),
                                theme::rgb(*color),
                            );
                        }
                        if response.on_hover_text(name).clicked() {
                            [
                                a.name_color,
                                a.favorite.color,
                                a.moderator.color,
                                a.member.color,
                                a.verified.color,
                            ] = *colors;
                        }
                        if (i + 1) % columns == 0 {
                            ui.end_row();
                        }
                    }
                });
        });
        card(ui, &self.tr("chat_colors"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [text, name, rows, grid, grid_color] = [
                "text_color",
                "name_color",
                "row_color",
                "show_grid",
                "grid_color",
            ]
            .map(l);
            let a = &mut self.cfg.appearance;
            color(
                ui,
                &name.0,
                &name.1,
                &mut a.name_color,
                defaults().appearance.name_color,
            );
            color(
                ui,
                &text.0,
                &text.1,
                &mut a.text_color,
                defaults().appearance.text_color,
            );
            color(
                ui,
                &rows.0,
                &rows.1,
                &mut a.row_color,
                defaults().appearance.row_color,
            );
            switch(
                ui,
                &mut a.show_grid,
                defaults().appearance.show_grid,
                &grid.0,
                &grid.1,
            );
            if a.show_grid {
                sub(ui, |ui| {
                    color(
                        ui,
                        &grid_color.0,
                        &grid_color.1,
                        &mut a.grid_color,
                        defaults().appearance.grid_color,
                    );
                });
            }
        });
        self.role_settings(ui);
        self.feature_settings(ui);
    }

    fn gift_settings(&mut self, ui: &mut Ui) {
        let mut sample = Message::gift(Platform::Tiktok, "shirou", "", "5").with_note("Rose x5");
        sample.coins = true;
        card(ui, self.t("preview"), |ui| {
            let (rect, _) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::hover());
            self.gift_card(ui, ui.painter(), rect, &sample, 0.7);
            hint(ui, self.t("alert_overlay_hint"));
        });
        card(ui, &self.tr("alert_events"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [toasts, gift, superchat, member, donation, raid] = [
                "toasts",
                "ev_gift",
                "ev_superchat",
                "ev_member",
                "ev_donation",
                "ev_raid",
            ]
            .map(l);
            let a = &mut self.cfg.appearance;
            switch(
                ui,
                &mut a.toasts,
                defaults().appearance.toasts,
                &toasts.0,
                &toasts.1,
            );
            if a.toasts {
                sub(ui, |ui| {
                    let (e, d) = (&mut a.alerts, &defaults().appearance.alerts);
                    for (on, default, text) in [
                        (&mut e.gift, d.gift, &gift),
                        (&mut e.superchat, d.superchat, &superchat),
                        (&mut e.member, d.member, &member),
                        (&mut e.donation, d.donation, &donation),
                        (&mut e.raid, d.raid, &raid),
                    ] {
                        switch(ui, on, default, &text.0, &text.1);
                    }
                });
            }
        });
        card(ui, &self.tr("notifications"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [seconds, stack, gift_color, anim, speed] = [
                "toast_seconds",
                "toast_stack",
                "gift_color",
                "chat_animation",
                "animation_speed",
            ]
            .map(l);
            let a = &mut self.cfg.appearance;
            if a.toasts {
                slider(
                    ui,
                    &seconds.0,
                    &seconds.1,
                    &mut a.toast_seconds,
                    defaults().appearance.toast_seconds,
                    2..=60,
                );
                setting(ui, &stack.0, &stack.1, |ui| {
                    let options = [(1, "1"), (2, "2"), (3, "3"), (4, "4"), (5, "5")];
                    segmented(ui, &mut a.toast_stack, &options, &stack.1);
                    reset(ui, &mut a.toast_stack, &defaults().appearance.toast_stack);
                });
            }
            color(
                ui,
                &gift_color.0,
                &gift_color.1,
                &mut a.gift_color,
                defaults().appearance.gift_color,
            );
            let n = &mut self.cfg.animation;
            switch(ui, &mut n.chat, defaults().animation.chat, &anim.0, &anim.1);
            if n.chat {
                sub(ui, |ui| {
                    slider(
                        ui,
                        &speed.0,
                        &speed.1,
                        &mut n.chat_speed,
                        defaults().animation.chat_speed,
                        0.5..=4.0,
                    );
                });
            }
            if button(ui, self.t("sample"), self.t("tip_sample")) {
                self.samples();
            }
        });
    }

    fn role_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("roles"), |ui| {
            let names = [
                "role_favorite",
                "role_moderator",
                "role_member",
                "role_verified",
            ]
            .map(|k| self.tr(k));
            let tip = self.tr("tip_role");
            let pick = self.tr("tip_pick_icon");
            let custom = self.tr("custom_icon");
            let custom_tip = self.tr("tip_custom_icon");
            let zoom = self.tr("zoom");
            let name_only = self.tr("name_only");
            let name_only_tip = self.tr("tip_name_only");
            let remove = self.tr("remove_icon");
            let (order_label, order_tip) = (self.tr("role_order"), self.tr("tip_role_order"));
            let builtin = self.tr("builtin_icon");
            let ctx = ui.ctx().clone();
            let icons = &self.icons;
            let a = &mut self.cfg.appearance;
            let order = a.role_order.clone();
            let mut moved = None;
            let mut roles: [(&str, &mut RoleStyle); 4] = [
                ("favorite", &mut a.favorite),
                ("moderator", &mut a.moderator),
                ("member", &mut a.member),
                ("verified", &mut a.verified),
            ];
            let mut only = !a.highlight_roles;
            let default = &defaults().appearance;
            switch(
                ui,
                &mut only,
                !default.highlight_roles,
                &name_only,
                &name_only_tip,
            );
            a.highlight_roles = !only;
            theme::label(ui, &order_label).on_hover_text(&order_tip);
            // Baris digambar sesuai urutan prioritas.
            let ids = ["favorite", "moderator", "member", "verified"];
            let position = |id: &str| order.iter().position(|o| o == id).unwrap_or(4);
            roles.sort_by_key(|r| position(r.0));
            for (row, (id, role)) in roles.into_iter().enumerate() {
                let name = ids
                    .iter()
                    .position(|i| *i == id)
                    .map_or("", |i| names[i].as_str());
                // Panah berada satu baris dengan perannya.
                let number = format!("{}. {name}", row + 1);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for (text, to) in [("▲", row.checked_sub(1)), ("▼", Some(row + 1))] {
                        let to = to.filter(|t| *t < 4);
                        let button = egui::Button::new(egui::RichText::new(text).small());
                        if ui
                            .add_enabled(to.is_some(), button)
                            .on_hover_text(&order_tip)
                            .clicked()
                        {
                            moved = to.map(|t| (row, t));
                        }
                    }
                    ui.add_space(5.0);
                    ui.vertical(|ui| {
                        setting(ui, &number, &tip, |ui| {
                            theme::toggle(ui, &mut role.enabled).on_hover_text(&tip);
                            ui.color_edit_button_srgb(&mut role.color)
                                .on_hover_text(&tip);
                            if let Some(texture) = icons.role(&ctx, id, role) {
                                let uv = if role.image.is_empty() {
                                    chat::zoomed(1.0)
                                } else {
                                    chat::zoomed(role.zoom)
                                };
                                let image = egui::Image::new(egui::load::SizedTexture::new(
                                    texture,
                                    [22.0, 22.0],
                                ))
                                .uv(uv);
                                ui.add(image).on_hover_text(&pick);
                            }
                            ui.menu_button("…", |ui| {
                                ui.set_max_width(200.0);
                                if button(ui, &builtin, &pick) {
                                    role.icon = config::BUILTIN_ICON.into();
                                    role.image.clear();
                                    ui.close();
                                }
                                ui.horizontal_wrapped(|ui| {
                                    for emoji in ROLE_EMOJI {
                                        let Some(texture) = icons.emoji(&ctx, emoji) else {
                                            continue;
                                        };
                                        let image =
                                            egui::load::SizedTexture::new(texture, [20.0, 20.0]);
                                        if ui
                                            .add(egui::Button::image(image))
                                            .on_hover_text(&pick)
                                            .clicked()
                                        {
                                            role.icon = emoji.to_string();
                                            role.image.clear();
                                            ui.close();
                                        }
                                    }
                                });
                            })
                            .response
                            .on_hover_text(&pick);
                            pick_icon(ui, id, role, &custom, &custom_tip);
                            let original = match id {
                                "favorite" => &default.favorite,
                                "moderator" => &default.moderator,
                                "member" => &default.member,
                                _ => &default.verified,
                            };
                            reset(ui, role, original);
                        })
                    });
                });
                if !role.image.is_empty() {
                    setting(ui, &zoom, &custom_tip, |ui| {
                        if button(ui, &remove, &remove) {
                            role.image.clear();
                        }
                        ui.add(Slider::new(&mut role.zoom, 1.0..=4.0))
                            .on_hover_text(&custom_tip);
                    });
                }
            }
            if let Some((from, to)) = moved {
                if from < a.role_order.len() && to < a.role_order.len() {
                    a.role_order.swap(from, to);
                }
            }
            hint(ui, self.t("roles_help"));
        });
    }

    fn feature_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("features"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [gift, bot, search, hide, history] = [
                "enable_gift_tab",
                "enable_bot_tab",
                "enable_search",
                "hide_bots",
                "max_history",
            ]
            .map(l);
            let s = &mut self.cfg;
            switch(ui, &mut s.gift_tab, defaults().gift_tab, &gift.0, &gift.1);
            switch(ui, &mut s.bot_tab, defaults().bot_tab, &bot.0, &bot.1);
            switch(
                ui,
                &mut s.search_enabled,
                defaults().search_enabled,
                &search.0,
                &search.1,
            );
            switch(
                ui,
                &mut s.hide_bots_in_all,
                defaults().hide_bots_in_all,
                &hide.0,
                &hide.1,
            );
            number(
                ui,
                &history.0,
                &history.1,
                &mut s.max_history,
                defaults().max_history,
                50..=5000,
            );
        });
    }

    /// Apa saja yang tampil di tiap tempat. Dipakai di beberapa halaman dan saling terhubung.
    fn visibility(&mut self, ui: &mut Ui, places: &[&str]) {
        let (summary, tip) = (self.tr("shown"), self.tr("tip_visibility"));
        let platforms: [(&str, String); 6] = [
            ("youtube", "YouTube".into()),
            ("tiktok", "TikTok".into()),
            ("twitch", "Twitch".into()),
            ("kick", "Kick".into()),
            ("saweria", "Saweria".into()),
            ("tako", "Tako".into()),
        ];
        let kinds = [
            "chat",
            "gift",
            "superchat",
            "member",
            "raid",
            "bot",
            "system",
        ]
        .map(|k| (k, self.tr(&format!("vis_{k}"))));
        for place in places {
            let label = self.tr(&format!("in_{place}"));
            let mut items = platforms.to_vec();
            // Overlay alert hanya pernah menampilkan gift dan sejenisnya.
            items.extend(
                kinds
                    .iter()
                    .filter(|k| *place != "alert" || !matches!(k.0, "chat" | "bot" | "system"))
                    .cloned(),
            );
            let show = &mut self.cfg.show;
            let hidden = match *place {
                "app" => &mut show.app,
                "popout" => &mut show.popout,
                "overlay" => &mut show.overlay,
                _ => &mut show.alert,
            };
            setting(ui, &label, &tip, |ui| {
                let default = match *place {
                    "overlay" => config::Show::default().overlay,
                    _ => Vec::new(),
                };
                reset(ui, hidden, &default);
                checklist(ui, hidden, &items, &summary, &tip);
            });
        }
    }

    fn filter_settings(&mut self, ui: &mut Ui) {
        let title = self.tr("visibility");
        card(ui, &title, |ui| {
            hint(ui, self.t("visibility_help"));
            self.visibility(ui, &["app", "popout", "overlay", "alert"]);
            let (label, tip) = (self.tr("hide_bots"), self.tr("tip_hide_bots"));
            switch(
                ui,
                &mut self.cfg.hide_bots_in_all,
                defaults().hide_bots_in_all,
                &label,
                &tip,
            );
        });
        card(ui, &self.tr("price_shown"), |ui| {
            let tip = self.tr("tip_price_shown");
            for p in Platform::CONNECTABLE {
                let hidden = &mut self.cfg.appearance.price_hidden;
                let mut on = !hidden.iter().any(|h| h == p.id());
                if switch(ui, &mut on, true, p.name(), &tip) {
                    if on {
                        hidden.retain(|h| h != p.id());
                    } else {
                        hidden.push(p.id().into());
                    }
                }
            }
        });
        let (name_hint, remove, all) = (
            self.tr("bot_name"),
            self.tr("delete"),
            self.tr("all_platforms"),
        );
        card(ui, &self.tr("bots"), |ui| {
            let tip = self.tr("tip_bot");
            let text = TagText {
                hint: &name_hint,
                tip: &tip,
                remove: &remove,
                all: &all,
            };
            self.icons.look(&self.cfg.appearance);
            tags(ui, "bots", &mut self.cfg.bots, &self.icons, true, &text);
            setting(ui, "", "", |ui| {
                reset(ui, &mut self.cfg.bots, &defaults().bots);
            });
        });
        card(ui, &self.tr("hidden_title"), |ui| {
            let (label, tip) = (self.tr("hide_commands"), self.tr("tip_hide_commands"));
            switch(
                ui,
                &mut self.cfg.hide_commands,
                defaults().hide_commands,
                &label,
                &tip,
            );
            if self.cfg.hide_commands {
                let (prefix_hint, prefix_tip) =
                    (self.tr("prefix_hint"), self.tr("tip_hide_prefixes"));
                sub(ui, |ui| {
                    let text = TagText {
                        hint: &prefix_hint,
                        tip: &prefix_tip,
                        remove: &remove,
                        all: &all,
                    };
                    tags(
                        ui,
                        "prefixes",
                        &mut self.cfg.hide_prefixes,
                        &self.icons,
                        false,
                        &text,
                    );
                });
                ui.separator();
            }
            let tip = self.tr("tip_hide_user");
            let text = TagText {
                hint: &name_hint,
                tip: &tip,
                remove: &remove,
                all: &all,
            };
            tags(ui, "hidden", &mut self.cfg.hidden, &self.icons, true, &text);
        });
        card(ui, &self.tr("favorites"), |ui| {
            let tip = self.tr("tip_fav");
            let text = TagText {
                hint: &name_hint,
                tip: &tip,
                remove: &remove,
                all: &all,
            };
            tags(
                ui,
                "favorites",
                &mut self.cfg.favorites,
                &self.icons,
                true,
                &text,
            );
        });
    }

    fn edit_overlay(&mut self, change: impl FnOnce(&mut config::Overlay)) {
        change(&mut self.cfg.overlay);
    }

    fn server_url(&self, host: &str, path: &str) -> String {
        let s = &self.cfg.server;
        format!("http://{host}:{}/{path}?k={}", s.port, s.token)
    }

    fn overlay_settings(&mut self, ui: &mut Ui) {
        self.server_settings(ui);
        card(ui, &self.tr("overlay_look"), |ui| {
            self.chat_preview(ui, 260.0);
            hint(ui, self.t("preview_note"));
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, self.t("edit_in_app"), self.t("tip_edit_in_app")) {
                    self.editing_alert = false;
                    self.overlay_editor = true;
                }
                let editor = self.server_url("127.0.0.1", "editor");
                ui.add_enabled_ui(self.cfg.server.enabled, |ui| {
                    if button(ui, self.t("open_editor"), self.t("tip_open_editor")) {
                        let _ = open::that_detached(&editor);
                    }
                });
            });
            let (label, tip) = (self.tr("overlay_theme"), self.tr("tip_overlay_theme"));
            ui.label(label).on_hover_text(&tip);
            let mut theme_name = self.cfg.overlay.theme.clone();
            self.theme_gallery(ui, &mut theme_name, &tip);
            self.edit_overlay(|o| o.theme = theme_name);
            self.visibility(ui, &["overlay"]);
        });
        self.alert_settings(ui);
        self.custom_style(ui);
        if self.overlay_editor {
            self.overlay_modal(ui.ctx());
        }
    }

    /// Overlay alert gift: alamat, isi, dan tampilannya terpisah dari overlay chat.
    fn alert_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("alert_overlay"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [on, in_chat] = ["ov_alerts", "alerts_in_chat"].map(l);
            let d = config::Overlay::default();
            switch(
                ui,
                &mut self.cfg.alert.show_alerts,
                d.show_alerts,
                &on.0,
                &on.1,
            );
            switch(
                ui,
                &mut self.cfg.overlay.alerts_in_chat,
                d.alerts_in_chat,
                &in_chat.0,
                &in_chat.1,
            );
            if !self.cfg.alert.show_alerts {
                return;
            }
            self.alert_preview(ui, 180.0);
            let url = self.server_url("127.0.0.1", "alert");
            ui.horizontal_wrapped(|ui| {
                if primary_button(ui, self.t("edit_alert"), self.t("tip_edit_alert")) {
                    self.editing_alert = true;
                    self.overlay_editor = true;
                }
                if self.cfg.server.enabled {
                    let editor = format!("{}&target=alert", self.server_url("127.0.0.1", "editor"));
                    if button(ui, self.t("open_editor"), self.t("tip_open_editor")) {
                        let _ = open::that_detached(editor);
                    }
                    let (label, tip) = (self.t("copy_alert"), self.t("tip_copy_alert"));
                    copy_button(ui, false, label, tip, &url);
                }
                if button(ui, self.t("sample"), self.t("tip_sample")) {
                    self.samples();
                }
            });
            self.visibility(ui, &["alert"]);
        });
    }

    fn custom_style(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("custom_style"), |ui| {
            let targets = [self.tr("target_chat"), self.tr("target_alert")];
            let id = egui::Id::unique("css-target");
            let mut alert: bool = ui.data(|d| d.get_temp(id).unwrap_or_default());
            let tip = self.tr("tip_custom_style");
            let options = [(false, targets[0].as_str()), (true, targets[1].as_str())];
            segmented(ui, &mut alert, &options, &tip);
            ui.data_mut(|d| d.insert_temp(id, alert));
            let path = crate::server::custom_css_path(alert);
            let installed = path.is_file();
            let (label, tip) = (self.tr("use_custom_css"), self.tr("tip_use_custom_css"));
            let style = if alert {
                &mut self.cfg.alert
            } else {
                &mut self.cfg.overlay
            };
            if installed {
                switch(ui, &mut style.custom_css, false, &label, &tip);
            }
            let mut enabled = style.custom_css;
            ui.horizontal_wrapped(|ui| {
                if let Some(source) = self.pick_css(ui) {
                    self.file_notice = match import_css(&source, &path) {
                        Ok(()) => {
                            enabled = true;
                            self.tr("css_installed")
                        }
                        Err(key) => self.tr(key),
                    };
                }
                if installed && button(ui, self.t("remove_css"), self.t("tip_remove_css")) {
                    let _ = std::fs::remove_file(&path);
                    enabled = false;
                    self.file_notice.clear();
                }
                if button(
                    ui,
                    self.t("download_tutorial"),
                    self.t("tip_download_tutorial"),
                ) {
                    self.report_export(export("henosis-overlay-style", &STYLE_TUTORIAL));
                }
            });
            if alert {
                self.cfg.alert.custom_css = enabled;
            } else {
                self.cfg.overlay.custom_css = enabled;
            }
            if !self.file_notice.is_empty() {
                hint(ui, &self.file_notice);
            }
        });
    }

    /// Dialog file di Windows, kotak path di sistem lain.
    fn pick_css(&mut self, ui: &mut Ui) -> Option<std::path::PathBuf> {
        #[cfg(windows)]
        {
            if button(ui, self.t("upload_css"), self.t("tip_upload_css")) {
                return rfd::FileDialog::new()
                    .add_filter("CSS", &["css"])
                    .pick_file();
            }
            None
        }
        #[cfg(not(windows))]
        {
            let tip = self.tr("tip_upload_css");
            ui.menu_button(self.tr("upload_css"), |ui| {
                let key = egui::Id::unique("css-path");
                let mut text: String = ui.data_mut(|d| d.get_temp(key).unwrap_or_default());
                ui.add(TextEdit::singleline(&mut text).desired_width(220.0))
                    .on_hover_text(&tip);
                ui.data_mut(|d| d.insert_temp(key, text.clone()));
                button(ui, "OK", &tip).then(|| {
                    ui.close();
                    std::path::PathBuf::from(text.trim())
                })
            })
            .inner
            .flatten()
        }
    }

    /// Editor overlay di dalam aplikasi: contoh di samping (atau di atas) pengaturannya.
    fn overlay_modal(&mut self, ctx: &egui::Context) {
        let screen = ctx.content_rect().size();
        let wide = screen.x >= 820.0;
        let response = egui::Modal::new(egui::Id::unique("overlay-editor")).show(ctx, |ui| {
            ui.set_width((screen.x - 80.0).min(if wide { 940.0 } else { 520.0 }));
            let alert = self.editing_alert;
            let title = if alert {
                "alert_editor"
            } else {
                "overlay_editor"
            };
            ui.label(egui::RichText::new(self.tr(title)).font(theme::bold(16.0)));
            let height = (screen.y - 170.0).max(160.0);
            if wide {
                ui.columns(2, |columns| {
                    self.editor_preview(&mut columns[0], height.min(460.0));
                    hint(&mut columns[0], self.t("preview_note"));
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .show(&mut columns[1], |ui| self.editor_fields(ui));
                });
            } else {
                let preview = (height * 0.4).min(220.0);
                self.editor_preview(ui, preview);
                egui::ScrollArea::vertical()
                    .max_height((height - preview - 10.0).max(90.0))
                    .show(ui, |ui| self.editor_fields(ui));
            }
            ui.separator();
            ui.horizontal(|ui| {
                if primary_button(ui, self.t("save"), self.t("tip_save")) {
                    self.save_draft();
                    self.overlay_editor = false;
                }
                if button(ui, self.t("close"), self.t("tip_close_editor")) {
                    self.overlay_editor = false;
                }
            });
        });
        if response.should_close() {
            self.overlay_editor = false;
        }
    }

    fn editor_preview(&mut self, ui: &mut Ui, height: f32) {
        if self.editing_alert {
            self.alert_preview(ui, height);
        } else {
            self.chat_preview(ui, height);
        }
    }

    fn editor_fields(&mut self, ui: &mut Ui) {
        if self.editing_alert {
            self.alert_fields(ui);
        } else {
            self.overlay_fields(ui);
        }
    }

    fn alert_fields(&mut self, ui: &mut Ui) {
        let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
        let [theme_row, seconds, position, size, font, animate] = [
            "overlay_theme",
            "ov_alert_seconds",
            "alert_position",
            "alert_size",
            "ov_font",
            "animate_emotes",
        ]
        .map(l);
        let [accent, text, row, row_opacity, border, border_width, radius, name, gift, outline] = [
            "ov_accent",
            "text_color",
            "ov_row_color",
            "ov_row_opacity",
            "ov_border_color",
            "ov_border_width",
            "ov_radius",
            "name_color",
            "gift_color",
            "ov_outline",
        ]
        .map(l);
        let places = ["pos_top", "pos_center", "pos_bottom"].map(|k| self.tr(k));
        let (follow, classic) = (self.tr("follow_theme"), self.tr("theme_classic"));
        let platform = self.tr("ov_platform");
        let platform_tip = self.tr("tip_ov_platform");
        let d = config::Settings::default().alert;
        let mut o = self.cfg.alert.clone();
        let shown = super::preview::row_style(&o);
        let gift_now = self.cfg.appearance.gift_color;

        ui.label(&theme_row.0).on_hover_text(&theme_row.1);
        if ui
            .selectable_label(o.theme == config::ALERT_THEME, classic)
            .clicked()
        {
            o.theme = config::ALERT_THEME.into();
        }
        self.theme_gallery(ui, &mut o.theme, &theme_row.1);
        slider(
            ui,
            &size.0,
            &size.1,
            &mut o.alert_size,
            d.alert_size,
            12..=64,
        );
        number(
            ui,
            &seconds.0,
            &seconds.1,
            &mut o.alert_seconds,
            d.alert_seconds,
            2..=60,
        );
        setting(ui, &position.0, &position.1, |ui| {
            reset(ui, &mut o.alert_position, &d.alert_position);
            let mut current = match o.alert_position.as_str() {
                "center" => 1,
                "bottom" => 2,
                _ => 0,
            };
            let options = [
                (0, places[0].as_str()),
                (1, places[1].as_str()),
                (2, places[2].as_str()),
            ];
            if segmented(ui, &mut current, &options, &position.1) {
                o.alert_position = ["top", "center", "bottom"][current].into();
            }
        });
        font_row(ui, &font, &mut o.font, &follow);
        for (label, value, default) in [
            (&accent, &mut o.accent, &d.accent),
            (&text, &mut o.text_color, &d.text_color),
        ] {
            let mut rgb = hex_color(value);
            let before = rgb;
            color(ui, &label.0, &label.1, &mut rgb, hex_color(default));
            if rgb != before {
                *value = to_hex(rgb);
            }
        }
        theme_color(ui, &name, &mut o.name_color, NAME_COLOR, &follow);
        theme_color(ui, &gift, &mut o.gift_color, gift_now, &follow);
        // Tema klasik punya bentuk tetap; pilihan bentuk baris tidak berpengaruh.
        if o.theme != config::ALERT_THEME {
            theme_color(ui, &row, &mut o.row_color, [12, 11, 15], &follow);
            theme_color(ui, &border, &mut o.border_color, [0; 3], &follow);
            for (label, value, start, range) in [
                (&row_opacity, &mut o.row_opacity, 90, 0..=100),
                (
                    &border_width,
                    &mut o.border_width,
                    shown.border as u32,
                    0..=8,
                ),
                (&radius, &mut o.radius, shown.radius as u32, 0..=60),
            ] {
                theme_number(ui, label, value, start, range, &follow);
            }
        }
        switch(
            ui,
            &mut o.text_outline,
            d.text_outline,
            &outline.0,
            &outline.1,
        );
        switch(
            ui,
            &mut o.show_platform,
            d.show_platform,
            &platform,
            &platform_tip,
        );
        switch(
            ui,
            &mut o.animate_emotes,
            d.animate_emotes,
            &animate.0,
            &animate.1,
        );
        if button(ui, self.t("reset_overlay"), self.t("tip_reset_overlay")) {
            let css = o.custom_css;
            o = d;
            o.custom_css = css;
        }
        self.cfg.alert = o;
    }

    fn overlay_fields(&mut self, ui: &mut Ui) {
        let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
        let [theme_row, platform, fade, size, max, bottom] = [
            "overlay_theme",
            "ov_platform",
            "ov_fade",
            "font_size",
            "ov_max",
            "ov_bottom",
        ]
        .map(l);
        let [accent, text, row, row_alt, row_opacity, border, border_width] = [
            "ov_accent",
            "text_color",
            "ov_row_color",
            "ov_row_alt_color",
            "ov_row_opacity",
            "ov_border_color",
            "ov_border_width",
        ]
        .map(l);
        let [radius, gap, name, gift, font, outline] = [
            "ov_radius",
            "ov_gap",
            "name_color",
            "gift_color",
            "ov_font",
            "ov_outline",
        ]
        .map(l);
        let follow = self.tr("follow_theme");
        let d = &defaults().overlay;
        let mut o = self.cfg.overlay.clone();
        let shown = super::preview::row_style(&o);
        let gift_now = self.cfg.appearance.gift_color;

        ui.label(&theme_row.0).on_hover_text(&theme_row.1);
        self.theme_gallery(ui, &mut o.theme, &theme_row.1);
        slider(ui, &size.0, &size.1, &mut o.font_size, d.font_size, 10..=72);
        font_row(ui, &font, &mut o.font, &follow);
        for (label, value, default) in [
            (&accent, &mut o.accent, &d.accent),
            (&text, &mut o.text_color, &d.text_color),
        ] {
            let mut rgb = hex_color(value);
            let before = rgb;
            color(ui, &label.0, &label.1, &mut rgb, hex_color(default));
            if rgb != before {
                *value = to_hex(rgb);
            }
        }
        let rgb = |c: egui::Color32| [c.r(), c.g(), c.b()];
        for (label, value, start) in [
            (&row, &mut o.row_color, [12, 11, 15]),
            (&row_alt, &mut o.row_alt_color, [28, 27, 31]),
            (
                &border,
                &mut o.border_color,
                shown.border_color.map_or([0; 3], rgb),
            ),
            (&name, &mut o.name_color, shown.name.map_or(NAME_COLOR, rgb)),
            (&gift, &mut o.gift_color, gift_now),
        ] {
            theme_color(ui, label, value, start, &follow);
        }
        for (label, value, start, range) in [
            (&row_opacity, &mut o.row_opacity, 90, 0..=100),
            (
                &border_width,
                &mut o.border_width,
                shown.border as u32,
                0..=8,
            ),
            (&radius, &mut o.radius, shown.radius as u32, 0..=60),
            (&gap, &mut o.gap, shown.gap as u32, 0..=40),
        ] {
            theme_number(ui, label, value, start, range, &follow);
        }
        switch(
            ui,
            &mut o.text_outline,
            d.text_outline,
            &outline.0,
            &outline.1,
        );
        switch(
            ui,
            &mut o.show_platform,
            d.show_platform,
            &platform.0,
            &platform.1,
        );
        let animate = (self.tr("animate_emotes"), self.tr("tip_animate_emotes"));
        switch(
            ui,
            &mut o.animate_emotes,
            d.animate_emotes,
            &animate.0,
            &animate.1,
        );
        switch(
            ui,
            &mut o.align_bottom,
            d.align_bottom,
            &bottom.0,
            &bottom.1,
        );
        number(
            ui,
            &max.0,
            &max.1,
            &mut o.max_messages,
            d.max_messages,
            1..=100,
        );
        number(
            ui,
            &fade.0,
            &fade.1,
            &mut o.fade_seconds,
            d.fade_seconds,
            0..=600,
        );
        self.visibility(ui, &["overlay"]);
        if button(ui, self.t("reset_overlay"), self.t("tip_reset_overlay")) {
            o = d.clone();
        }
        if o != self.cfg.overlay {
            self.edit_overlay(|target| *target = o);
        }
    }

    /// Contoh tiap tema (potret overlay asli).
    fn theme_gallery(&mut self, ui: &mut Ui, current: &mut String, tip: &str) {
        let ctx = ui.ctx().clone();
        let columns = if ui.available_width() >= 360.0 { 2 } else { 1 };
        let width = (ui.available_width() - 8.0 * (columns - 1) as f32) / columns as f32;
        egui::Grid::new("themes")
            .spacing([8.0, 8.0])
            .show(ui, |ui| {
                for (i, name) in config::THEMES.into_iter().enumerate() {
                    let texture = self.theme_thumbs.entry(name).or_insert_with(|| {
                        let image = image::load_from_memory(theme_png(name))
                            .map(|i| i.to_rgba8())
                            .unwrap_or_else(|_| image::RgbaImage::new(2, 1));
                        let size = [image.width() as usize, image.height() as usize];
                        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                        ctx.load_texture(name, pixels, egui::TextureOptions::LINEAR)
                    });
                    let ratio = texture.resolution_vec2().y / texture.resolution_vec2().x.max(1.0);
                    let size = egui::vec2(width, (width - 8.0) * ratio + 26.0);
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                    let active = current == name;
                    let border = if active {
                        theme::accent(ui)
                    } else if response.hovered() {
                        theme::muted(ui)
                    } else {
                        ui.visuals().widgets.noninteractive.bg_stroke.color
                    };
                    ui.painter().rect(
                        rect,
                        8.0,
                        ui.visuals().extreme_bg_color,
                        egui::Stroke::new(if active { 2.0 } else { 1.0 }, border),
                        egui::StrokeKind::Inside,
                    );
                    let picture = egui::Rect::from_min_size(
                        rect.min + egui::vec2(4.0, 4.0),
                        egui::vec2(width - 8.0, (width - 8.0) * ratio),
                    );
                    ui.painter().image(
                        texture.id(),
                        picture,
                        chat::zoomed(1.0),
                        egui::Color32::WHITE,
                    );
                    ui.painter().text(
                        egui::pos2(rect.center().x, rect.max.y - 12.0),
                        egui::Align2::CENTER_CENTER,
                        capitalized(name),
                        theme::bold(12.0),
                        ui.visuals().text_color(),
                    );
                    if response.on_hover_text(tip).clicked() {
                        *current = name.to_string();
                    }
                    if (i + 1) % columns == 0 {
                        ui.end_row();
                    }
                }
            });
    }

    fn popout_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("window"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [style, on_top, opacity, taskbar, disappear] =
                ["popout_style", "on_top", "opacity", "taskbar", "disappear"].map(l);
            let [text_opacity, bubble_opacity] = ["text_opacity", "bubble_opacity"].map(l);
            let hide = l("hide_capture");
            let viewers = l("popout_viewers");
            let [effect, effect_size] = ["text_effect", "effect_size"].map(l);
            let (shadow, outline) = (self.tr("effect_shadow"), self.tr("effect_outline"));
            let (panel, clear, bubbles) = (
                self.tr("style_panel"),
                self.tr("style_clear"),
                self.tr("style_bubbles"),
            );
            let a = &mut self.cfg.appearance;
            // 0 = panel, 1 = tanpa latar, 2 = gelembung.
            let mut current = match (a.full_transparent, a.bubbles) {
                (_, true) => 2,
                (true, false) => 1,
                _ => 0,
            };
            setting(ui, &style.0, &style.1, |ui| {
                let options = [
                    (0, panel.as_str()),
                    (1, clear.as_str()),
                    (2, bubbles.as_str()),
                ];
                if segmented(ui, &mut current, &options, &style.1) {
                    a.full_transparent = current != 0;
                    a.bubbles = current == 2;
                }
                let d = &defaults().appearance;
                let mut look = (a.full_transparent, a.bubbles);
                if reset(ui, &mut look, &(d.full_transparent, d.bubbles)) {
                    (a.full_transparent, a.bubbles) = look;
                }
            });
            switch(
                ui,
                &mut a.always_on_top,
                defaults().appearance.always_on_top,
                &on_top.0,
                &on_top.1,
            );
            switch(
                ui,
                &mut a.hide_from_capture,
                defaults().appearance.hide_from_capture,
                &hide.0,
                &hide.1,
            );
            // Kepekatan latar hanya berarti di mode panel; kepekatan gelembung di mode gelembung.
            if !a.full_transparent && !a.bubbles {
                slider(
                    ui,
                    &opacity.0,
                    &opacity.1,
                    &mut a.opacity,
                    defaults().appearance.opacity,
                    0.0..=1.0,
                );
            }
            if a.bubbles {
                slider(
                    ui,
                    &bubble_opacity.0,
                    &bubble_opacity.1,
                    &mut a.bubble_opacity,
                    defaults().appearance.bubble_opacity,
                    0.0..=1.0,
                );
            }
            // Bayangan/garis tepi hanya dipakai pada gaya tanpa latar.
            if a.full_transparent && !a.bubbles {
                setting(ui, &effect.0, &effect.1, |ui| {
                    let options = [("shadow", shadow.as_str()), ("outline", outline.as_str())];
                    let mut chosen = if a.text_effect == "outline" {
                        "outline"
                    } else {
                        "shadow"
                    };
                    if segmented(ui, &mut chosen, &options, &effect.1) {
                        a.text_effect = chosen.into();
                    }
                });
                slider(
                    ui,
                    &effect_size.0,
                    &effect_size.1,
                    &mut a.effect_size,
                    defaults().appearance.effect_size,
                    0.0..=4.0,
                );
            }
            slider(
                ui,
                &text_opacity.0,
                &text_opacity.1,
                &mut a.text_opacity,
                defaults().appearance.text_opacity,
                0.2..=1.0,
            );
            slider(
                ui,
                &taskbar.0,
                &taskbar.1,
                &mut a.taskbar_margin,
                defaults().appearance.taskbar_margin,
                0.0..=200.0,
            );
            number(
                ui,
                &disappear.0,
                &disappear.1,
                &mut a.disappear_seconds,
                defaults().appearance.disappear_seconds,
                0..=600,
            );
            if self.cfg.viewer_counts {
                switch(
                    ui,
                    &mut a.popout_viewers,
                    defaults().appearance.popout_viewers,
                    &viewers.0,
                    &viewers.1,
                );
            }
            self.visibility(ui, &["popout"]);
            ui.horizontal_wrapped(|ui| {
                let open = self.cfg.popout_open;
                let key = if open { "dock" } else { "popout" };
                if primary_button(ui, self.t(key), self.t("tip_popout")) {
                    self.cfg.popout_open = !open;
                }
                if button(ui, self.t("reset_window"), self.t("tip_reset_window")) {
                    self.cfg.popout_rect = None;
                    self.cfg.popout_open = false;
                    self.popout_start = None;
                }
            });
        });
    }

    fn phone_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("phone_access"), |ui| {
            let (label, tip) = (self.tr("lan"), self.tr("tip_lan"));
            switch(
                ui,
                &mut self.cfg.server.lan,
                defaults().server.lan,
                &label,
                &tip,
            );
            hint(ui, self.t("phone_help"));
            if !(self.cfg.server.lan && self.cfg.server.enabled) {
                if !self.cfg.server.enabled {
                    ui.colored_label(ui.visuals().error_fg_color, self.t("needs_server"));
                }
                return;
            }
            let Some(ip) = crate::server::lan_ip() else {
                hint(ui, self.t("no_network"));
                return;
            };
            let url = self.server_url(&ip.to_string(), "phone");
            qr(ui, &url, self.t("tip_qr"));
            hint(ui, &url);
            ui.horizontal_wrapped(|ui| {
                let (label, tip) = (self.t("copy_phone"), self.t("tip_copy_phone"));
                copy_button(ui, true, label, tip, &url);
                if button(ui, self.t("new_keys"), self.t("tip_new_keys")) {
                    self.new_keys();
                }
            });
        });
    }

    /// Kunci baru langsung berlaku supaya alamat lama segera mati.
    fn new_keys(&mut self) {
        let token = config::random_token();
        self.hub.update_config(|s| s.server.token = token.clone());
        self.cfg.server.token = token;
        self.dirty_since = Some(std::time::Instant::now());
        self.apply();
    }

    fn log_page(&mut self, ui: &mut Ui) {
        let lines: Vec<String> = self.hub.store().log.iter().cloned().collect();
        ui.horizontal(|ui| {
            let (label, tip) = (self.t("copy_log"), self.t("tip_copy_log"));
            copy_button(ui, true, label, tip, &lines.join("\n"));
            if button(ui, self.t("clear"), self.t("tip_clear")) {
                self.hub.store().log.clear();
            }
        });
        hint(ui, self.t("log_help"));
        let height = ui.text_style_height(&egui::TextStyle::Small);
        egui::ScrollArea::vertical()
            .id_salt("log")
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show_rows(ui, height, lines.len(), |ui, range| {
                for line in &lines[range] {
                    ui.add(egui::Label::new(egui::RichText::new(line).small()).truncate())
                        .on_hover_text(line);
                }
            });
    }

    fn server_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("server"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [on, port] = ["server_on", "port"].map(l);
            switch(
                ui,
                &mut self.cfg.server.enabled,
                defaults().server.enabled,
                &on.0,
                &on.1,
            );
            if !self.cfg.server.enabled {
                return;
            }
            number(
                ui,
                &port.0,
                &port.1,
                &mut self.cfg.server.port,
                defaults().server.port,
                1024..=65535,
            );
            let url = self.server_url("127.0.0.1", "overlay");
            ui.horizontal_wrapped(|ui| {
                let (label, tip) = (self.t("copy_overlay"), self.t("tip_copy_overlay"));
                copy_button(ui, true, label, tip, &url);
                let (label, tip) = (self.t("copy_alert"), self.t("tip_copy_alert"));
                let alert = self.server_url("127.0.0.1", "alert");
                copy_button(ui, false, label, tip, &alert);
                if button(ui, self.t("new_keys"), self.t("tip_new_keys")) {
                    self.new_keys();
                }
            });
        });
    }

    fn obs_status(&self, ui: &mut Ui) {
        let (status, live, kbps) = {
            let s = self.hub.store();
            (s.obs_status.clone(), s.obs_live, s.obs_kbps)
        };
        let connection = match status {
            Status::Connected => self.tr("st_connected"),
            Status::Connecting => self.tr("st_connecting"),
            Status::Error(_) => self.tr("st_error"),
            Status::Off => self.tr("st_off"),
        };
        let values = [
            (self.tr("obs_connection"), connection),
            (
                self.tr("obs_live"),
                if live { "LIVE".into() } else { "-".into() },
            ),
            (
                "Bitrate".into(),
                kbps.map_or_else(|| "-".into(), |k| format!("{k} kbps")),
            ),
        ];
        ui.columns(3, |columns| {
            for (ui, (label, value)) in columns.iter_mut().zip(values) {
                card(ui, "", |ui| {
                    hint(ui, &label);
                    ui.label(egui::RichText::new(value).font(theme::bold(14.0)));
                });
            }
        });
    }

    fn obs_settings(&mut self, ui: &mut Ui) {
        self.obs_status(ui);
        card(ui, "OBS WebSocket", |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [on, host, port, password, reconnect, warnings, min, w_net, w_rate, w_drop] = [
                "obs_on",
                "obs_host",
                "port",
                "obs_password",
                "obs_reconnect",
                "obs_warnings",
                "obs_min",
                "warn_reconnect",
                "warn_bitrate",
                "warn_dropped",
            ]
            .map(l);
            let o = &mut self.cfg.obs;
            switch(ui, &mut o.enabled, defaults().obs.enabled, &on.0, &on.1);
            if !o.enabled {
                return;
            }
            field(ui, &host.0, &host.1, &mut o.host, false);
            if o.host != defaults().obs.host {
                setting(ui, "", "", |ui| {
                    reset(ui, &mut o.host, &defaults().obs.host);
                });
            }
            number(
                ui,
                &port.0,
                &port.1,
                &mut o.port,
                defaults().obs.port,
                1..=65535,
            );
            field(ui, &password.0, &password.1, &mut o.password, true);
            switch(
                ui,
                &mut o.reconnect_on_live,
                defaults().obs.reconnect_on_live,
                &reconnect.0,
                &reconnect.1,
            );
            switch(
                ui,
                &mut o.warnings,
                defaults().obs.warnings,
                &warnings.0,
                &warnings.1,
            );
            if !o.warnings {
                return;
            }
            sub(ui, |ui| {
                switch(
                    ui,
                    &mut o.warn_reconnect,
                    defaults().obs.warn_reconnect,
                    &w_net.0,
                    &w_net.1,
                );
                switch(
                    ui,
                    &mut o.warn_bitrate,
                    defaults().obs.warn_bitrate,
                    &w_rate.0,
                    &w_rate.1,
                );
                if o.warn_bitrate {
                    sub(ui, |ui| {
                        number(
                            ui,
                            &min.0,
                            &min.1,
                            &mut o.min_bitrate_kbps,
                            defaults().obs.min_bitrate_kbps,
                            0..=100_000,
                        );
                    });
                }
                switch(
                    ui,
                    &mut o.warn_dropped,
                    defaults().obs.warn_dropped,
                    &w_drop.0,
                    &w_drop.1,
                );
            });
        });
    }

    pub(super) fn settings_page(&mut self, ui: &mut Ui) {
        let items = [
            (SettingsTab::General, "set_general"),
            (SettingsTab::Appearance, "set_appearance"),
            (SettingsTab::Keys, "set_keys"),
            (SettingsTab::Log, "set_log"),
            (SettingsTab::Info, "set_info"),
        ];
        let mut current = self.settings_tab;
        let opened = current;
        self.with_nav(ui, &items, &mut current, |app, ui, tab| match tab {
            SettingsTab::General => page(ui, "general", |ui| app.general_settings(ui)),
            SettingsTab::Appearance => page(ui, "appearance", |ui| app.theme_settings(ui)),
            SettingsTab::Keys => page(ui, "keys", |ui| app.key_settings(ui)),
            SettingsTab::Log => app.log_page(ui),
            SettingsTab::Info => page(ui, "info", |ui| app.info_settings(ui)),
        });
        if current != opened {
            self.settings_tab = current;
        }
    }

    fn theme_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("colors"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [primary, secondary, tertiary, background, surface, text] = [
                "c_primary",
                "c_secondary",
                "c_tertiary",
                "c_background",
                "c_surface",
                "c_text",
            ]
            .map(l);
            let t = &mut self.cfg.theme;
            let d = &defaults().theme;
            for (label, value, default) in [
                (&background, &mut t.background, d.background),
                (&surface, &mut t.surface, d.surface),
                (&primary, &mut t.primary, d.primary),
                (&secondary, &mut t.secondary, d.secondary),
                (&tertiary, &mut t.tertiary, d.tertiary),
                (&text, &mut t.text, d.text),
            ] {
                color(ui, &label.0, &label.1, value, default);
            }
            if button(ui, self.t("reset_colors"), self.t("tip_reset_colors")) {
                self.cfg.theme = Theme::default();
            }
        });
        card(ui, &self.tr("font"), |ui| {
            let list = self
                .font_list
                .get_or_insert_with(|| theme::font_choices(&config::data_dir()));
            let mut options = vec![(String::new(), "Montserrat".to_string())];
            options.extend(list.iter().map(|p| file_option(p)));
            let tip = self.i18n.t(&self.cfg.language, "tip_font").to_string();
            let label = self.i18n.t(&self.cfg.language, "font").to_string();
            let search_font = self.i18n.t(&self.cfg.language, "search_font").to_string();
            setting(ui, &label, &tip, |ui| {
                reset(ui, &mut self.cfg.font, &defaults().font);
                search_combo(
                    ui,
                    "font",
                    &mut self.cfg.font,
                    &options,
                    Some(("jakarta", "Plus Jakarta Sans ✨")),
                    &search_font,
                    &tip,
                );
            });
            if self.font_failed {
                ui.colored_label(ui.visuals().error_fg_color, self.t("font_failed"));
            }
            hint(ui, self.t("font_help"));
        });
    }

    fn key_row(
        &mut self,
        ui: &mut Ui,
        label: &str,
        tip: &str,
        target: KeyTarget,
        problem: Option<String>,
    ) {
        let text = if self.recording == Some(target) {
            self.tr("press_key")
        } else {
            match target {
                KeyTarget::Search => self.cfg.search_key.clone(),
                KeyTarget::Popout => self.cfg.popout_key.clone(),
                KeyTarget::Lock => self.cfg.lock_hotkey.clone(),
            }
        };
        let danger = ui.visuals().error_fg_color;
        let fill = if problem.is_some() {
            danger.gamma_multiply(0.18)
        } else {
            egui::Color32::TRANSPARENT
        };
        egui::Frame::new()
            .fill(fill)
            .stroke(egui::Stroke::new(
                1.0,
                if problem.is_some() {
                    danger
                } else {
                    egui::Color32::TRANSPARENT
                },
            ))
            .corner_radius(8)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                setting(ui, label, tip, |ui| {
                    let button = egui::Button::new(text)
                        .selected(self.recording == Some(target))
                        .min_size(egui::vec2(140.0, 28.0));
                    if ui.add(button).on_hover_text(tip).clicked() {
                        self.recording = Some(target);
                    }
                    let d = defaults();
                    let (value, default) = match target {
                        KeyTarget::Search => (&mut self.cfg.search_key, &d.search_key),
                        KeyTarget::Popout => (&mut self.cfg.popout_key, &d.popout_key),
                        KeyTarget::Lock => (&mut self.cfg.lock_hotkey, &d.lock_hotkey),
                    };
                    reset(ui, value, default);
                });
                if let Some(problem) = problem {
                    ui.colored_label(danger, problem);
                }
            });
    }

    fn key_settings(&mut self, ui: &mut Ui) {
        card(ui, &self.tr("set_keys"), |ui| {
            let l = |k: &str| (self.tr(k), self.tr(&format!("tip_{k}")));
            let [search, popout, lock, enable] =
                ["search_key", "popout_key", "lock_key", "enable_hotkey"].map(l);
            let lock_text = self.cfg.lock_hotkey.clone();
            let lock_failed = self.cfg.lock_hotkey_enabled && !self.hotkey_works(&lock_text);
            let (s, p) = (self.cfg.search_key.clone(), self.cfg.popout_key.clone());
            let conflict = self.tr("key_conflict");
            let search_problem = (s == p || s == lock_text).then(|| conflict.clone());
            let popout_problem = (p == s || p == lock_text).then(|| conflict.clone());
            let lock_problem = if lock_failed {
                Some(self.tr("hotkey_failed"))
            } else {
                (lock_text == s || lock_text == p).then_some(conflict)
            };
            if self.cfg.search_enabled {
                self.key_row(ui, &search.0, &search.1, KeyTarget::Search, search_problem);
            }
            self.key_row(ui, &popout.0, &popout.1, KeyTarget::Popout, popout_problem);
            switch(
                ui,
                &mut self.cfg.lock_hotkey_enabled,
                defaults().lock_hotkey_enabled,
                &enable.0,
                &enable.1,
            );
            if self.cfg.lock_hotkey_enabled {
                sub(ui, |ui| {
                    self.key_row(ui, &lock.0, &lock.1, KeyTarget::Lock, lock_problem);
                });
            }
            hint(ui, self.t("key_help"));
        });
    }
}

/// "#rrggbb" ke komponen warna; teks rusak menjadi putih.
fn hex_color(text: &str) -> [u8; 3] {
    let parsed = u32::from_str_radix(text.trim_start_matches('#'), 16)
        .ok()
        .filter(|_| text.len() == 7);
    parsed.map_or([255; 3], |v| {
        let [_, r, g, b] = v.to_be_bytes();
        [r, g, b]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_colors_are_parsed() {
        assert_eq!(hex_color("#9142ff"), [145, 66, 255]);
        assert_eq!(hex_color("merah"), [255; 3]);
        assert_eq!(hex_color("#fff"), [255; 3]);
        assert_eq!(to_hex([145, 66, 255]), "#9142ff");
        let link = mail_link(false, BUG_EMAIL, "a b\n");
        assert_eq!(
            link,
            "mailto:henosis.app%2Bbugreport@gmail.com?body=a%20b%0A"
        );
        assert!(mail_link(true, FEEDBACK_EMAIL, "").contains("to=henosis.app%2Bfeedback@"));
        assert_eq!(reset_clock().len(), 5);
    }

    #[test]
    fn broken_css_is_rejected() {
        let dir = std::env::temp_dir().join(format!("henosis-css-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.css");
        std::fs::write(&big, vec![b'a'; 200_001]).unwrap();
        assert_eq!(import_css(&big, &dir.join("x.css")), Err("css_too_big"));
        assert_eq!(
            import_css(&dir.join("none.css"), &dir.join("x.css")),
            Err("css_unreadable")
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}
