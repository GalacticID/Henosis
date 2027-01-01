//! Jendela utama (panel kontrol), jendela pop-out chat, tombol pintas, dan posisi jendela.
mod chat;
mod fuzzy;
mod images;
mod preview;
mod search;
mod settings;
mod theme;
mod widgets;

use crate::config::{self, Animation, Settings, Theme};
use crate::hub::Hub;
use crate::i18n::I18n;
use crate::model::{Kind, Message, Platform};
use crate::supervisor::Command;
use eframe::egui::{self, Color32, ViewportCommand, ViewportId, WindowLevel};
use global_hotkey::{hotkey::HotKey, GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::Icon;
use tokio::sync::mpsc::UnboundedSender;

const TITLE_HEIGHT: f32 = 32.0;
const SIDEBAR_WIDTH: f32 = 48.0;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Live,
    Settings,
}

/// Tab di dalam halaman LiveChat.
#[derive(Clone, Copy, PartialEq)]
enum LiveTab {
    Chat,
    Account,
    Look,
    Filter,
    Gifts,
    Overlay,
    Popout,
    Obs,
    Phone,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    All,
    Gift,
    Bot,
}

#[derive(Clone, Copy, PartialEq)]
enum SettingsTab {
    General,
    Appearance,
    Keys,
    Log,
    Info,
}

#[derive(Clone, Copy, PartialEq)]
enum KeyTarget {
    Search,
    Popout,
    Lock,
}

#[derive(Clone, Copy)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

pub struct App {
    hub: Arc<Hub>,
    commands: UnboundedSender<Command>,
    i18n: I18n,
    /// Salinan pengaturan untuk frame ini.
    cfg: Settings,
    page: Page,
    live_tab: LiveTab,
    tab: Tab,
    settings_tab: SettingsTab,
    logo: egui::TextureHandle,
    search_open: bool,
    search_focus: bool,
    search: String,
    locked: bool,
    hotkeys: Option<GlobalHotKeyManager>,
    hotkey: Option<HotKey>,
    hotkey_text: String,
    unlock: Arc<AtomicBool>,
    /// Posisi/ukuran pop-out saat dibuka; dibiarkan tetap selama jendelanya ada.
    popout_start: Option<Option<[f32; 4]>>,
    /// Tombol pintas yang sedang direkam.
    recording: Option<KeyTarget>,
    applied_style: Option<(Theme, Animation)>,
    applied_font: Option<String>,
    font_failed: bool,
    font_list: Option<Vec<PathBuf>>,
    dirty_since: Option<Instant>,
    icons: chat::Icons,
    /// Isi kotak cari pengaturan.
    settings_query: String,
    tiktok_advanced: bool,
    /// Editor yang terbuka untuk overlay alert, bukan overlay chat.
    editing_alert: bool,
    images: images::Images,
    /// Perubahan pengaturan yang belum disimpan.
    draft: Option<Settings>,
    /// Pengaturan saat draft dibuat, untuk tahu apa yang diubah pengguna.
    draft_base: Settings,
    /// Waktu terakhir pengguna mencoba pindah halaman tanpa menyimpan.
    nagged: Option<Instant>,
    /// Platform terblokir yang sudah diberitahukan.
    announced: std::collections::HashSet<Platform>,
    kick_advanced: bool,
    youtube_advanced: bool,
    /// Hasil uji apakah hotkey yang belum disimpan bisa didaftarkan.
    hotkey_test: Option<(String, bool)>,
    /// Sisa percobaan mengatur jendela pop-out (Windows).
    popout_style_tries: u32,
    /// Pilihan "tidak direkam" yang sudah diterapkan.
    hidden_from_capture: bool,
    /// Editor overlay sedang terbuka.
    overlay_editor: bool,
    /// Hasil unduh/unggah terakhir, ditampilkan di bawah tombolnya.
    file_notice: String,
    /// Hasil ekspor/impor terakhir.
    data_notice: String,
    confirm_wipe: bool,
    /// Pengguna memilih "Hapus data": hapus saat keluar, jangan simpan lagi.
    wipe_on_exit: bool,
    show_changelog: bool,
    footer_height: f32,
    theme_thumbs: std::collections::HashMap<&'static str, egui::TextureHandle>,
    /// Sedang menggambar jendela pop-out.
    in_popout: bool,
}

pub fn run(
    hub: Arc<Hub>,
    commands: UnboundedSender<Command>,
    runtime: tokio::runtime::Handle,
) -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Henosis")
            .with_app_id("henosis")
            .with_inner_size([920.0, 620.0])
            .with_min_inner_size([760.0, 480.0])
            .with_decorations(false)
            .with_icon(window_icon())
            .with_transparent(true),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        "Henosis",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, hub, commands, runtime)))),
    )
}

const LOGO: &[u8] = include_bytes!("../../assets/logo.png");

fn logo_rgba() -> image::RgbaImage {
    image::load_from_memory(LOGO)
        .map(|i| i.to_rgba8())
        .unwrap_or_else(|_| image::RgbaImage::new(1, 1))
}

fn logo_image(size: u32) -> egui::ColorImage {
    // Diperkecil dulu dengan filter bagus supaya garis tipis logo tidak pecah.
    let img = image::imageops::resize(
        &logo_rgba(),
        size,
        size,
        image::imageops::FilterType::Lanczos3,
    );
    egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], img.as_raw())
}

