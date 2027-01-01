//! Pencarian pengaturan: daftar semua pengaturan beserta halaman dan nama lain tersembunyi.
use super::{fuzzy, LiveTab, Page, SettingsTab};
use crate::i18n::I18n;

#[derive(Clone, Copy, PartialEq)]
pub enum At {
    Live(LiveTab),
    Set(SettingsTab),
}

impl At {
    pub fn page(self) -> Page {
        match self {
            At::Live(_) => Page::Live,
            At::Set(_) => Page::Settings,
        }
    }

    /// Kunci bahasa nama halaman.
    pub fn name(self) -> &'static str {
        match self {
            At::Live(LiveTab::Chat) => "live_chat",
            At::Live(LiveTab::Account) => "live_account",
            At::Live(LiveTab::Look) => "live_look",
            At::Live(LiveTab::Filter) => "live_filter",
            At::Live(LiveTab::Gifts) => "live_gifts",
            At::Live(LiveTab::Overlay) => "live_overlay",
            At::Live(LiveTab::Popout) => "live_popout",
            At::Live(LiveTab::Obs) => "obs",
            At::Live(LiveTab::Phone) => "live_phone",
            At::Set(SettingsTab::General) => "set_general",
            At::Set(SettingsTab::Appearance) => "set_appearance",
            At::Set(SettingsTab::Keys) => "set_keys",
            At::Set(SettingsTab::Log) => "set_log",
            At::Set(SettingsTab::Info) => "set_info",
        }
    }
}

const fn live(t: LiveTab) -> At {
    At::Live(t)
}

const ACC: At = live(LiveTab::Account);
const LOOK: At = live(LiveTab::Look);
const FILTER: At = live(LiveTab::Filter);
const GIFTS: At = live(LiveTab::Gifts);
const OVER: At = live(LiveTab::Overlay);
const POP: At = live(LiveTab::Popout);
const OBS: At = live(LiveTab::Obs);
const PHONE: At = live(LiveTab::Phone);
const GEN: At = At::Set(SettingsTab::General);
const APP: At = At::Set(SettingsTab::Appearance);
const KEYS: At = At::Set(SettingsTab::Keys);
const INFO: At = At::Set(SettingsTab::Info);

