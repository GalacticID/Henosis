//! Pengaturan pengguna (JSON). Semua field punya nilai bawaan sehingga file lama tetap terbaca.
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Channel {
    pub enabled: bool,
    /// Username / channel / URL / stream key, tergantung platform.
    pub target: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatMode {
    #[default]
    Combined,
    Stacked,
    Columns,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoleStyle {
    pub enabled: bool,
    pub color: [u8; 3],
    /// Emoji bawaan.
    pub icon: String,
    /// Gambar ikon milik pengguna (path file); kosong = pakai emoji.
    pub image: String,
    pub zoom: f32,
}

impl Default for RoleStyle {
    fn default() -> Self {
        Self {
            enabled: true,
            color: [255, 255, 255],
            icon: String::new(),
            image: String::new(),
            zoom: 1.0,
        }
    }
}

impl RoleStyle {
    fn new(color: [u8; 3], icon: &str) -> Self {
        Self {
            color,
            icon: icon.into(),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogoPos {
    None,
    RowStart,
    #[default]
    OnAvatar,
}

/// Gift jenis apa yang memunculkan notifikasi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub gift: bool,
    pub superchat: bool,
    pub member: bool,
    pub donation: bool,
    pub raid: bool,
}

impl Default for Alerts {
    fn default() -> Self {
        Self {
            gift: true,
            superchat: true,
            member: true,
            donation: true,
            raid: true,
        }
    }
}

impl Alerts {
    pub fn wants(&self, event: crate::model::Event) -> bool {
        use crate::model::Event as E;
        match event {
            E::Gift => self.gift,
            E::SuperChat => self.superchat,
            E::Member => self.member,
            E::Donation => self.donation,
            E::Raid => self.raid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub font_size: f32,
    pub mode: ChatMode,
    /// Satu warna baris; baris selang-seling dibuat lebih terang otomatis.
    pub row_color: [u8; 3],
    pub grid_color: [u8; 3],
    pub text_color: [u8; 3],
    pub name_color: [u8; 3],
    /// 0.0 = latar tembus pandang penuh.
    pub opacity: f32,
    pub full_transparent: bool,
    pub always_on_top: bool,
    pub show_time: bool,
    pub taskbar_margin: f32,
    pub favorite: RoleStyle,
    pub moderator: RoleStyle,
    pub member: RoleStyle,
    pub verified: RoleStyle,
    /// Garis kotak penuh seperti spreadsheet.
    pub show_grid: bool,
    pub show_avatar: bool,
    pub show_footer: bool,
    /// Baris favorit/moderator/member/verified diberi latar dan garis warna.
    pub highlight_roles: bool,
    pub gift_color: [u8; 3],
    /// Notifikasi melayang untuk gift/donasi/Super Chat.
    pub toasts: bool,
    pub toast_seconds: u32,
    /// Jumlah kartu notifikasi yang bisa menumpuk.
    pub toast_stack: u32,
    pub alerts: Alerts,
    /// Nama di baris sendiri, pesan di bawahnya.
    pub two_lines: bool,
    pub alternate_rows: bool,
    pub logo_pos: LogoPos,
    pub role_icons: bool,
    pub at_names: bool,
    pub truncate_names: bool,
    pub name_chars: u32,
    pub auto_return: bool,
    pub auto_return_seconds: u32,
    /// Pop-out: tiap pesan jadi gelembung terpisah.
    pub bubbles: bool,
    /// Pop-out: pesan hilang setelah sekian detik; 0 = tetap.
    pub disappear_seconds: u32,
    /// Pop-out: kepekatan teks dan gelembung/baris.
    pub text_opacity: f32,
    pub bubble_opacity: f32,
    pub role_icon_size: f32,
    /// Logo platform dan donasi hitam-putih.
    pub mono_logos: bool,
    /// Logo asli Saweria/Tako di chat, overlay, dan HP (mati = ikon koin).
    pub donation_logos: bool,
    /// Pop-out tidak ikut screenshot/rekaman (Windows).
    pub hide_from_capture: bool,
    /// Pakai lencana member milik channel (YouTube).
    pub member_badges: bool,
    pub show_emotes: bool,
    pub show_gift_images: bool,
    /// Font isi chat: "inter", "montserrat", atau path file.
    pub chat_font: String,
    /// Urutan peran khusus: yang pertama menentukan warna nama.
    pub role_order: Vec<String>,
    /// Platform yang harga gift-nya disembunyikan.
    pub price_hidden: Vec<String>,
    /// Emote bergerak di aplikasi dan pop-out.
    pub animate_emotes: bool,
    /// Jumlah penonton di bagian atas pop-out.
    pub popout_viewers: bool,
    /// Pop-out tanpa latar: "shadow" (bayangan) atau "outline" (garis tepi), dan tebalnya.
    pub text_effect: String,
    pub effect_size: f32,
    /// Panel donasi di mode terpisah: "own" atau id platform.
    pub saweria_panel: String,
    pub tako_panel: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font_size: 11.0,
            mode: ChatMode::Combined,
            row_color: ROW_COLOR,
            grid_color: [0, 0, 0],
            text_color: [255, 255, 255],
            name_color: NAME_COLOR,
            opacity: 1.0,
            full_transparent: false,
            always_on_top: false,
            show_time: true,
            taskbar_margin: 48.0,
            favorite: RoleStyle::new([255, 71, 71], BUILTIN_ICON),
            moderator: RoleStyle::new([91, 157, 255], BUILTIN_ICON),
            member: RoleStyle::new([92, 214, 120], BUILTIN_ICON),
            verified: RoleStyle::new([154, 121, 255], BUILTIN_ICON),
            show_grid: true,
            show_avatar: true,
            show_footer: true,
            highlight_roles: true,
            gift_color: [255, 159, 67],
            toasts: true,
            toast_seconds: 6,
            toast_stack: 3,
            alerts: Alerts::default(),
            two_lines: false,
            alternate_rows: true,
            logo_pos: LogoPos::OnAvatar,
            role_icons: true,
            at_names: false,
            truncate_names: false,
            name_chars: 16,
            auto_return: true,
            auto_return_seconds: 8,
            bubbles: false,
            disappear_seconds: 0,
            text_opacity: 1.0,
            bubble_opacity: 0.85,
            role_icon_size: 1.15,
            mono_logos: false,
            donation_logos: false,
            hide_from_capture: false,
            member_badges: true,
            show_emotes: true,
            show_gift_images: true,
            chat_font: "inter".into(),
            role_order: ROLES.map(String::from).to_vec(),
            price_hidden: Vec::new(),
            animate_emotes: true,
            popout_viewers: true,
            text_effect: "shadow".into(),
            effect_size: 1.0,
            saweria_panel: "own".into(),
            tako_panel: "own".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Overlay {
    pub theme: String,
    pub font_size: u32,
    pub max_messages: u32,
    /// Detik sebelum pesan hilang; 0 = tetap.
    pub fade_seconds: u32,
    pub show_platform: bool,
    /// Emote bergerak di overlay ini.
    pub animate_emotes: bool,
    pub accent: String,
    pub text_color: String,
    pub align_bottom: bool,
    /// Overlay alert terpisah (alamat /alert).
    pub show_alerts: bool,
    pub alert_seconds: u32,
    /// Alert juga muncul di overlay chat.
    pub alerts_in_chat: bool,
    /// "top", "center", atau "bottom".
    pub alert_position: String,
    pub alert_size: u32,
    /// Pakai file CSS milik pengguna (overlay.css di folder data).
    pub custom_css: bool,
    // Di bawah ini: kosong / None = ikut tema.
    pub row_color: String,
    pub row_alt_color: String,
    /// Kepekatan warna baris, persen.
    pub row_opacity: Option<u32>,
    pub border_color: String,
    pub border_width: Option<u32>,
    pub radius: Option<u32>,
    pub gap: Option<u32>,
    pub name_color: String,
    pub gift_color: String,
    /// "", "inter", atau "montserrat".
    pub font: String,
    pub text_outline: bool,
}

impl Default for Overlay {
    fn default() -> Self {
        Self {
            theme: "spreadsheet".into(),
            font_size: 18,
            max_messages: 30,
            fade_seconds: 0,
            show_platform: true,
            animate_emotes: true,
            accent: "#9142ff".into(),
            text_color: "#ffffff".into(),
            align_bottom: true,
            show_alerts: true,
            alert_seconds: 6,
            alerts_in_chat: false,
            alert_position: "top".into(),
            alert_size: 22,
            custom_css: false,
            row_color: String::new(),
            row_alt_color: String::new(),
            row_opacity: None,
            border_color: String::new(),
            border_width: None,
            radius: None,
            gap: None,
            name_color: String::new(),
            gift_color: String::new(),
            font: String::new(),
            text_outline: false,
        }
    }
}

/// Putih keabu-abuan seperti clay.
pub const NAME_COLOR: [u8; 3] = [196, 199, 212];
/// Versi format pengaturan; dipakai untuk mengganti bawaan lama.
pub const VERSION: u32 = 4;
/// Ikon peran bawaan aplikasi (bukan emoji).
pub const BUILTIN_ICON: &str = "default";
pub const ROLES: [&str; 4] = ["favorite", "moderator", "member", "verified"];
/// Tema khusus alert: kartu gelap bergaris warna gift.
pub const ALERT_THEME: &str = "classic";

fn seal<S: serde::Serializer>(plain: &str, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&crate::secret::seal(plain))
}

fn unseal<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    String::deserialize(d).map(|v| crate::secret::open(&v))
}

/// Apa saja yang disembunyikan di tiap tempat tampil.
/// Kunci: id platform, atau "chat", "gift", "superchat", "member", "raid", "bot", "system".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    pub app: Vec<String>,
    pub popout: Vec<String>,
    pub overlay: Vec<String>,
    pub alert: Vec<String>,
}

impl Default for Show {
    fn default() -> Self {
        Self {
            app: Vec::new(),
            popout: Vec::new(),
            overlay: vec!["bot".into(), "system".into()],
            alert: Vec::new(),
        }
    }
}

/// Apakah pesan ini boleh tampil menurut daftar sembunyi.
pub fn shows(hidden: &[String], m: &crate::model::Message) -> bool {
    use crate::model::{Event, Kind};
    let has = |key: &str| hidden.iter().any(|h| h == key);
    let kind = match (m.kind, m.event) {
        (Kind::Delete, _) => return true,
        (Kind::System, _) => return !has("system"),
        (Kind::Chat, _) => "chat",
        (Kind::Gift, Event::Gift) => "gift",
        (Kind::Gift, Event::SuperChat) => "superchat",
        (Kind::Gift, Event::Member) => "member",
        (Kind::Gift, Event::Raid) => "raid",
        // Donasi diatur per layanan (saweria/tako).
        (Kind::Gift, Event::Donation) => "",
    };
    !has(m.platform.id()) && !has(kind) && !(m.bot && has("bot"))
}

/// Emote pihak ketiga.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThirdParty {
    pub seventv: bool,
    pub bttv: bool,
    pub ffz: bool,
}

impl Default for ThirdParty {
    fn default() -> Self {
        Self {
            seventv: true,
            bttv: true,
            ffz: true,
        }
    }
}

/// Sesi login TikTok milik pengguna (cookie), untuk akun yang chatnya tersembunyi.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TiktokLogin {
    pub enabled: bool,
    /// Cookie `sessionid`, disimpan terenkripsi (lihat `secret.rs`).
    #[serde(serialize_with = "seal", deserialize_with = "unseal")]
    pub session: String,
    /// Cookie `tt-target-idc` (opsional).
    pub idc: String,
}
/// Warna baris bawaan; cukup terang supaya garis hitam terlihat.
pub const ROW_COLOR: [u8; 3] = [26, 25, 32];
/// Alamat relay publik, ditanam saat build lewat variabel `HENOSIS_RELAY`.
pub const DEFAULT_RELAY: &str = match option_env!("HENOSIS_RELAY") {
    Some(url) => url,
    None => "",
};

/// Webhook Tako lewat relay (folder `relay/`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Tako {
    pub enabled: bool,
    /// Pakai relay milik sendiri (`relay_url`), bukan relay publik.
    pub private: bool,
    pub relay_url: String,
    /// Rahasia kanal milik pengguna ini.
    pub secret: String,
    /// Webhook Token dari dasbor Tako; kosong = tanda tangan tidak diperiksa.
    pub token: String,
}

impl Tako {
    /// Alamat relay yang dipakai sekarang.
    pub fn relay(&self) -> &str {
        if self.private {
            &self.relay_url
        } else {
            DEFAULT_RELAY
        }
    }
}

pub const THEMES: [&str; 8] = [
    "spreadsheet",
    "bubble",
    "minimal",
    "neon",
    "card",
    "terminal",
    "glass",
    "pill",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Server {
    pub enabled: bool,
    pub port: u16,
    /// Izinkan perangkat lain di jaringan (baca chat dari HP).
    pub lan: bool,
    /// Kunci untuk overlay, editor, dan HP.
    pub token: String,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 4747,
            lan: false,
            token: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Obs {
    pub enabled: bool,
    pub host: String,
    pub port: u16,
    pub password: String,
    pub reconnect_on_live: bool,
    pub warnings: bool,
    pub min_bitrate_kbps: u32,
    pub warn_reconnect: bool,
    pub warn_bitrate: bool,
    pub warn_dropped: bool,
}

impl Default for Obs {
    fn default() -> Self {
        Self {
            enabled: false,
            host: "127.0.0.1".into(),
            port: 4455,
            password: String::new(),
            reconnect_on_live: true,
            warnings: true,
            min_bitrate_kbps: 1000,
            warn_reconnect: true,
            warn_bitrate: true,
            warn_dropped: true,
        }
    }
}

/// Warna aplikasi. Bawaan dari Henosis.variables.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub primary: [u8; 3],
    pub secondary: [u8; 3],
    pub tertiary: [u8; 3],
    pub background: [u8; 3],
    pub surface: [u8; 3],
    pub text: [u8; 3],
    pub danger: [u8; 3],
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            primary: [0x7B, 0x00, 0xC6],
            secondary: [0x42, 0x00, 0x6B],
            tertiary: [0x91, 0x42, 0xFF],
            background: [5, 5, 5],
            surface: [18, 17, 22],
            text: [255, 255, 255],
            danger: [0xFF, 0x21, 0x21],
        }
    }
}