fn window_icon() -> Arc<egui::IconData> {
    let img = logo_rgba();
    let (width, height) = img.dimensions();
    Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// "Ctrl+Shift+F" menjadi pintasan egui.
fn parse_shortcut(text: &str) -> Option<egui::KeyboardShortcut> {
    let mut modifiers = egui::Modifiers::NONE;
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= egui::Modifiers::COMMAND,
            "shift" => modifiers |= egui::Modifiers::SHIFT,
            "alt" => modifiers |= egui::Modifiers::ALT,
            _ => {
                key = Some(
                    egui::Key::from_name(part)
                        .or_else(|| egui::Key::from_name(&part.to_ascii_uppercase()))?,
                )
            }
        }
    }
    Some(egui::KeyboardShortcut::new(modifiers, key?))
}

fn shortcut_text(modifiers: egui::Modifiers, key: egui::Key) -> String {
    let mut parts = Vec::new();
    if modifiers.ctrl || modifiers.command {
        parts.push("Ctrl");
    }
    if modifiers.shift {
        parts.push("Shift");
    }
    if modifiers.alt {
        parts.push("Alt");
    }
    parts.push(key.name());
    parts.join("+")
}

/// Hotkey global wajib punya modifier supaya tombol biasa tidak direbut dari game.
fn global_key(text: &str) -> Option<HotKey> {
    text.parse::<HotKey>().ok().filter(|k| !k.mods.is_empty())
}

/// Posisi jendela saat ditempel. `origin` = sudut kiri atas monitor tempat jendela berada.
fn snap_position(window: egui::Rect, monitor: egui::Vec2, edge: Edge, taskbar: f32) -> egui::Pos2 {
    let center = window.center();
    let origin = egui::pos2(
        (center.x / monitor.x).floor() * monitor.x,
        (center.y / monitor.y).floor() * monitor.y,
    );
    let max = egui::pos2(
        origin.x + monitor.x - window.width(),
        origin.y + monitor.y - taskbar - window.height(),
    );
    let x = window.min.x.clamp(origin.x, max.x.max(origin.x));
    let y = window.min.y.clamp(origin.y, max.y.max(origin.y));
    match edge {
        Edge::Left => egui::pos2(origin.x, y),
        Edge::Right => egui::pos2(max.x, y),
        Edge::Top => egui::pos2(x, origin.y),
        Edge::Bottom => egui::pos2(x, max.y),
    }
}

fn popout_id() -> ViewportId {
    ViewportId::from_hash_of("henosis-popout")
}

fn corner_radius(ctx: &egui::Context) -> f32 {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        0.0
    } else {
        10.0
    }
}

