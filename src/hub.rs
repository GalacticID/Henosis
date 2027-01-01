//! Pusat data: riwayat chat (dibatasi), status, penonton, dan penyebaran ke overlay/HP.
use crate::config::Settings;
use crate::model::{Kind, Message, Platform, Status};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use tokio::sync::broadcast;

/// Gift disimpan terpisah supaya tidak tergeser chat ramai. Hilang saat aplikasi ditutup.
const MAX_GIFTS: usize = 1000;
const MAX_SEEN_IDS: usize = 4000;
const MAX_LOG: usize = 500;
const MAX_NOTICES: usize = 4;
const MAX_EMOTES: usize = 30;
const MAX_TEXT: usize = 600;
const MAX_NAME: usize = 60;

#[derive(Default)]
pub struct Store {
    /// Catatan kejadian untuk halaman Log (di RAM saja).
    pub log: VecDeque<String>,
    pub obs_live: bool,
    pub obs_kbps: Option<u32>,
    pub chat: VecDeque<Arc<Message>>,
    pub gifts: VecDeque<Arc<Message>>,
    pub read_gifts: HashSet<u64>,
    /// Nomor pesan yang baru dihapus, untuk daftar yang sedang dibekukan.
    pub deleted: VecDeque<u64>,
    pub status: HashMap<Platform, Status>,
    pub viewers: HashMap<Platform, u64>,
    pub obs_status: Status,
    /// Hasil cek pembaruan terakhir: versi rilis terbaru atau pesan galat.
    pub update: Option<std::result::Result<crate::download::Release, String>>,
    pub install: Option<crate::download::Install>,
    pub packs: HashMap<&'static str, crate::download::PackState>,
    /// Naik setiap paket dipasang/dihapus, supaya antarmuka memuat ulang font.
    pub asset_rev: u32,
    /// Pemberitahuan koneksi terbaru untuk ditampilkan sebentar di aplikasi.
    pub notices: VecDeque<Notice>,
    /// Platform yang tidak bisa dijangkau padahal internet hidup: kode negara.
    pub blocked: HashMap<Platform, String>,
    /// Hasil koneksi terakhir yang sudah diberitahukan, supaya coba ulang tidak berisik.
    notified: HashMap<Platform, bool>,
    seen: HashSet<(Platform, String)>,
    seen_order: VecDeque<(Platform, String)>,
    next_seq: u64,
}

impl Store {
    pub fn unread_gifts(&self) -> usize {
        self.gifts
            .iter()
            .filter(|g| !self.read_gifts.contains(&g.seq))
            .count()
    }

    pub fn mark_all_read(&mut self) {
        self.read_gifts = self.gifts.iter().map(|g| g.seq).collect();
    }
}

#[derive(Debug, Clone)]
pub struct Notice {
    pub time_ms: u64,
    pub platform: Platform,
    pub ok: bool,
    pub detail: String,
}

pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

type Waker = Box<dyn Fn() + Send + Sync>;

pub struct Hub {
    store: Mutex<Store>,
    pub settings: RwLock<Settings>,
    pub events: broadcast::Sender<Arc<Message>>,
    emotes: RwLock<HashMap<Platform, crate::platforms::emotes::Set>>,
    waker: Mutex<Option<Waker>>,
}

