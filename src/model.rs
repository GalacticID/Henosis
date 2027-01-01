//! Tipe data bersama semua platform.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Font emoji Google (OFL) dari paket unduhan; `None` jika belum ada atau sudah dihapus.
/// Dipakai aplikasi, ikon peran, overlay, dan HP supaya sama persis.
pub fn emoji_font() -> Option<&'static [u8]> {
    // Dibaca sekali lalu tetap di memori; isinya selalu sama karena diperiksa SHA-256.
    static LOADED: OnceLock<&'static [u8]> = OnceLock::new();
    let dir = crate::config::data_dir();
    let pack = &crate::download::EMOJI;
    if !pack.installed(&dir) {
        return None;
    }
    if let Some(font) = LOADED.get() {
        return Some(font);
    }
    let data = pack.read(&dir)?;
    Some(LOADED.get_or_init(|| Box::leak(data.into_boxed_slice())))
}

/// PNG emoji (satu karakter) dari font Google; yang tidak dikenali memakai bintang.
pub fn emoji_png(icon: &str) -> &'static [u8] {
    use skrifa::bitmap::{BitmapData, BitmapStrikes};
    use skrifa::MetadataProvider;
    let find = |c: char| -> Option<&'static [u8]> {
        let font = skrifa::FontRef::new(emoji_font()?).ok()?;
        let glyph = font.charmap().map(c)?;
        let size = skrifa::instance::Size::new(109.0);
        match BitmapStrikes::new(&font).glyph_for_size(size, glyph)?.data {
            BitmapData::Png(png) => Some(png),
            _ => None,
        }
    };
    icon.chars()
        .next()
        .and_then(find)
        .or_else(|| find('\u{2b50}'))
        .unwrap_or_else(|| role_png("favorite"))
}

/// Hitam atau putih, mana yang lebih terbaca di atas warna latar.
pub fn contrast([r, g, b]: [u8; 3]) -> [u8; 3] {
    let l = (u32::from(r) * 299 + u32::from(g) * 587 + u32::from(b) * 114) / 1000;
    if l > 140 {
        [17, 17, 17]
    } else {
        [255, 255, 255]
    }
}

/// Ikon peran dalam kotak sewarna nama (mirip badge Twitch).
pub fn role_badge(role: &str, color: [u8; 3]) -> Option<image::RgbaImage> {
    const SIDE: u32 = 64;
    const ICON: u32 = 46;
    const RADIUS: f32 = 12.0;
    let glyph = image::load_from_memory(role_png(role))
        .ok()?
        .resize(ICON, ICON, image::imageops::FilterType::Triangle)
        .to_rgba8();
    let ink = contrast(color);
    let (left, top) = ((SIDE - glyph.width()) / 2, (SIDE - glyph.height()) / 2);
    Some(image::RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        // Jarak ke sudut membulat, untuk tepi yang halus.
        let edge = |v: u32| (RADIUS - (v as f32 + 0.5).min((SIDE - v) as f32 - 0.5)).max(0.0);
        let cover = (RADIUS + 0.5 - edge(x).hypot(edge(y))).clamp(0.0, 1.0);
        let a = x
            .checked_sub(left)
            .zip(y.checked_sub(top))
            .and_then(|(x, y)| glyph.get_pixel_checked(x, y))
            .map_or(0, |p| u32::from(p.0[3]));
        let mix =
            |i: usize| ((u32::from(ink[i]) * a + u32::from(color[i]) * (255 - a)) / 255) as u8;
        image::Rgba([mix(0), mix(1), mix(2), (cover * 255.0) as u8])
    }))
}

/// Logo hitam-putih berkontras tinggi: bagian putih jadi gelap, sisanya putih.
pub fn mono(img: &image::RgbaImage) -> image::RgbaImage {
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let [r, g, b, a] = p.0;
        let l = (u32::from(r) * 30 + u32::from(g) * 59 + u32::from(b) * 11) / 100;
        // Transisi sempit supaya tepi tetap halus.
        let v = (255 - (l.saturating_sub(190) * 235 / 50).min(235)) as u8;
        p.0 = [v, v, v, a];
    }
    out
}