impl App {
    fn new(
        cc: &eframe::CreationContext,
        hub: Arc<Hub>,
        commands: UnboundedSender<Command>,
        runtime: tokio::runtime::Handle,
    ) -> Self {
        let ctx = cc.egui_ctx.clone();
        // Gabungkan banyak pesan menjadi paling banyak ~10 gambar ulang per detik.
        hub.set_waker(move || ctx.request_repaint_after(Duration::from_millis(100)));

        let unlock = Arc::new(AtomicBool::new(false));
        let (flag, ctx) = (unlock.clone(), cc.egui_ctx.clone());
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                flag.store(true, Ordering::SeqCst);
                ctx.request_repaint();
            }
        }));

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        let mut lang_dirs = vec![config::data_dir().join("lang")];
        lang_dirs.extend(exe_dir.map(|d| d.join("lang")));
        let cfg = hub.config();
        let mut app = Self {
            icons: chat::Icons::load(&cc.egui_ctx, &config::data_dir().join("logos")),
            settings_query: String::new(),
            tiktok_advanced: false,
            editing_alert: false,
            in_popout: false,
            images: images::Images::new(runtime),
            draft: None,
            draft_base: cfg.clone(),
            nagged: None,
            announced: Default::default(),
            kick_advanced: false,
            youtube_advanced: false,
            hotkey_test: None,
            popout_style_tries: 0,
            hidden_from_capture: false,
            overlay_editor: false,
            file_notice: String::new(),
            data_notice: String::new(),
            confirm_wipe: false,
            wipe_on_exit: false,
            show_changelog: false,
            footer_height: 28.0,
            theme_thumbs: std::collections::HashMap::new(),
            i18n: I18n::load(&lang_dirs),
            hub,
            commands,
            cfg,
            page: Page::Live,
            live_tab: LiveTab::Chat,
            tab: Tab::All,
            settings_tab: SettingsTab::General,
            logo: cc
                .egui_ctx
                .load_texture("logo", logo_image(32), egui::TextureOptions::LINEAR),
            search_open: false,
            search_focus: false,
            search: String::new(),
            locked: false,
            hotkeys: GlobalHotKeyManager::new().ok(),
            hotkey: None,
            hotkey_text: String::new(),
            unlock,
            popout_start: None,
            recording: None,
            applied_style: None,
            applied_font: None,
            font_failed: false,
            font_list: None,
            dirty_since: None,
        };
        theme::fallback_fonts(&cc.egui_ctx);
        app.sync_style(&cc.egui_ctx);
        app.register_hotkey();
        app
    }

    fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.i18n.t(&self.cfg.language, key)
    }

    fn tr(&self, key: &str) -> String {
        self.i18n.t(&self.cfg.language, key).to_string()
    }

    /// Terapkan warna, animasi, dan font hanya saat berubah.
    fn sync_style(&mut self, ctx: &egui::Context) {
        let wanted = (self.cfg.theme.clone(), self.cfg.animation.clone());
        if self.applied_style.as_ref() != Some(&wanted) {
            theme::apply(ctx, &wanted.0, &wanted.1);
            self.applied_style = Some(wanted);
        }
        let fonts = format!(
            "{}\n{}\n{}",
            self.cfg.font,
            self.cfg.appearance.chat_font,
            self.hub.store().asset_rev
        );
        if self.applied_font.as_ref() != Some(&fonts) {
            self.font_failed = !theme::fonts(ctx, &self.cfg.font, &self.cfg.appearance.chat_font);
            self.icons.forget();
            self.applied_font = Some(fonts);
        }
    }

    fn register_hotkey(&mut self) {
        let saved = self.hub.config();
        let wanted = if saved.lock_hotkey_enabled {
            saved.lock_hotkey
        } else {
            String::new()
        };
        if wanted == self.hotkey_text {
            return;
        }
        let Some(manager) = &self.hotkeys else { return };
        if let Some(old) = self.hotkey.take() {
            let _ = manager.unregister(old);
        }
        if let Some(key) = global_key(&wanted) {
            if manager.register(key).is_ok() {
                self.hotkey = Some(key);
            }
        }
        self.hotkey_text = wanted;
    }

    /// Apakah kombinasi ini bisa dipakai (tidak direbut aplikasi lain).
    fn hotkey_works(&mut self, text: &str) -> bool {
        if text == self.hotkey_text {
            return self.hotkey.is_some();
        }
        if let Some((tested, ok)) = &self.hotkey_test {
            if tested == text {
                return *ok;
            }
        }
        let ok = match (&self.hotkeys, global_key(text)) {
            (Some(manager), Some(key)) => {
                let ok = manager.register(key).is_ok();
                if ok {
                    let _ = manager.unregister(key);
                }
                ok
            }
            _ => false,
        };
        self.hotkey_test = Some((text.to_string(), ok));
        ok
    }

    fn dirty(&self) -> bool {
        self.draft.is_some()
    }

    /// `true` jika boleh pindah halaman; kalau tidak, bilah simpan berkedip.
    fn can_leave(&mut self) -> bool {
        if self.dirty() {
            self.nagged = Some(Instant::now());
        }
        !self.dirty()
    }

    fn discard_draft(&mut self) {
        self.draft = None;
    }

    fn save_draft(&mut self) {
        let Some(draft) = self.draft.take() else {
            return;
        };
        let overlay_edited = draft.overlay != self.draft_base.overlay;
        let alert_edited = draft.alert != self.draft_base.alert;
        self.hub.update_config(|s| {
            let mut next = draft.clone();
            keep_runtime(s, &mut next);
            // Editor browser boleh mengubah overlay selama draft terbuka.
            if !overlay_edited {
                next.overlay = s.overlay.clone();
            }
            if !alert_edited {
                next.alert = s.alert.clone();
            }
            *s = next;
        });
        self.cfg = self.hub.config();
        self.hub.retag();
        self.apply();
        self.hub.log("Pengaturan disimpan");
        self.save_now();
    }

    fn reset_draft(&mut self) {
        self.draft = None;
        self.recording = None;
        self.cfg = self.hub.config();
    }

    /// Bilah "belum disimpan" seperti di Discord.
    fn save_bar(&mut self, ui: &egui::Ui, area: egui::Rect) {
        if !self.dirty() {
            return;
        }
        let flash = self
            .nagged
            .is_some_and(|t| t.elapsed() < Duration::from_millis(1200));
        if flash {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        let width = (area.width() - 32.0).min(560.0);
        // Bergetar sebentar saat pengguna mencoba pindah tanpa menyimpan.
        let shake = self
            .nagged
            .map(|t| t.elapsed().as_secs_f32())
            .filter(|t| self.cfg.animation.app && *t < 0.4)
            .map_or(0.0, |t| {
                ui.ctx().request_repaint();
                (t * 60.0).sin() * 10.0 * (1.0 - t / 0.4)
            });
        let pos = egui::pos2(area.center().x - width / 2.0 + shake, area.max.y - 62.0);
        egui::Area::new(egui::Id::unique("savebar"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                let border = if flash {
                    ui.visuals().error_fg_color
                } else {
                    theme::accent(ui)
                };
                egui::Frame::new()
                    .fill(theme::surface(ui))
                    .stroke(egui::Stroke::new(if flash { 2.0 } else { 1.0 }, border))
                    .corner_radius(12)
                    .inner_margin(10)
                    .shadow(egui::Shadow {
                        offset: [0, 6],
                        blur: 20,
                        spread: 0,
                        color: Color32::from_black_alpha(160),
                    })
                    .show(ui, |ui| {
                        ui.set_width(width - 22.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(self.t("unsaved")).font(theme::bold(13.0)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if theme::primary_button(ui, self.t("save"), self.t("tip_save"))
                                    {
                                        self.save_draft();
                                    }
                                    if theme::button(ui, self.t("reset"), self.t("tip_reset")) {
                                        self.reset_draft();
                                    }
                                },
                            );
                        });
                    });
            });
    }

    /// Kartu kecil saat platform tersambung atau gagal.
    fn connection_notices(&self, ui: &egui::Ui, area: egui::Rect) {
        const SHOWN_MS: u64 = 5000;
        if !self.cfg.notify_connections {
            return;
        }
        let now = crate::hub::now_ms();
        let notices: Vec<_> = self
            .hub
            .store()
            .notices
            .iter()
            .filter(|n| now.saturating_sub(n.time_ms) < SHOWN_MS)
            .cloned()
            .collect();
        if notices.is_empty() {
            return;
        }
        ui.ctx().request_repaint_after(Duration::from_millis(400));
        egui::Area::new(egui::Id::unique("notices"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, area.min.y + 8.0])
            .show(ui.ctx(), |ui| {
                for n in &notices {
                    let (color, key) = if n.ok {
                        (Color32::from_rgb(70, 210, 110), "notice_ok")
                    } else {
                        (ui.visuals().error_fg_color, "notice_fail")
                    };
                    egui::Frame::new()
                        .fill(theme::surface(ui))
                        .stroke(egui::Stroke::new(1.0, color))
                        .corner_radius(10)
                        .inner_margin(10)
                        .show(ui, |ui| {
                            ui.set_width(260.0);
                            ui.horizontal(|ui| {
                                self.icons.look(&self.cfg.appearance);
                                self.icons.platform(ui, n.platform, 20.0);
                                let title = format!("{} {}", n.platform.name(), self.t(key));
                                let title = egui::RichText::new(title)
                                    .font(theme::bold(13.0))
                                    .color(color);
                                // Tanpa rincian, judul harus sejajar tengah dengan logo.
                                if n.detail.is_empty() {
                                    ui.label(title);
                                    return;
                                }
                                ui.vertical(|ui| {
                                    ui.label(title);
                                    if !n.detail.is_empty() {
                                        ui.add(
                                            egui::Label::new(
                                                egui::RichText::new(&n.detail).small(),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(&n.detail);
                                    }
                                });
                            });
                        });
                }
            });
    }

    /// Hilangkan bingkai, bayangan, dan efek latar Windows pada pop-out; atur rekaman layar.
    fn style_popout(&mut self) {
        let hide = self.cfg.appearance.hide_from_capture;
        if hide != self.hidden_from_capture {
            self.popout_style_tries = 60;
            self.hidden_from_capture = hide;
        }
        // Gaya bingkai dicek tiap gambar ulang: Windows bisa memasangnya lagi (efek kaca).
        #[cfg(windows)]
        let restyled = windows_strip_frame("Henosis Chat");
        #[cfg(not(windows))]
        let restyled = false;
        if restyled {
            self.popout_style_tries = self.popout_style_tries.max(1);
        }
        if self.popout_style_tries == 0 {
            return;
        }
        self.popout_style_tries -= 1;
        #[cfg(windows)]
        if let Some(capture_ok) = windows_popout_style("Henosis Chat", hide) {
            self.popout_style_tries = 0;
            if hide && !capture_ok {
                let text = self.tr("capture_failed");
                self.hub.push(Message::system(text));
            }
        }
    }

    fn set_locked(&mut self, ctx: &egui::Context, locked: bool) {
        // Tanpa hotkey terdaftar atau tanpa pop-out, jendela tidak bisa dibuka lagi.
        if locked && (self.hotkey.is_none() || !self.cfg.popout_open) {
            return;
        }
        self.locked = locked;
        self.hub.log(if locked {
            "Pop-out dikunci"
        } else {
            "Kunci pop-out dibuka"
        });
        ctx.request_repaint();
    }

    fn save_now(&mut self) {
        self.dirty_since = None;
        if let Err(e) = config::save(&config::data_dir(), &self.hub.config()) {
            let text = format!("{}: {e}", self.t("save_failed"));
            self.hub.push(Message::system(text));
        }
    }

    /// Simpan perubahan satu frame: ke draft (halaman pengaturan) atau langsung.
    fn commit(&mut self, editing: bool, before: &Settings) {
        let cfg = self.cfg.clone();
        let mut without_window = before.clone();
        keep_runtime(&cfg, &mut without_window);
        let window_changed =
            before.popout_open != cfg.popout_open || before.popout_rect != cfg.popout_rect;
        if window_changed {
            self.hub.update_config(|s| keep_runtime(&cfg, s));
            self.dirty_since = Some(Instant::now());
        }
        if without_window == cfg {
            return;
        }
        if let Some(draft) = &mut self.draft {
            *draft = cfg;
        } else if editing {
            self.draft_base = self.hub.config();
            self.draft = Some(cfg);
        } else {
            self.hub.update_config(|s| {
                *s = Settings {
                    overlay: s.overlay.clone(),
                    alert: s.alert.clone(),
                    ..cfg
                }
            });
            self.dirty_since = Some(Instant::now());
        }
        // Kembali persis seperti semula: tidak ada yang perlu disimpan.
        if let Some(draft) = &self.draft {
            let mut saved = self.hub.config();
            keep_runtime(draft, &mut saved);
            saved.sanitize();
            if saved == *draft {
                self.draft = None;
            }
        }
    }

    pub(super) fn apply(&self) {
        let _ = self.commands.send(Command::Apply);
    }

    fn snap(&self, ctx: &egui::Context, edge: Edge) {
        let (outer, monitor) = ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size));
        if let (Some(outer), Some(monitor)) = (outer, monitor) {
            let position = snap_position(outer, monitor, edge, self.cfg.appearance.taskbar_margin);
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(position));
        }
    }

    /// Pesan sistem sekali untuk tiap platform yang ternyata tidak terjangkau.
    fn announce_blocked(&mut self) {
        let fresh: Vec<(Platform, String)> = self
            .hub
            .store()
            .blocked
            .iter()
            .filter(|(p, _)| !self.announced.contains(p))
            .map(|(p, c)| (*p, c.clone()))
            .collect();
        for (p, country) in fresh {
            self.announced.insert(p);
            let text = self.tr("blocked_in").replace("{country}", &country);
            let text = format!("{}: {text}", p.name());
            self.hub
                .push(Message::new(Platform::System, "Henosis", text));
        }
    }

    /// Contoh chat dan gift untuk mencoba tampilan tanpa sedang live.
    fn samples(&self) {
        let mut a = Message::new(Platform::Youtube, "Sari", "Halo semua, baru gabung 👋");
        a.roles.member = true;
        let mut b = Message::new(Platform::Twitch, "budi_mod", "Ingat baca aturan chat ya");
        b.roles.moderator = true;
        let mut c = Message::new(
            Platform::Tiktok,
            "Rina Official",
            "Spill settingan shadernya dong, keren banget airnya",
        );
        c.roles.verified = true;
        for m in [
            a,
            b,
            c,
            Message::new(Platform::Kick, "agus", "gas terus bang"),
            Message::new(
                Platform::Youtube,
                "Yuki",
                "こんにちは 안녕 你好 Привет مرحبا",
            ),
            Message::new(Platform::Twitch, "Nightbot", "Jangan lupa follow!"),
            {
                let mut g = Message::gift(Platform::Tiktok, "Dewi", "", "5").with_note("Rose x5");
                g.coins = true;
                g
            },
            Message::gift(
                Platform::Youtube,
                "Andi",
                "Semangat streamnya!",
                "IDR 50,000",
            ),
            Message::gift(Platform::Saweria, "Tono", "Buat beli kopi", "Rp25.000"),
        ] {
            self.hub.push(m);
        }
    }

    fn title_bar(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let drag = ui.interact(
            rect,
            egui::Id::unique("title"),
            egui::Sense::click_and_drag(),
        );
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }
        let logo = egui::Rect::from_center_size(
            egui::pos2(rect.min.x + SIDEBAR_WIDTH / 2.0, rect.center().y),
            egui::vec2(18.0, 18.0),
        );
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(self.logo.id(), logo, uv, Color32::WHITE);
        ui.painter().text(
            egui::pos2(rect.min.x + SIDEBAR_WIDTH, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Henosis",
            theme::bold(13.0),
            ui.visuals().text_color(),
        );
        let buttons = egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center));
        ui.scope_builder(buttons, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let size = egui::vec2(40.0, TITLE_HEIGHT);
            if theme::icon_button(ui, Icon::Close, false, size, self.t("tip_quit")).clicked() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if theme::icon_button(ui, Icon::Maximize, false, size, self.t("tip_maximize")).clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
            }
            if theme::icon_button(ui, Icon::Minimize, false, size, self.t("tip_minimize")).clicked()
            {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        });
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(theme::SPACE);
        for (page, icon, key) in [
            (Page::Live, Icon::Chat, "tab_chat"),
            (Page::Settings, Icon::Gear, "tab_settings"),
        ] {
            let active = self.page == page;
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                let response =
                    theme::icon_button(ui, icon, active, egui::vec2(36.0, 36.0), self.t(key));
                if active {
                    let r = response.rect;
                    let mark = egui::Rect::from_min_max(
                        egui::pos2(r.min.x - 6.0, r.min.y + 6.0),
                        egui::pos2(r.min.x - 3.0, r.max.y - 6.0),
                    );
                    ui.painter().rect_filled(mark, 1.0, theme::accent(ui));
                }
                if response.clicked() && self.page != page && self.can_leave() {
                    self.page = page;
                }
            });
        }
    }

    /// Jendela tanpa bingkai tetap bisa diubah ukurannya dari tepi.
    fn resize_edges(&self, ui: &mut egui::Ui) {
        use egui::{CursorIcon as C, ResizeDirection as D};
        let ctx = ui.ctx();
        if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
            return;
        }
        let Some(p) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        let r = ui.max_rect();
        let (w, e, n, s) = (
            p.x < r.min.x + 5.0,
            p.x > r.max.x - 5.0,
            p.y < r.min.y + 4.0,
            p.y > r.max.y - 5.0,
        );
        let hit = match (w, e, n, s) {
            (true, _, true, _) => Some((D::NorthWest, C::ResizeNorthWest)),
            (_, true, true, _) => Some((D::NorthEast, C::ResizeNorthEast)),
            (true, _, _, true) => Some((D::SouthWest, C::ResizeSouthWest)),
            (_, true, _, true) => Some((D::SouthEast, C::ResizeSouthEast)),
            (true, ..) => Some((D::West, C::ResizeWest)),
            (_, true, ..) => Some((D::East, C::ResizeEast)),
            (_, _, true, _) => Some((D::North, C::ResizeNorth)),
            (_, _, _, true) => Some((D::South, C::ResizeSouth)),
            _ => None,
        };
        if let Some((direction, cursor)) = hit {
            ctx.set_cursor_icon(cursor);
            if ctx.input(|i| i.pointer.primary_pressed()) {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
            }
        }
    }

    fn toggle_search(&mut self) {
        self.search_open = !self.search_open;
        self.search_focus = self.search_open;
        if !self.search_open {
            self.search.clear();
        }
    }

    /// Rekam tombol pintas baru atau jalankan pintasan dalam aplikasi.
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if let Some(target) = self.recording {
            let pressed = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } if !is_modifier(*key) => Some((*key, *modifiers)),
                    _ => None,
                })
            });
            let Some((key, modifiers)) = pressed else {
                return;
            };
            if key != egui::Key::Escape {
                let text = shortcut_text(modifiers, key);
                match target {
                    KeyTarget::Search => self.cfg.search_key = text,
                    KeyTarget::Popout => self.cfg.popout_key = text,
                    // Ditolak bila tanpa modifier atau tombolnya tidak didukung.
                    KeyTarget::Lock if global_key(&text).is_some() => self.cfg.lock_hotkey = text,
                    KeyTarget::Lock => return,
                }
            }
            self.recording = None;
            return;
        }
        if !self.cfg.livechat_enabled {
            return;
        }
        let pressed = |text: &str| {
            parse_shortcut(text).is_some_and(|s| ctx.input_mut(|i| i.consume_shortcut(&s)))
        };
        if self.cfg.search_enabled && pressed(&self.cfg.search_key) && self.can_leave() {
            (self.page, self.live_tab) = (Page::Live, LiveTab::Chat);
            self.toggle_search();
        }
        if pressed(&self.cfg.popout_key) {
            self.cfg.popout_open = !self.cfg.popout_open;
        }
    }

    fn matches_search(&self, m: &Message) -> bool {
        if self.search.is_empty() {
            return true;
        }
        let needle = self.search.to_lowercase();
        [&m.user, &m.note, &m.text]
            .into_iter()
            .map(String::as_str)
            .chain(m.price(&self.cfg.appearance.price_hidden))
            .any(|s| s.to_lowercase().contains(&needle))
    }

    /// Daftar sembunyi untuk jendela yang sedang digambar.
    fn hidden_here(&self) -> &[String] {
        if self.in_popout {
            &self.cfg.show.popout
        } else {
            &self.cfg.show.app
        }
    }

    fn visible_messages(&self) -> Vec<Arc<Message>> {
        let store = self.hub.store();
        let source = if self.tab == Tab::Gift {
            &store.gifts
        } else {
            &store.chat
        };
        source
            .iter()
            .filter(|m| match self.tab {
                Tab::Bot => m.bot,
                Tab::All => !(self.cfg.hide_bots_in_all && m.bot),
                Tab::Gift => m.kind == Kind::Gift,
            })
            .filter(|m| !self.cfg.is_hidden(m))
            // Tab Bot sengaja memperlihatkan bot walau disembunyikan di tempat lain.
            .filter(|m| self.tab == Tab::Bot || crate::config::shows(self.hidden_here(), m))
            .filter(|m| self.matches_search(m))
            .cloned()
            .collect()
    }

    fn popout(&mut self, ctx: &egui::Context) {
        if !(self.cfg.popout_open && self.cfg.livechat_enabled) {
            if self.popout_start.is_some() {
                self.hub.log("Pop-out ditutup");
            }
            self.popout_start = None;
            self.locked = false;
            return;
        }
        if self.popout_start.is_none() {
            self.hub.log("Pop-out dibuka");
            self.popout_style_tries = 60;
        }
        let start = *self.popout_start.get_or_insert(self.cfg.popout_rect);
        self.style_popout();
        let level = if self.locked || self.cfg.appearance.always_on_top {
            WindowLevel::AlwaysOnTop
        } else {
            WindowLevel::Normal
        };
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Henosis Chat")
            .with_inner_size(start.map_or([400.0, 620.0], |r| [r[2], r[3]]))
            .with_min_inner_size([300.0, 240.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_icon(window_icon())
            .with_window_level(level)
            .with_mouse_passthrough(self.locked);
        if let Some([x, y, ..]) = start {
            builder = builder.with_position([x, y]);
        }
        ctx.show_viewport_immediate(popout_id(), builder, |ui, _class| {
            let ctx = ui.ctx().clone();
            self.shortcuts(&ctx);
            let a = &self.cfg.appearance;
            let clear = a.full_transparent;
            let opacity = if clear { 0.0 } else { a.opacity };
            let bg = theme::rgb(self.cfg.theme.background);
            // Alpha minimal 1 saat tidak dikunci supaya Windows masih menerima klik.
            let alpha = ((opacity * 255.0) as u8).max(u8::from(!self.locked));
            let full = ui.max_rect();
            ui.painter().rect_filled(
                full,
                corner_radius(&ctx),
                Color32::from_rgba_unmultiplied(bg.r(), bg.g(), bg.b(), alpha),
            );
            if !self.locked {
                self.resize_edges(ui);
            }
            let inner = full.shrink(8.0);
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.set_clip_rect(inner.expand(2.0));
                self.chat_view(ui, true);
            });
            click_effect(&ctx, self.cfg.animation.app);
            let (outer, content, maximized, minimized, close) = ctx.input(|i| {
                let v = i.viewport();
                (
                    v.outer_rect,
                    v.inner_rect,
                    v.maximized.unwrap_or(false),
                    v.minimized.unwrap_or(false),
                    v.close_requested(),
                )
            });
            if let (Some(outer), Some(content), false, false) =
                (outer, content, maximized, minimized)
            {
                self.cfg.popout_rect = Some([
                    outer.min.x.round(),
                    outer.min.y.round(),
                    content.width().round(),
                    content.height().round(),
                ]);
            }
            if close {
                self.cfg.popout_open = false;
            }
        });
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.unlock.swap(false, Ordering::SeqCst) {
            let locked = !self.locked;
            self.set_locked(ctx, locked);
        }
        if self
            .dirty_since
            .is_some_and(|t| t.elapsed() >= Duration::from_secs(1))
        {
            self.save_now();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        // Overlay bisa berubah dari editor browser, jadi ambil ulang tiap frame.
        let saved = self.hub.config();
        self.cfg = match &self.draft {
            Some(draft) => {
                let mut c = draft.clone();
                keep_runtime(&saved, &mut c);
                c
            }
            None => saved.clone(),
        };
        let before = self.cfg.clone();
        // Halaman pengaturan memakai simpan/reset; chat langsung berlaku.
        let editing = self.page == Page::Settings || self.live_tab != LiveTab::Chat;
        self.sync_style(&ctx);
        theme::set_reset_tip(&ctx, self.tr("reset_default"), self.tr("copied"));
        self.announce_blocked();
        self.shortcuts(&ctx);
        if (self.tab == Tab::Gift && !self.cfg.gift_tab)
            || (self.tab == Tab::Bot && !self.cfg.bot_tab)
        {
            self.tab = Tab::All;
        }

        let full = ui.max_rect();
        let radius = corner_radius(&ctx);
        ui.painter().rect_filled(full, radius, theme::surface(ui));
        self.resize_edges(ui);

        let title = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), TITLE_HEIGHT));
        self.title_bar(ui, title);
        let below = egui::Rect::from_min_max(egui::pos2(full.min.x, title.max.y), full.max);
        let side = egui::Rect::from_min_size(below.min, egui::vec2(SIDEBAR_WIDTH, below.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(side), |ui| self.sidebar(ui));
        let content = egui::Rect::from_min_max(egui::pos2(side.max.x, below.min.y), below.max);
        let corners = egui::CornerRadius {
            nw: 10,
            sw: 0,
            ne: 0,
            se: radius as u8,
        };
        let background = theme::rgb(self.cfg.theme.background);
        ui.painter().rect_filled(content, corners, background);
        let mut inner = content.shrink(f32::from(theme::PAD));
        // Bilah simpan tidak boleh menutupi isi halaman.
        if self.dirty() {
            inner.max.y = inner.max.y.min(content.max.y - 72.0);
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(inner.expand(2.0));
            match self.page {
                Page::Live => self.live_page(ui),
                Page::Settings => self.settings_page(ui),
            }
        });

        self.popout(&ctx);
        self.cfg.sanitize();
        if self.cfg != before {
            self.commit(editing, &before);
            ctx.request_repaint();
        }
        self.save_bar(ui, content);
        click_effect(&ctx, self.cfg.animation.app);
        self.connection_notices(ui, content);
        self.register_hotkey();
        self.changelog_window(&ctx);
        self.run_installer(&ctx);
        if self.dirty_since.is_some() {
            ctx.request_repaint_after(Duration::from_millis(1100));
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.wipe_on_exit {
            config::wipe(&config::data_dir());
        } else {
            self.save_now();
        }
    }
}