impl Hub {
    pub fn new(settings: Settings) -> Arc<Self> {
        let (events, _) = broadcast::channel(256);
        Arc::new(Self {
            store: Mutex::default(),
            settings: RwLock::new(settings),
            events,
            emotes: RwLock::default(),
            waker: Mutex::new(None),
        })
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn config(&self) -> Settings {
        self.settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn update_config(&self, f: impl FnOnce(&mut Settings)) {
        let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
        f(&mut s);
        s.sanitize();
    }

    pub fn set_waker(&self, f: impl Fn() + Send + Sync + 'static) {
        *self.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
    }

    /// Minta UI menggambar ulang.
    pub fn wake(&self) {
        if let Some(w) = self
            .waker
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            w();
        }
    }

    /// Catat kejadian. Rahasia (stream key, password, kunci) disamarkan.
    pub fn log(&self, text: &str) {
        if !self
            .settings
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .activity_log
        {
            return;
        }
        let mut line = clean(text, MAX_TEXT);
        {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            for secret in [
                &s.saweria.target,
                &s.obs.password,
                &s.server.token,
                &s.tako.token,
                &s.tako.secret,
                &s.tiktok_login.session,
            ] {
                if secret.trim().len() >= 4 {
                    line = line.replace(secret.trim(), "***");
                }
            }
        }
        let time = chrono::Local::now().format("%H:%M:%S");
        let mut store = self.store();
        store.log.push_back(format!("{time}  {line}"));
        while store.log.len() > MAX_LOG {
            store.log.pop_front();
        }
    }

    pub fn set_status(&self, p: Platform, status: Status) {
        {
            let mut store = self.store();
            if store.status.get(&p) == Some(&status) {
                return;
            }
            if status != Status::Connected {
                store.viewers.remove(&p);
            }
            store.status.insert(p, status.clone());
            let outcome = match &status {
                Status::Connected => Some((true, String::new())),
                Status::Error(reason) => Some((false, reason.clone())),
                Status::Off => {
                    store.notified.remove(&p);
                    None
                }
                Status::Connecting => None,
            };
            if let Some((ok, detail)) = outcome {
                if store.notified.insert(p, ok) != Some(ok) {
                    store.notices.push_back(Notice {
                        time_ms: now_ms(),
                        platform: p,
                        ok,
                        detail,
                    });
                    while store.notices.len() > MAX_NOTICES {
                        store.notices.pop_front();
                    }
                }
            }
        }
        self.log(&format!("{}: {status:?}", p.name()));
        self.wake();
    }

    pub fn set_viewers(&self, p: Platform, count: Option<u64>) {
        let changed = {
            let mut store = self.store();
            match count {
                Some(n) => store.viewers.insert(p, n) != Some(n),
                None => store.viewers.remove(&p).is_some(),
            }
        };
        if changed {
            self.wake();
        }
    }

    pub fn set_emotes(&self, p: Platform, set: crate::platforms::emotes::Set) {
        self.emotes
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(p, set);
    }

    pub fn push(&self, mut m: Message) {
        m.user = clean(&m.user, MAX_NAME);
        m.text = clean(&m.text, MAX_TEXT);
        m.note = clean(&m.note, MAX_TEXT);
        m.amount = m.amount.map(|a| clean(&a, MAX_NAME));
        if m.kind != Kind::System {
            let sets = self.emotes.read().unwrap_or_else(|e| e.into_inner());
            if let Some(set) = sets.get(&m.platform) {
                m.add_word_emotes(set);
            }
        }
        m.emotes.truncate(MAX_EMOTES);
        if m.kind == Kind::System {
            self.log(&m.text);
        }
        let max_history = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            if m.kind != Kind::System {
                m.bot = matches_user(&s.bots, m.platform, &m.user);
                m.roles.favorite = matches_user(&s.favorites, m.platform, &m.user);
            }
            s.max_history
        };
        let message = {
            let mut store = self.store();
            if let Some(id) = m.source_id.clone() {
                let key = (m.platform, id);
                if !store.seen.insert(key.clone()) {
                    return;
                }
                store.seen_order.push_back(key);
                while store.seen_order.len() > MAX_SEEN_IDS {
                    if let Some(old) = store.seen_order.pop_front() {
                        store.seen.remove(&old);
                    }
                }
            }
            store.next_seq += 1;
            m.seq = store.next_seq;
            let message = Arc::new(m);
            store.chat.push_back(message.clone());
            while store.chat.len() > max_history {
                store.chat.pop_front();
            }
            if message.kind == Kind::Gift {
                store.gifts.push_back(message.clone());
                while store.gifts.len() > MAX_GIFTS {
                    if let Some(old) = store.gifts.pop_front() {
                        store.read_gifts.remove(&old.seq);
                    }
                }
            }
            message
        };
        if message.kind == Kind::Gift && !message.backlog {
            self.log(&format!(
                "Gift {}: {} {}",
                message.platform.name(),
                message.user,
                message.amount.as_deref().unwrap_or("")
            ));
        }
        let _ = self.events.send(message);
        self.wake();
    }

    /// Pesan dihapus di platform: hilangkan juga di sini.
    pub fn delete_message(&self, platform: Platform, source_id: &str) {
        self.remove(|m| m.platform == platform && m.source_id.as_deref() == Some(source_id));
    }

    /// Pengguna diban/timeout: hilangkan chat-nya. Gift yang sudah dibayar tetap ada.
    pub fn delete_user(&self, platform: Platform, user_id: &str) {
        self.remove(|m| {
            m.platform == platform && m.kind == Kind::Chat && m.user_id.as_deref() == Some(user_id)
        });
    }