/// Perbandingan kontras WCAG antara dua warna.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let luminance = |c: [u8; 3]| {
        let [r, g, b] = c.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Animasi aplikasi dan live chat diatur terpisah.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animation {
    pub app: bool,
    pub app_speed: f32,
    pub chat: bool,
    pub chat_speed: f32,
}

impl Default for Animation {
    fn default() -> Self {
        Self {
            app: true,
            app_speed: 1.0,
            chat: true,
            chat_speed: 1.0,
        }
    }
}

impl Animation {
    /// Lama animasi chat dalam milidetik; 0 = mati.
    pub fn chat_ms(&self) -> u32 {
        if self.chat {
            (220.0 / self.chat_speed.clamp(0.5, 4.0)) as u32
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// 0 = file dari versi lama.
    #[serde(default)]
    pub version: u32,
    pub language: String,
    /// Modul LiveChat: mati = semua koneksi, server, dan OBS berhenti.
    pub livechat_enabled: bool,
    pub theme: Theme,
    /// Path file .ttf/.otf; kosong = Montserrat bawaan.
    pub font: String,
    pub animation: Animation,
    pub popout_key: String,
    pub popout_open: bool,
    /// Posisi dan ukuran jendela pop-out: x, y, lebar, tinggi.
    pub popout_rect: Option<[f32; 4]>,
    pub youtube: Channel,
    pub tiktok: Channel,
    pub twitch: Channel,
    pub kick: Channel,
    pub saweria: Channel,
    /// Opsional, dipakai jika pencarian otomatis chatroom Kick diblokir.
    pub kick_chatroom_id: String,
    pub tako: Tako,
    pub viewer_counts: bool,
    pub emote_providers: ThirdParty,
    pub tiktok_login: TiktokLogin,
    /// Siaran YouTube kedua (Shorts/vertikal) saat live ganda; `target` kosong = cari sendiri.
    pub youtube_shorts: Channel,
    /// Paket unduhan yang sengaja dihapus pengguna, supaya tidak diunduh lagi.
    pub removed_packs: Vec<String>,
    /// Versi yang catatan pembaruannya sudah dilihat.
    pub seen_version: String,
    pub show: Show,
    /// Tampilan overlay alert (alamat /alert).
    pub alert: Overlay,
    /// Pemberitahuan saat platform tersambung atau gagal.
    pub notify_connections: bool,
    /// Saat platform tidak bisa dibuka, cek apakah diblokir di negara ini.
    pub block_check: bool,
    pub activity_log: bool,
    pub gift_tab: bool,
    pub bot_tab: bool,
    pub search_enabled: bool,
    pub search_key: String,
    pub lock_hotkey_enabled: bool,
    pub lock_hotkey: String,
    pub max_history: usize,
    pub favorites: Vec<String>,
    pub bots: Vec<String>,
    pub hide_bots_in_all: bool,
    /// Sembunyikan pesan perintah yang diawali "!".
    pub hide_commands: bool,
    pub hide_prefixes: Vec<String>,
    /// Orang yang disembunyikan ("platform:nama").
    pub hidden: Vec<String>,
    /// Cek rilis terbaru setiap aplikasi dibuka (hanya ke GitHub).
    pub auto_update_check: bool,
    pub appearance: Appearance,
    pub overlay: Overlay,
    pub server: Server,
    pub obs: Obs,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            language: "id".into(),
            livechat_enabled: true,
            theme: Theme::default(),
            font: String::new(),
            animation: Animation::default(),
            popout_key: "Ctrl+P".into(),
            popout_open: false,
            popout_rect: None,
            youtube: Channel::default(),
            tiktok: Channel::default(),
            twitch: Channel::default(),
            kick: Channel::default(),
            saweria: Channel::default(),
            kick_chatroom_id: String::new(),
            tako: Tako::default(),
            viewer_counts: true,
            emote_providers: ThirdParty::default(),
            tiktok_login: TiktokLogin::default(),
            youtube_shorts: Channel::default(),
            removed_packs: Vec::new(),
            seen_version: String::new(),
            show: Show::default(),
            alert: Overlay {
                theme: ALERT_THEME.into(),
                ..Overlay::default()
            },
            notify_connections: true,
            block_check: true,
            activity_log: true,
            gift_tab: true,
            bot_tab: true,
            search_enabled: true,
            search_key: "Ctrl+F".into(),
            lock_hotkey_enabled: true,
            lock_hotkey: "Ctrl+Shift+L".into(),
            max_history: 500,
            favorites: Vec::new(),
            bots: [
                "nightbot",
                "streamelements",
                "streamlabs",
                "moobot",
                "fossabot",
                "botrix",
            ]
            .map(String::from)
            .to_vec(),
            hide_bots_in_all: false,
            hide_commands: false,
            hide_prefixes: vec!["!".into()],
            hidden: Vec::new(),
            auto_update_check: false,
            appearance: Appearance::default(),
            overlay: Overlay::default(),
            server: Server::default(),
            obs: Obs::default(),
        }
    }
}