/// Riak singkat di titik klik; tidak meminta gambar ulang setelah selesai.
fn click_effect(ctx: &egui::Context, animate: bool) {
    const SECONDS: f64 = 0.28;
    let id = egui::Id::unique(("click", ctx.viewport_id()));
    let (now, clicked) = ctx.input(|i| {
        let at = i
            .pointer
            .primary_clicked()
            .then(|| i.pointer.interact_pos());
        (i.time, at.flatten())
    });
    if let Some(at) = clicked.filter(|_| animate) {
        ctx.data_mut(|d| d.insert_temp(id, (at, now)));
    }
    let Some((at, start)) = ctx.data_mut(|d| d.get_temp::<(egui::Pos2, f64)>(id)) else {
        return;
    };
    let t = ((now - start) / SECONDS) as f32;
    if !(0.0..1.0).contains(&t) {
        return;
    }
    let color = ctx.global_style().visuals.selection.bg_fill;
    let layer = egui::LayerId::new(egui::Order::Tooltip, id);
    ctx.layer_painter(layer).circle_stroke(
        at,
        6.0 + 14.0 * t,
        egui::Stroke::new(2.0, color.gamma_multiply(1.0 - t)),
    );
    ctx.request_repaint();
}

/// Hal yang berlaku langsung (jendela dan aksi dari chat), tidak ikut simpan/reset.
fn keep_runtime(from: &Settings, to: &mut Settings) {
    to.popout_open = from.popout_open;
    to.popout_rect = from.popout_rect;
    to.removed_packs = from.removed_packs.clone();
    to.seen_version = from.seen_version.clone();
}