    fn remove(&self, matches: impl Fn(&Message) -> bool) {
        let notice = {
            let mut store = self.store();
            let mut removed: Vec<u64> = store
                .chat
                .iter()
                .chain(store.gifts.iter())
                .filter(|m| matches(m))
                .map(|m| m.seq)
                .collect();
            if removed.is_empty() {
                return;
            }
            removed.sort_unstable();
            removed.dedup();
            store.chat.retain(|m| !removed.contains(&m.seq));
            store.gifts.retain(|m| !removed.contains(&m.seq));
            store.read_gifts.retain(|seq| !removed.contains(seq));
            store.deleted.extend(removed.iter().copied());
            while store.deleted.len() > 500 {
                store.deleted.pop_front();
            }
            store.next_seq += 1;
            let mut notice = Message::system("");
            notice.kind = Kind::Delete;
            notice.seq = store.next_seq;
            notice.removed = removed;
            notice
        };
        self.log(&format!("Hapus {} pesan", notice.removed.len()));
        let _ = self.events.send(Arc::new(notice));
        self.wake();
    }

    /// Terapkan ulang daftar favorit/bot ke pesan yang sudah ada.
    pub fn retag(&self) {
        let s = self.config();
        let mut store = self.store();
        let Store { chat, gifts, .. } = &mut *store;
        for m in chat.iter_mut().chain(gifts.iter_mut()) {
            if m.kind != Kind::System {
                let bot = matches_user(&s.bots, m.platform, &m.user);
                let favorite = matches_user(&s.favorites, m.platform, &m.user);
                if m.bot != bot || m.roles.favorite != favorite {
                    let m = Arc::make_mut(m);
                    m.bot = bot;
                    m.roles.favorite = favorite;
                }
            }
        }
    }
}

/// Gift yang masih layak tampil sebagai notifikasi: baru, bukan riwayat lama, belum dibaca.
pub fn active_toasts(
    store: &Store,
    now_ms: u64,
    s: &Settings,
    hidden: &[String],
) -> Vec<Arc<Message>> {
    let window = u64::from(s.appearance.toast_seconds) * 1000;
    store
        .gifts
        .iter()
        .rev()
        .filter(|g| !g.backlog && !store.read_gifts.contains(&g.seq))
        .filter(|g| now_ms.saturating_sub(g.time_ms) < window)
        .filter(|g| s.appearance.alerts.wants(g.event) && !s.is_hidden(g))
        .filter(|g| crate::config::shows(hidden, g))
        .take(s.appearance.toast_stack as usize)
        .cloned()
        .collect()
}

/// Entri daftar boleh "nama" (semua platform) atau "platform:nama".
pub fn matches_user(list: &[String], platform: Platform, user: &str) -> bool {
    let user = user.trim_start_matches('@').to_lowercase();
    list.iter().any(|entry| {
        let entry = entry.trim().to_lowercase();
        let name = match entry.split_once(':') {
            Some((p, name)) if p == platform.id() => name,
            Some(_) => return false,
            None => entry.as_str(),
        };
        !name.is_empty() && name.trim_start_matches('@') == user
    })
}