impl Settings {
    /// Rapikan nilai di luar batas (file diedit manual atau dikirim dari editor browser).
    pub fn sanitize(&mut self) {
        let a = &mut self.appearance;
        a.font_size = if a.font_size.is_finite() {
            a.font_size.clamp(8.0, 40.0)
        } else {
            11.0
        };
        if a.text_effect != "outline" {
            a.text_effect = "shadow".into();
        }
        a.effect_size = if a.effect_size.is_finite() {
            a.effect_size.clamp(0.0, 4.0)
        } else {
            1.0
        };
        a.opacity = if a.opacity.is_finite() {
            a.opacity.clamp(0.0, 1.0)
        } else {
            1.0
        };
        a.taskbar_margin = if a.taskbar_margin.is_finite() {
            a.taskbar_margin.clamp(0.0, 200.0)
        } else {
            48.0
        };
        let unit = |v: f32, min: f32, max: f32, default: f32| {
            if v.is_finite() {
                v.clamp(min, max)
            } else {
                default
            }
        };
        a.text_opacity = unit(a.text_opacity, 0.2, 1.0, 1.0);
        a.bubble_opacity = unit(a.bubble_opacity, 0.0, 1.0, 0.85);
        a.role_icon_size = unit(a.role_icon_size, 0.8, 2.0, 1.15);
        for r in [
            &mut a.favorite,
            &mut a.moderator,
            &mut a.member,
            &mut a.verified,
        ] {
            r.zoom = unit(r.zoom, 1.0, 4.0, 1.0);
        }
        a.toast_seconds = a.toast_seconds.clamp(2, 60);
        a.toast_stack = a.toast_stack.clamp(1, 5);
        a.name_chars = a.name_chars.clamp(4, 60);
        a.auto_return_seconds = a.auto_return_seconds.clamp(2, 120);
        a.disappear_seconds = a.disappear_seconds.min(600);
        let n = &mut self.animation;
        for speed in [&mut n.app_speed, &mut n.chat_speed] {
            *speed = if speed.is_finite() {
                speed.clamp(0.5, 4.0)
            } else {
                1.0
            };
        }
        // Warna bahaya selalu merah.
        self.theme.danger = Theme::default().danger;
        // Jangan sampai teks tidak terbaca (tombol reset pun jadi tak terlihat).
        let t = &mut self.theme;
        if contrast(t.text, t.background) < 3.0 || contrast(t.text, t.surface) < 3.0 {
            let white = [255, 255, 255];
            t.text = if contrast(white, t.background) >= contrast([0, 0, 0], t.background) {
                white
            } else {
                [0, 0, 0]
            };
            if contrast(t.text, t.surface) < 3.0 {
                t.surface = t.background;
            }
        }
        // Ukuran/posisi rusak dibuang supaya jendela tidak hilang di luar layar.
        if self.popout_rect.is_some_and(|[x, y, w, h]| {
            let sane = x.is_finite() && y.is_finite() && x.abs() < 20_000.0 && y.abs() < 20_000.0;
            !(sane && (100.0..=8000.0).contains(&w) && (100.0..=8000.0).contains(&h))
        }) {
            self.popout_rect = None;
        }
        let secret = &self.tako.secret;
        if !(24..=64).contains(&secret.len()) || !secret.chars().all(|c| c.is_ascii_alphanumeric())
        {
            self.tako.secret = random_token();
        }
        self.overlay.sanitize();
        self.alert.sanitize();
        // Overlay chat tidak punya tema kartu alert.
        if self.overlay.theme == ALERT_THEME {
            self.overlay.theme = THEMES[0].into();
        }
        let order = &mut self.appearance.role_order;
        let mut seen: Vec<String> = Vec::new();
        for role in order.drain(..).chain(ROLES.map(String::from)) {
            if ROLES.contains(&role.as_str()) && !seen.contains(&role) {
                seen.push(role);
            }
        }
        *order = seen;
        self.hide_prefixes.retain(|p| !p.trim().is_empty());
        self.hide_prefixes.truncate(30);
        self.tiktok_login.session = self.tiktok_login.session.trim().to_string();
        self.tiktok_login
            .idc
            .retain(|c| c.is_ascii_alphanumeric() || c == '-');
        for panel in [
            &mut self.appearance.saweria_panel,
            &mut self.appearance.tako_panel,
        ] {
            if !crate::model::Platform::CHAT.iter().any(|p| p.id() == panel) {
                *panel = "own".into();
            }
        }
        self.max_history = self.max_history.clamp(50, 5000);
        self.server.port = self.server.port.max(1024);
        let token = &mut self.server.token;
        if token.len() < 16 || !token.chars().all(|c| c.is_ascii_alphanumeric()) {
            *token = random_token();
        }
    }