/// Jendela milik proses ini dengan judul tersebut.
#[cfg(windows)]
fn own_window(title: &str) -> Option<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    let wide: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: `wide` diakhiri nol dan hidup selama pemanggilan.
    unsafe {
        let window = FindWindowW(std::ptr::null(), wide.as_ptr());
        if window.is_null() {
            return None;
        }
        let mut owner = 0;
        GetWindowThreadProcessId(window, &mut owner);
        (owner == GetCurrentProcessId()).then_some(window)
    }
}

/// Cegah Windows menggambar bingkai "kaca" di jendela tembus pandang: tidak ada area
/// non-klien, tidak digambar ulang saat fokus berpindah, dan bingkai tidak bisa dipasang lagi.
#[cfg(windows)]
unsafe extern "system" fn popout_proc(
    window: windows_sys::Win32::Foundation::HWND,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GWL_STYLE, STYLESTRUCT, WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCDESTROY, WM_NCPAINT,
        WM_STYLECHANGING, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    };
    // SAFETY: dipanggil Windows dengan argumen pesan yang sah; STYLESTRUCT hanya dibaca
    // untuk WM_STYLECHANGING.
    unsafe {
        match message {
            WM_NCCALCSIZE if wparam != 0 => return 0,
            WM_NCPAINT => return 0,
            // lParam -1: status aktif tetap diproses, bingkai tidak digambar.
            WM_NCACTIVATE => return DefSubclassProc(window, message, wparam, -1),
            WM_STYLECHANGING if wparam as i32 == GWL_STYLE => {
                let style = lparam as *mut STYLESTRUCT;
                if !style.is_null() {
                    (*style).styleNew &=
                        !(WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX);
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(window, Some(popout_proc), 1);
            }
            _ => {}
        }
        DefSubclassProc(window, message, wparam, lparam)
    }
}