/// Buang karakter kontrol/pengatur arah teks dan batasi panjang.
pub fn clean(s: &str, max: usize) -> String {
    let mut out: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .take(max + 1)
        .collect();
    if out.chars().count() > max {
        out.pop();
        out.push('…');
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_is_bounded_deduped_and_gifts_survive() {
        let s = Settings {
            max_history: 50,
            favorites: vec!["twitch:Budi".into()],
            ..Settings::default()
        };
        let hub = Hub::new(s);
        hub.push(Message::gift(Platform::Youtube, "a", "donasi", "Rp1.000"));
        for i in 0..80 {
            let mut m = Message::new(Platform::Twitch, "budi", "halo");
            m.source_id = Some(format!("id{}", i / 2 * 2));
            hub.push(m);
        }
        for i in 0..100 {
            hub.push(Message::new(Platform::Kick, "budi", i.to_string()));
        }
        let store = hub.store();
        assert_eq!(store.chat.len(), 50);
        assert_eq!(store.gifts.len(), 1);
        assert_eq!(store.unread_gifts(), 1);
        assert!(
            !store.chat.back().unwrap().roles.favorite,
            "favorit khusus twitch"
        );
    }

    #[test]
    fn superchat_becomes_gift_and_notification() {
        let hub = Hub::new(Settings::default());
        let item = serde_json::json!({"addChatItemAction": {"item": {"liveChatPaidMessageRenderer": {
            "id": "sc1",
            "authorName": {"simpleText": "Andi"},
            "message": {"runs": [{"text": "semangat"}]},
            "purchaseAmountText": {"simpleText": "IDR 50,000"}}}}});
        for m in crate::platforms::youtube::parse_actions(&[item]) {
            hub.push(m);
        }
        let store = hub.store();
        assert_eq!(store.gifts.len(), 1);
        let now = store.gifts[0].time_ms;
        let mut s = Settings::default();
        assert_eq!(store.gifts[0].event, crate::model::Event::SuperChat);
        assert_eq!(active_toasts(&store, now, &s, &[]).len(), 1);
        assert!(active_toasts(&store, now + 7000, &s, &[]).is_empty());
        s.appearance.alerts.superchat = false;
        assert!(active_toasts(&store, now, &s, &[]).is_empty());
    }

    #[test]
    fn hidden_users_and_commands() {
        let s = Settings {
            hide_commands: true,
            hidden: vec!["twitch:Spam".into()],
            ..Settings::default()
        };
        assert!(s.is_hidden(&Message::new(Platform::Twitch, "spam", "halo")));
        assert!(!s.is_hidden(&Message::new(Platform::Kick, "spam", "halo")));
        assert!(s.is_hidden(&Message::new(Platform::Kick, "a", "!uptime")));
        assert!(!s.is_hidden(&Message::gift(Platform::Kick, "a", "!hore", "1")));
    }

    #[test]
    fn log_masks_secrets_and_is_bounded() {
        let mut s = Settings::default();
        s.saweria.target = "rahasia123".into();
        let hub = Hub::new(s);
        for i in 0..MAX_LOG + 100 {
            hub.log(&format!("{i} gagal rahasia123"));
        }
        let store = hub.store();
        assert_eq!(store.log.len(), MAX_LOG);
        assert!(store.log.iter().all(|l| !l.contains("rahasia123")));
    }

    #[test]
    fn deleted_messages_vanish_everywhere() {
        let hub = Hub::new(Settings::default());
        let mut events = hub.events.subscribe();
        for (id, user) in [("1", "u1"), ("2", "u1"), ("3", "u2")] {
            let mut m = Message::new(Platform::Twitch, user, "x");
            (m.source_id, m.user_id) = (Some(id.into()), Some(user.into()));
            hub.push(m);
        }
        let mut gift = Message::gift(Platform::Twitch, "u1", "g", "1");
        gift.user_id = Some("u1".into());
        hub.push(gift);
        hub.delete_message(Platform::Twitch, "3");
        hub.delete_user(Platform::Twitch, "u1");
        hub.delete_message(Platform::Twitch, "tidak-ada");
        let store = hub.store();
        assert_eq!(store.chat.len(), 1);
        assert_eq!(store.gifts.len(), 1);
        let mut removed = Vec::new();
        while let Ok(m) = events.try_recv() {
            removed.extend(m.removed.clone());
        }
        assert_eq!(removed, [3, 1, 2]);
    }

    #[test]
    fn connection_notices_are_not_repeated() {
        let hub = Hub::new(Settings::default());
        for _ in 0..3 {
            hub.set_status(Platform::Kick, Status::Connecting);
            hub.set_status(Platform::Kick, Status::Error("x".into()));
        }
        hub.set_status(Platform::Kick, Status::Connected);
        let ok: Vec<bool> = hub.store().notices.iter().map(|n| n.ok).collect();
        assert_eq!(ok, [false, true]);
    }

    #[test]
    fn user_matching_and_cleaning() {
        let list = vec!["Nightbot".to_string(), "kick:x".into(), "".into()];
        assert!(matches_user(&list, Platform::Youtube, "@nightbot"));
        assert!(matches_user(&list, Platform::Kick, "X"));
        assert!(!matches_user(&list, Platform::Twitch, "x"));
        assert!(!matches_user(&list, Platform::Twitch, ""));
        assert_eq!(clean("a\n\u{202e}b", 10), "a b");
        assert_eq!(clean("abcdef", 3), "abc…");
    }
}