/// (halaman, kunci label, nama lain dalam dua bahasa).
const ENTRIES: &[(At, &str, &str)] = &[
    (
        ACC,
        "platforms",
        "akun channel login youtube tiktok twitch kick",
    ),
    (ACC, "viewers", "penonton view count watching"),
    (
        ACC,
        "tiktok_login",
        "cookie sessionid masuk akun tiktok chat tidak muncul",
    ),
    (
        ACC,
        "youtube_shorts",
        "double live ganda vertikal portrait shorts",
    ),
    (ACC, "donations", "saweria tako donasi sawer tip"),
    (ACC, "donation_logos", "logo koin brand"),
    (
        POP,
        "text_effect",
        "bayangan garis tepi shadow outline stroke",
    ),
    (
        GEN,
        "packs",
        "modul unduh hapus emoji ruang penyimpanan download",
    ),
    (
        INFO,
        "data",
        "ekspor impor hapus data backup export import reset",
    ),
    (
        INFO,
        "changelog",
        "update log versi baru rilis release notes",
    ),
    (LOOK, "layout", "susunan gabung terpisah kolom tab mode"),
    (
        LOOK,
        "mode",
        "atas bawah kiri kanan gabung split columns stacked",
    ),
    (
        LOOK,
        "donation_panel",
        "saweria tako tab sendiri gabung panel",
    ),
    (LOOK, "row_style", "satu dua baris line"),
    (LOOK, "platform_logo", "ikon platform posisi"),
    (LOOK, "font_size", "ukuran huruf besar kecil zoom teks"),
    (LOOK, "chat_font", "huruf typeface inter montserrat"),
    (LOOK, "show_time", "jam waktu timestamp"),
    (LOOK, "show_avatar", "foto profil pfp"),
    (LOOK, "role_icons", "badge lencana ikon mod member"),
    (LOOK, "at_names", "username @"),
    (LOOK, "truncate_names", "potong nama panjang singkat"),
    (
        LOOK,
        "auto_return",
        "scroll gulir otomatis chat terbaru diam",
    ),
    (LOOK, "show_emotes", "emoticon stiker emoji"),
    (
        LOOK,
        "emote_providers",
        "7tv bttv bbtv ffz frankerfacez emote pihak ketiga",
    ),
    (LOOK, "animate_emotes", "gerak animasi gif diam"),
    (LOOK, "mono_logos", "hitam putih monokrom abu logo"),
    (LOOK, "palette", "preset warna buta warna colorblind"),
    (
        LOOK,
        "chat_colors",
        "warna teks nama latar baris garis grid",
    ),
    (
        LOOK,
        "roles",
        "favorit moderator member verified centang ikon warna urutan",
    ),
    (LOOK, "role_order", "prioritas nama warna urutan peran"),
    (LOOK, "features", "tab gift bot cari riwayat history"),
    (LOOK, "max_history", "riwayat pesan memori ram"),
    (
        FILTER,
        "visibility",
        "sembunyikan tampilkan saring filter gift member bot system popout overlay alert aplikasi",
    ),
    (
        FILTER,
        "price_shown",
        "harga koin coin diamond bits jewels nominal gift",
    ),
    (FILTER, "bots", "nightbot streamelements daftar bot"),
    (FILTER, "hide_commands", "perintah command awalan prefix !"),
    (FILTER, "hidden_title", "blokir sembunyikan orang user"),
    (FILTER, "favorites", "favorit vip nama tag"),
    (
        GIFTS,
        "alert_events",
        "notifikasi kartu gift super chat member donasi raid",
    ),
    (GIFTS, "toasts", "notifikasi pop up kartu"),
    (GIFTS, "toast_seconds", "lama durasi notifikasi"),
    (GIFTS, "gift_color", "warna hadiah"),
    (GIFTS, "chat_animation", "animasi efek masuk"),
    (OVER, "server", "obs browser source url link port"),
    (OVER, "overlay_look", "tema tampilan overlay editor"),
    (OVER, "alert_overlay", "alert gift editor tema"),
    (OVER, "custom_style", "css sendiri kustom"),
    (
        POP,
        "popout_style",
        "jendela panel tembus pandang gelembung bubble transparan",
    ),
    (POP, "on_top", "selalu di atas always on top"),
    (
        POP,
        "hide_capture",
        "sembunyikan rekaman obs screen capture",
    ),
    (
        POP,
        "opacity",
        "kepekatan transparansi latar opasitas opacity",
    ),
    (POP, "popout_viewers", "penonton view count"),
    (POP, "taskbar", "tempel snap jarak"),
    (POP, "disappear", "hilang pudar fade"),
    (OBS, "obs_on", "websocket sambung obs studio"),
    (
        OBS,
        "obs_warnings",
        "peringatan bitrate dropped frame putus",
    ),
    (PHONE, "lan", "hp ponsel handphone qr wifi"),
    (GEN, "language", "bahasa language inggris indonesia english"),
    (GEN, "livechat_module", "modul matikan nyalakan sistem"),
    (GEN, "notify_connections", "pemberitahuan tersambung gagal"),
    (GEN, "activity_log", "log catatan"),
    (GEN, "block_check", "blokir negara internet positif vpn"),
    (GEN, "app_animation", "animasi efek klik"),
    (APP, "colors", "tema warna primary latar dark"),
    (APP, "font", "huruf typeface montserrat"),
    (KEYS, "search_key", "shortcut pintasan cari"),
    (KEYS, "popout_key", "shortcut pintasan jendela"),
    (KEYS, "lock_key", "kunci klik tembus lock hotkey"),
    (INFO, "report_bug", "lapor masalah email error"),
    (INFO, "feedback", "saran masukan kritik ide"),
    (INFO, "set_update", "versi terbaru update pembaruan"),
];

/// Hasil terbaik dulu. Nama di kedua bahasa dan nama lain ikut dicocokkan.
pub fn find(i18n: &I18n, lang: &str, query: &str) -> Vec<(At, &'static str)> {
    let mut found: Vec<(usize, At, &str)> = ENTRIES
        .iter()
        .filter_map(|&(at, key, aliases)| {
            let names = [i18n.t(lang, key), i18n.t("en", key), i18n.t("id", key)];
            let best = names
                .into_iter()
                .filter_map(|n| fuzzy::score(query, n))
                .chain(
                    aliases
                        .split(' ')
                        .chain([aliases])
                        .filter_map(|a| fuzzy::score(query, a).map(|s| s + 1)),
                )
                .min()?;
            Some((best, at, key))
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().take(12).map(|f| (f.1, f.2)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_a_label_and_aliases_work() {
        let i18n = I18n::load(&[]);
        for (at, key, _) in ENTRIES {
            assert_ne!(i18n.t("id", key), *key, "{key}");
            assert_ne!(i18n.t("id", at.name()), at.name());
        }
        assert!(find(&i18n, "id", "7tv")
            .iter()
            .any(|f| f.1 == "emote_providers"));
        assert!(find(&i18n, "id", "opasitas")
            .iter()
            .any(|f| f.1 == "opacity"));
    }
}