    /// Ganti nilai bawaan lama milik pengguna versi sebelumnya (pilihan sendiri dibiarkan).
    pub fn migrate(&mut self) {
        if self.version >= VERSION {
            return;
        }
        // v4: ukuran huruf chat bawaan menjadi 11.
        if self.appearance.font_size == 14.0 {
            self.appearance.font_size = 11.0;
        }
        if self.version >= 3 {
            self.version = VERSION;
            return;
        }
        if self.version < 2 {
            self.migrate_v2();
        }
        // v3: ikon peran bawaan baru dan overlay alert punya tampilan sendiri.
        let a = &mut self.appearance;
        for (role, old) in [
            (&mut a.favorite, "\u{2764}"),
            (&mut a.moderator, "\u{1f6e1}"),
            (&mut a.member, "\u{2b50}"),
            (&mut a.verified, "\u{2705}"),
        ] {
            if role.icon == old {
                role.icon = BUILTIN_ICON.into();
            }
        }
        let o = &self.overlay;
        let alert = &mut self.alert;
        alert.show_alerts = o.show_alerts;
        alert.alert_seconds = o.alert_seconds;
        alert.alert_position.clone_from(&o.alert_position);
        alert.alert_size = o.alert_size;
        alert.accent.clone_from(&o.accent);
        alert.text_color.clone_from(&o.text_color);
        alert.gift_color.clone_from(&o.gift_color);
        alert.font.clone_from(&o.font);
        self.version = VERSION;
    }