/// Buang sisa bingkai judul yang membuat Windows menggambar efek kaca di belakang pop-out.
/// Tepi ubah-ukuran dibiarkan. `true` jika ada yang diubah.
#[cfg(windows)]
fn windows_strip_frame(title: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_STYLE, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, WS_CAPTION, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
        WS_SYSMENU,
    };
    let Some(window) = own_window(title) else {
        return false;
    };
    let frame = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
    // SAFETY: handle baru saja dipastikan milik proses ini dan milik utas UI ini.
    // Pemasangan berulang dengan id yang sama hanya memperbarui, tidak menumpuk.
    unsafe {
        windows_sys::Win32::UI::Shell::SetWindowSubclass(window, Some(popout_proc), 1, 0);
        let style = GetWindowLongW(window, GWL_STYLE) as u32;
        if style & frame == 0 {
            return false;
        }
        SetWindowLongW(window, GWL_STYLE, (style & !frame) as i32);
        SetWindowPos(
            window,
            std::ptr::null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }
    true
}

/// `None` = jendela belum ada; `Some(false)` = Windows menolak menyembunyikannya dari rekaman.
#[cfg(windows)]
fn windows_popout_style(title: &str, hide_from_capture: bool) -> Option<bool> {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE,
        DWMWA_WINDOW_CORNER_PREFERENCE,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity;
    const WDA_NONE: u32 = 0;
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;
    let window = own_window(title)?;
    // SAFETY: tiap atribut DWM membaca tepat 4 byte dari nilai lokal; handle milik proses ini.
    unsafe {
        // Atribut yang tidak dikenal versi Windows lama diabaikan oleh DWM.
        for (attribute, value) in [
            (DWMWA_BORDER_COLOR, 0xFFFF_FFFE_u32), // DWMWA_COLOR_NONE
            (DWMWA_SYSTEMBACKDROP_TYPE, 1),        // DWMSBT_NONE: tanpa efek kaca
            (DWMWA_WINDOW_CORNER_PREFERENCE, 1),   // DWMWCP_DONOTROUND
        ] {
            DwmSetWindowAttribute(
                window,
                attribute as u32,
                std::ptr::from_ref(&value).cast(),
                4,
            );
        }
        let affinity = if hide_from_capture {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            WDA_NONE
        };
        Some(SetWindowDisplayAffinity(window, affinity) != 0)
    }
}