/// Versi hitam-putih per logo. TikTok: not tetap putih, bayangan warnanya abu-abu.
/// Maskot Tako/Saweria: skala abu-abu agar mata dan garis tepinya tetap terlihat.
pub fn mono_logo(name: &str, img: &image::RgbaImage) -> image::RgbaImage {
    let tone: fn(u8, u8, u8, u32) -> u8 = match name {
        "tiktok" => |r, g, b, _| if r.min(g).min(b) > 190 { 255 } else { 115 },
        "tako-brand" | "saweria-brand" => |_, _, _, l| match l {
            0..=79 => (l * 35 / 100) as u8,
            80..=224 => (140 + (l - 80) * 50 / 145) as u8,
            _ => 255,
        },
        _ => return mono(img),
    };
    let mut out = img.clone();
    for p in out.pixels_mut() {
        let [r, g, b, a] = p.0;
        let l = (u32::from(r) * 30 + u32::from(g) * 59 + u32::from(b) * 11) / 100;
        let v = tone(r, g, b, l);
        p.0 = [v, v, v, a];
    }
    out
}

/// Ikon bawaan peran khusus (putih transparan, diwarnai saat ditampilkan).
/// Sumber: Flaticon (Magnific, Ilham Fitrotul Hayat, Iamkikirizky).
pub fn role_png(role: &str) -> &'static [u8] {
    match role {
        "moderator" => include_bytes!("../assets/roles/moderator.png"),
        "member" => include_bytes!("../assets/roles/member.png"),
        "verified" => include_bytes!("../assets/roles/verified.png"),
        _ => include_bytes!("../assets/roles/favorite.png"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Youtube,
    Tiktok,
    Twitch,
    Kick,
    Saweria,
    Tako,
    /// Pesan dari aplikasi sendiri (status koneksi, peringatan OBS).
    System,
}

impl Platform {
    /// Platform yang punya koneksi sendiri.
    pub const CONNECTABLE: [Platform; 6] = [
        Self::Youtube,
        Self::Tiktok,
        Self::Twitch,
        Self::Kick,
        Self::Saweria,
        Self::Tako,
    ];
    /// Platform yang punya panel chat sendiri di mode atas-bawah / kiri-kanan.
    pub const CHAT: [Platform; 4] = [Self::Youtube, Self::Tiktok, Self::Twitch, Self::Kick];

    pub fn from_id(id: &str) -> Option<Self> {
        Self::CONNECTABLE.into_iter().find(|p| p.id() == id)
    }

    /// Logo bawaan (PNG 96x96). Platform tanpa logo memakai lencana huruf.
    pub fn logo(self) -> Option<&'static [u8]> {
        match self {
            Self::Youtube => Some(include_bytes!("../assets/platforms/youtube.png")),
            Self::Tiktok => Some(include_bytes!("../assets/platforms/tiktok.png")),
            Self::Twitch => Some(include_bytes!("../assets/platforms/twitch.png")),
            Self::Kick => Some(include_bytes!("../assets/platforms/kick.png")),
            Self::Saweria | Self::Tako => Some(include_bytes!("../assets/platforms/coin.png")),
            Self::System => None,
        }
    }

    /// Logo asli layanan donasi (dipilih pengguna sebagai pengganti koin).
    pub fn brand_logo(self) -> Option<&'static [u8]> {
        match self {
            Self::Saweria => Some(include_bytes!("../assets/platforms/saweria.png")),
            Self::Tako => Some(include_bytes!("../assets/platforms/tako.png")),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Youtube => "youtube",
            Self::Tiktok => "tiktok",
            Self::Twitch => "twitch",
            Self::Kick => "kick",
            Self::Saweria => "saweria",
            Self::Tako => "tako",
            Self::System => "system",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Youtube => "YouTube",
            Self::Tiktok => "TikTok",
            Self::Twitch => "Twitch",
            Self::Kick => "Kick",
            Self::Saweria => "Saweria",
            Self::Tako => "Tako",
            Self::System => "Henosis",
        }
    }

    /// Label pendek untuk lencana bawaan (bisa diganti PNG di folder `logos`).
    pub fn short(self) -> &'static str {
        match self {
            Self::Youtube => "YT",
            Self::Tiktok => "TT",
            Self::Twitch => "TW",
            Self::Kick => "KI",
            Self::Saweria => "SW",
            Self::Tako => "TK",
            Self::System => "!",
        }
    }

    pub fn color(self) -> [u8; 3] {
        match self {
            Self::Youtube => [230, 33, 23],
            Self::Tiktok => [20, 20, 24],
            Self::Twitch => [145, 70, 255],
            Self::Kick => [40, 170, 20],
            Self::Saweria => [250, 174, 43],
            Self::Tako => [233, 84, 122],
            Self::System => [90, 100, 120],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Chat,
    /// Gift, Super Chat, bits, sub, donasi.
    Gift,
    System,
    /// Perintah hapus: `removed` berisi nomor pesan yang harus hilang.
    Delete,
}

/// Emote gambar: `code` adalah potongan teks yang diganti gambar `url`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Emote {
    pub code: String,
    pub url: String,
    /// Emote pihak ketiga: hanya cocok sebagai kata utuh.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub word: bool,
}