    fn migrate_v2(&mut self) {
        if self.version < 1 {
            self.migrate_v1();
        }
        let a = &mut self.appearance;
        for (role, old, new) in [
            (
                &mut a.favorite,
                ([255, 209, 71], "\u{2b50}"),
                ([255, 71, 71], "\u{2764}"),
            ),
            (
                &mut a.member,
                ([92, 214, 120], "\u{1f48e}"),
                ([92, 214, 120], "\u{2b50}"),
            ),
            (
                &mut a.verified,
                ([180, 160, 255], "\u{2705}"),
                ([154, 121, 255], "\u{2705}"),
            ),
        ] {
            if (role.color, role.icon.as_str()) == old {
                (role.color, role.icon) = (new.0, new.1.into());
            }
        }
        if a.row_color == [12, 11, 15] {
            a.row_color = ROW_COLOR;
        }
        a.show_grid = true;
        self.tako.private = !self.tako.relay_url.trim().is_empty();
        self.version = 2;
    }

    fn migrate_v1(&mut self) {
        let a = &mut self.appearance;
        if a.name_color == [255, 110, 180] {
            a.name_color = NAME_COLOR;
        }
        if a.grid_color == [66, 0, 107] {
            a.grid_color = [0, 0, 0];
        }
        for (role, old, new) in [
            (&mut a.favorite, "★", "⭐"),
            (&mut a.member, "♦", "💎"),
            (&mut a.verified, "✔", "✅"),
        ] {
            if role.icon == old {
                role.icon = new.into();
            }
        }
    }