/// Ctrl/Shift/Alt/Windows datang sebagai tombol tersendiri; rekaman menunggu tombol utamanya.
fn is_modifier(key: egui::Key) -> bool {
    use egui::Key::*;
    matches!(
        key,
        ShiftLeft
            | ShiftRight
            | ControlLeft
            | ControlRight
            | AltLeft
            | AltRight
            | SuperLeft
            | SuperRight
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_parse() {
        assert!(parse_shortcut("Ctrl+F").is_some());
        assert!(parse_shortcut("ctrl+shift+f").is_some());
        assert!(parse_shortcut("Ctrl+").is_none());
        assert!(global_key("Ctrl+Shift+L").is_some());
        assert!(global_key("L").is_none());
    }

    #[test]
    fn recorded_keys_are_readable_again() {
        let mods = egui::Modifiers::CTRL | egui::Modifiers::SHIFT;
        for key in [
            egui::Key::L,
            egui::Key::Num1,
            egui::Key::F5,
            egui::Key::Space,
        ] {
            let text = shortcut_text(mods, key);
            assert!(parse_shortcut(&text).is_some(), "{text}");
            assert!(global_key(&text).is_some(), "{text}");
            assert!(!is_modifier(key));
        }
        assert!(is_modifier(egui::Key::ControlLeft));
    }

    #[test]
    fn snapping_respects_second_monitor_and_taskbar() {
        let window = egui::Rect::from_min_size(egui::pos2(2000.0, 100.0), egui::vec2(400.0, 600.0));
        let monitor = egui::vec2(1920.0, 1080.0);
        assert_eq!(
            snap_position(window, monitor, Edge::Right, 48.0),
            egui::pos2(3440.0, 100.0)
        );
        assert_eq!(
            snap_position(window, monitor, Edge::Bottom, 48.0),
            egui::pos2(2000.0, 432.0)
        );
        assert_eq!(
            snap_position(window, monitor, Edge::Left, 48.0),
            egui::pos2(1920.0, 100.0)
        );
    }
}