/// Jenis gift, untuk mengatur notifikasi per jenis.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Event {
    #[default]
    Gift,
    SuperChat,
    Member,
    Donation,
    Raid,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Roles {
    pub moderator: bool,
    pub member: bool,
    pub verified: bool,
    pub owner: bool,
    /// Diisi oleh Hub dari daftar favorit pengguna.
    pub favorite: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    /// Nomor urut lokal, diisi Hub.
    pub seq: u64,
    pub platform: Platform,
    pub kind: Kind,
    pub user: String,
    /// Isi pesan yang ditulis orangnya.
    pub text: String,
    /// Keterangan otomatis dari platform ("sent Star", "Rose x5"); tampil lebih redup.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub note: String,
    pub roles: Roles,
    /// Nilai gift sebagai teks, mis. "Rp50.000", "100 bits", "Rose x5".
    pub amount: Option<String>,
    /// Nilainya koin platform; ditampilkan dengan ikon koin.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub coins: bool,
    pub bot: bool,
    pub event: Event,
    pub time_ms: u64,
    /// ID dari platform, untuk membuang duplikat dan menghapus pesan.
    #[serde(skip)]
    pub source_id: Option<String>,
    /// ID pengirim di platform, untuk menghapus semua pesannya saat diban.
    #[serde(skip)]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub emotes: Vec<Emote>,
    /// Gambar gift atau stiker.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    /// Lencana member milik channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<u64>,
    /// Riwayat lama yang dikirim saat baru tersambung: tidak memicu notifikasi.
    pub backlog: bool,
}

impl Message {
    pub fn new(platform: Platform, user: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            seq: 0,
            platform,
            kind: Kind::Chat,
            user: user.into(),
            text: text.into(),
            note: String::new(),
            roles: Roles::default(),
            amount: None,
            coins: false,
            bot: false,
            event: Event::Gift,
            time_ms: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            source_id: None,
            user_id: None,
            emotes: Vec::new(),
            image: None,
            badge: None,
            removed: Vec::new(),
            backlog: false,
        }
    }

    pub fn gift(
        platform: Platform,
        user: impl Into<String>,
        text: impl Into<String>,
        amount: impl Into<String>,
    ) -> Self {
        let amount = amount.into();
        Self {
            kind: Kind::Gift,
            amount: (!amount.is_empty()).then_some(amount),
            ..Self::new(platform, user, text)
        }
    }

    pub fn with_event(mut self, event: Event) -> Self {
        self.event = event;
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    /// Keterangan dan isi digabung, untuk disalin dan dicari.
    pub fn full_text(&self) -> String {
        format!("{} {}", self.note, self.text).trim().to_string()
    }

    /// Tambahkan emote pihak ketiga yang kodenya muncul sebagai kata utuh.
    pub fn add_word_emotes(&mut self, set: &std::collections::HashMap<String, String>) {
        for word in self.text.split_whitespace() {
            if let Some(url) = set.get(word) {
                if !self.emotes.iter().any(|e| e.code == word) {
                    self.emotes.push(Emote {
                        code: word.to_string(),
                        url: url.clone(),
                        word: true,
                    });
                }
            }
        }
    }

    /// Harga yang boleh tampil; `hidden` = platform yang harganya dimatikan.
    pub fn price(&self, hidden: &[String]) -> Option<&str> {
        let off = self.has_price() && hidden.iter().any(|h| h == self.platform.id());
        self.amount.as_deref().filter(|a| !off && !a.is_empty())
    }

    /// Keterangan platform; "for 10 Jewels" ikut dibuang bila harga disembunyikan.
    pub fn shown_note(&self, hidden: &[String]) -> &str {
        let off = self.has_price() && hidden.iter().any(|h| h == self.platform.id());
        match self.note.rfind(" for ") {
            Some(at) if off && self.note.ends_with("Jewels") => &self.note[..at],
            _ => &self.note,
        }
    }

    /// Harga hanya ada di gift, Super Chat, dan donasi (bukan jumlah sub atau penonton raid).
    pub fn has_price(&self) -> bool {
        self.kind == Kind::Gift
            && matches!(self.event, Event::Gift | Event::SuperChat | Event::Donation)
    }

    pub fn system(text: impl Into<String>) -> Self {
        Self {
            kind: Kind::System,
            ..Self::new(Platform::System, "Henosis", text)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(tag = "state", content = "detail", rename_all = "lowercase")]
pub enum Status {
    #[default]
    Off,
    Connecting,
    Connected,
    Error(String),
}