    /// Pesan yang tidak ditampilkan di mana pun. Gift tidak pernah disembunyikan karena "!".
    pub fn is_hidden(&self, m: &crate::model::Message) -> bool {
        use crate::model::Kind;
        match m.kind {
            Kind::System | Kind::Delete => false,
            Kind::Chat
                if self.hide_commands
                    && self
                        .hide_prefixes
                        .iter()
                        .any(|p| m.text.starts_with(p.as_str())) =>
            {
                true
            }
            _ => crate::hub::matches_user(&self.hidden, m.platform, &m.user),
        }
    }

    pub fn channel(&self, p: crate::model::Platform) -> Option<&Channel> {
        use crate::model::Platform as P;
        match p {
            P::Youtube => Some(&self.youtube),
            P::Tiktok => Some(&self.tiktok),
            P::Twitch => Some(&self.twitch),
            P::Kick => Some(&self.kick),
            P::Saweria => Some(&self.saweria),
            P::Tako | P::System => None,
        }
    }

    pub fn channel_mut(&mut self, p: crate::model::Platform) -> Option<&mut Channel> {
        use crate::model::Platform as P;
        match p {
            P::Youtube => Some(&mut self.youtube),
            P::Tiktok => Some(&mut self.tiktok),
            P::Twitch => Some(&mut self.twitch),
            P::Kick => Some(&mut self.kick),
            P::Saweria => Some(&mut self.saweria),
            P::Tako | P::System => None,
        }
    }
}

impl Overlay {
    pub fn sanitize(&mut self) {
        if self.theme != ALERT_THEME && !THEMES.contains(&self.theme.as_str()) {
            self.theme = THEMES[0].into();
        }
        self.font_size = self.font_size.clamp(10, 72);
        self.max_messages = self.max_messages.clamp(1, 100);
        self.fade_seconds = self.fade_seconds.min(600);
        self.alert_seconds = self.alert_seconds.clamp(2, 60);
        let hex = |s: &str| {
            s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
        };
        if !hex(&self.accent) {
            self.accent = Overlay::default().accent;
        }
        if !hex(&self.text_color) {
            self.text_color = Overlay::default().text_color;
        }
        // Warna pilihan masuk ke CSS overlay, jadi hanya "#rrggbb" yang diterima.
        for color in [
            &mut self.row_color,
            &mut self.row_alt_color,
            &mut self.border_color,
            &mut self.name_color,
            &mut self.gift_color,
        ] {
            if !hex(color) {
                color.clear();
            }
        }
        self.row_opacity = self.row_opacity.map(|v| v.min(100));
        self.border_width = self.border_width.map(|v| v.min(10));
        self.radius = self.radius.map(|v| v.min(40));
        self.gap = self.gap.map(|v| v.min(40));
        if !["top", "center", "bottom"].contains(&self.alert_position.as_str()) {
            self.alert_position = "top".into();
        }
        self.alert_size = self.alert_size.clamp(10, 72);
        if !["", "inter", "montserrat", "jakarta"].contains(&self.font.as_str()) {
            self.font.clear();
        }
    }
}

pub fn random_token() -> String {
    use rand::Rng;
    rand::rng()
        .sample_iter(rand::distr::Alphanumeric)
        .take(24)
        .map(char::from)
        .collect()
}

/// Folder data: %APPDATA%\Henosis di Windows.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("HENOSIS_DATA") {
        return d.into();
    }
    if let Some(d) = std::env::var_os("APPDATA") {
        return PathBuf::from(d).join("Henosis");
    }
    std::env::var_os("HOME").map_or_else(
        || PathBuf::from("."),
        |h| PathBuf::from(h).join(".config/henosis"),
    )
}

/// Muat pengaturan. File rusak disalin ke `.bak` lalu diganti bawaan, dengan peringatan.
pub fn load(dir: &std::path::Path) -> (Settings, Option<String>) {
    let path = dir.join("settings.json");
    let mut warning = None;
    let mut settings = match std::fs::read_to_string(&path) {
        Ok(text) => parse(text.trim_start_matches('\u{feff}')).unwrap_or_else(|e| {
            let _ = std::fs::copy(&path, path.with_extension("json.bak"));
            warning = Some(format!("settings.json: {e}"));
            Settings::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(e) => {
            warning = Some(format!("settings.json: {e}"));
            Settings::default()
        }
    };
    settings.migrate();
    settings.sanitize();
    (settings, warning)
}

/// Baca JSON pengaturan, termasuk memindahkan pilihan versi lama yang kolomnya sudah dihapus.
fn parse(text: &str) -> serde_json::Result<Settings> {
    let raw: serde_json::Value = serde_json::from_str(text)?;
    let mut settings: Settings = serde_json::from_value(raw.clone())?;
    // v3: show_gifts/show_bots/show_system/alert_events pindah ke `show`.
    if raw.get("show").is_none() {
        if let Some(old) = raw.get("overlay") {
            let off = |v: &serde_json::Value, key: &str| {
                v.get(key).and_then(serde_json::Value::as_bool) == Some(false)
            };
            let on = |v: &serde_json::Value, key: &str| {
                v.get(key).and_then(serde_json::Value::as_bool) == Some(true)
            };
            let mut overlay: Vec<String> = Vec::new();
            if off(old, "show_gifts") {
                overlay.extend(
                    ["gift", "superchat", "member", "raid", "saweria", "tako"].map(String::from),
                );
            }
            if !on(old, "show_bots") {
                overlay.push("bot".into());
            }
            if !on(old, "show_system") {
                overlay.push("system".into());
            }
            settings.show.overlay = overlay;
            if let Some(events) = old.get("alert_events") {
                for key in ["gift", "superchat", "member", "raid"] {
                    if off(events, key) {
                        settings.show.alert.push(key.into());
                    }
                }
                if off(events, "donation") {
                    settings
                        .show
                        .alert
                        .extend(["saweria", "tako"].map(String::from));
                }
            }
        }
    }
    Ok(settings)
}

/// Simpan secara atomik supaya tidak setengah tertulis kalau aplikasi mati.
pub fn save(dir: &std::path::Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("settings.json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(settings)?)?;
    std::fs::rename(tmp, dir.join("settings.json"))
}

/// Kosongkan semua kunci dan kata sandi.
fn strip_secrets(s: &mut Settings) {
    s.tiktok_login.session.clear();
    s.tiktok_login.idc.clear();
    s.tako.secret.clear();
    s.tako.token.clear();
    s.obs.password.clear();
    s.server.token.clear();
    s.saweria.target.clear();
}

/// Isi file ekspor: semua pengaturan tanpa kunci dan kata sandi.
pub fn export_json(settings: &Settings) -> serde_json::Result<String> {
    let mut s = settings.clone();
    strip_secrets(&mut s);
    serde_json::to_string_pretty(&s)
}

/// Pengaturan dari file ekspor. Kunci yang kosong tetap memakai milik komputer ini.
pub fn import_json(text: &str, current: &Settings) -> Result<Settings, String> {
    if text.len() > 2_000_000 {
        return Err("file terlalu besar / file too large".into());
    }
    let text = text.trim_start_matches('\u{feff}');
    // File JSON lain (bukan ekspor Henosis) akan menghapus semua pengaturan, jadi tolak.
    let raw: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if raw.get("version").is_none() || raw.get("language").is_none() {
        return Err("bukan file pengaturan Henosis / not a Henosis settings file".into());
    }
    let mut s = parse(text).map_err(|e| e.to_string())?;
    for (new, old) in [
        (&mut s.tiktok_login.session, &current.tiktok_login.session),
        (&mut s.tiktok_login.idc, &current.tiktok_login.idc),
        (&mut s.tako.secret, &current.tako.secret),
        (&mut s.tako.token, &current.tako.token),
        (&mut s.obs.password, &current.obs.password),
        (&mut s.server.token, &current.server.token),
        (&mut s.saweria.target, &current.saweria.target),
    ] {
        if new.is_empty() {
            new.clone_from(old);
        }
    }
    s.popout_open = current.popout_open;
    s.popout_rect = current.popout_rect;
    s.removed_packs = current.removed_packs.clone();
    s.seen_version = current.seen_version.clone();
    s.sanitize();
    Ok(s)
}

/// Hapus semua data Henosis. Hanya nama yang dibuat aplikasi ini, supaya folder
/// yang salah tunjuk (`HENOSIS_DATA`) tidak ikut terhapus isinya.
pub fn wipe(dir: &std::path::Path) {
    for file in [
        "settings.json",
        "settings.json.bak",
        "settings.json.tmp",
        "overlay.css",
        "alert.css",
    ] {
        let _ = std::fs::remove_file(dir.join(file));
    }
    for sub in ["logos", "lang", "fonts", "packs", "updates", "icons"] {
        let _ = std::fs::remove_dir_all(dir.join(sub));
    }
    // Hanya berhasil jika sudah kosong.
    let _ = std::fs::remove_dir(dir);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_file_falls_back_and_is_backed_up() {
        let dir = std::env::temp_dir().join(format!("henosis-test-{}", random_token()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("settings.json"), "{rusak").unwrap();
        let (s, warn) = load(&dir);
        assert!(warn.is_some());
        assert!(dir.join("settings.json.bak").exists());
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir).0, s);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unreadable_theme_and_bad_popout_are_repaired() {
        let mut s = Settings {
            popout_rect: Some([f32::NAN, 0.0, 400.0, 500.0]),
            ..Settings::default()
        };
        s.theme.text = s.theme.background;
        s.theme.surface = [255, 255, 255];
        s.sanitize();
        assert!(contrast(s.theme.text, s.theme.background) >= 3.0);
        assert!(contrast(s.theme.text, s.theme.surface) >= 3.0);
        assert_eq!(s.popout_rect, None);
    }

    #[test]
    fn old_defaults_are_migrated_once() {
        let mut s: Settings = serde_json::from_str(
            r#"{"appearance":{"name_color":[255,110,180],"grid_color":[1,2,3],"member":{"icon":"♦"}}}"#,
        )
        .unwrap();
        assert_eq!(s.version, 0);
        s.migrate();
        assert_eq!(s.appearance.name_color, NAME_COLOR);
        assert_eq!(s.appearance.grid_color, [1, 2, 3]);
        assert_eq!(s.appearance.member.icon, "💎");
        s.appearance.name_color = [255, 110, 180];
        s.migrate();
        assert_eq!(s.appearance.name_color, [255, 110, 180]);
    }

    #[test]
    fn sanitize_clamps() {
        let mut s: Settings = serde_json::from_str(r#"{"appearance":{"opacity":9,"text_opacity":0},"overlay":{"theme":"x","accent":"red;}"}}"#).unwrap();
        s.sanitize();
        assert_eq!(s.appearance.opacity, 1.0);
        assert_eq!(s.appearance.text_opacity, 0.2);
        assert_eq!(s.tako.secret.len(), 24);
        assert_eq!(s.overlay.theme, "spreadsheet");
        assert_eq!(s.overlay.accent, "#9142ff");
        assert_eq!(s.server.token.len(), 24);
    }

    #[test]
    fn version_two_updates_untouched_defaults_only() {
        let mut s: Settings = serde_json::from_str(
            r#"{"version":1,"appearance":{"row_color":[12,11,15],"show_grid":false,
                "favorite":{"color":[255,209,71],"icon":"⭐"},
                "moderator":{"color":[1,2,3],"icon":"🔥"}},
                "tako":{"relay_url":"x.workers.dev"},"theme":{"danger":[0,255,0]}}"#,
        )
        .unwrap();
        s.migrate();
        s.sanitize();
        assert_eq!(s.appearance.row_color, ROW_COLOR);
        assert!(s.appearance.show_grid && s.tako.private);
        assert_eq!(s.appearance.favorite.icon, BUILTIN_ICON);
        assert_eq!(s.appearance.favorite.color, [255, 71, 71]);
        assert_eq!(s.appearance.moderator.color, [1, 2, 3]);
        assert_eq!(s.theme.danger, Theme::default().danger);
        assert_eq!(s.tako.relay(), "x.workers.dev");
    }

    #[test]
    fn version_three_moves_overlay_filters_and_alert_look() {
        let mut s = parse(
            r##"{"version":2,"overlay":{"show_gifts":false,"show_bots":true,"alert_seconds":9,
            "accent":"#112233","alert_events":{"raid":false,"donation":false}},
            "appearance":{"moderator":{"icon":"\ud83d\udee1"}}}"##,
        )
        .unwrap();
        s.migrate();
        s.sanitize();
        assert!(s.show.overlay.iter().any(|k| k == "gift"));
        assert!(!s.show.overlay.iter().any(|k| k == "bot"));
        assert_eq!(s.show.alert, ["raid", "saweria", "tako"]);
        assert_eq!(s.alert.alert_seconds, 9);
        assert_eq!(s.alert.accent, "#112233");
        assert_eq!(s.alert.theme, ALERT_THEME);
        assert_eq!(s.appearance.moderator.icon, BUILTIN_ICON);
    }

    #[test]
    fn bad_role_order_and_prefixes_are_repaired() {
        let mut s = Settings::default();
        s.appearance.role_order = vec!["member".into(), "x".into(), "member".into()];
        s.hide_prefixes = vec![" ".into(), "!".into(), "/".into()];
        s.sanitize();
        assert_eq!(
            s.appearance.role_order,
            ["member", "favorite", "moderator", "verified"]
        );
        assert_eq!(s.hide_prefixes, ["!", "/"]);
    }

    #[test]
    fn show_list_filters_by_platform_and_kind() {
        use crate::model::{Message, Platform};
        let gift = Message::gift(Platform::Tiktok, "a", "b", "5");
        assert!(shows(&[], &gift));
        assert!(!shows(&["gift".into()], &gift));
        assert!(!shows(&["tiktok".into()], &gift));
        assert!(shows(&["superchat".into()], &gift));
    }

    #[test]
    fn export_has_no_secrets_and_import_keeps_them() {
        let mut current = Settings::default();
        current.obs.password = "rahasia-obs".into();
        current.tako.token = "token-tako".into();
        current.server.token = "kunci-overlay".into();
        current.language = "en".into();
        let text = export_json(&current).unwrap();
        assert!(!text.contains("rahasia-obs") && !text.contains("token-tako"));
        assert!(!text.contains("kunci-overlay"));
        let back = import_json(&text, &current).unwrap();
        assert_eq!(back.obs.password, "rahasia-obs");
        assert_eq!(back.tako.token, "token-tako");
        assert_eq!(back.language, "en");
        assert!(import_json("{}", &current).is_err());
        assert!(import_json("bukan json", &current).is_err());
    }

    #[test]
    fn wipe_keeps_files_it_does_not_own() {
        let dir = std::env::temp_dir().join(format!("henosis-wipe-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("packs")).unwrap();
        std::fs::write(dir.join("settings.json"), "{}").unwrap();
        std::fs::write(dir.join("catatan.txt"), "x").unwrap();
        wipe(&dir);
        assert!(!dir.join("settings.json").exists() && !dir.join("packs").exists());
        assert!(dir.join("catatan.txt").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
