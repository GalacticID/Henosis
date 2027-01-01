//! TikTok LIVE lewat crate `piratetok-live-rs` (0BSD, tidak resmi, tanpa server tanda tangan).
use super::*;
use crate::hub::Hub;
use crate::model::{Emote, Message, Platform, Status};
use piratetok_live_rs::structs::proto::{EmoteData, Image};
use piratetok_live_rs::structs::TikTokLiveEvent as Event;
use piratetok_live_rs::TikTokLive;
use std::sync::Arc;
use std::time::Duration;

pub async fn run(hub: Arc<Hub>, target: String) -> Result<()> {
    let name = handle(&target)?;
    let login = hub.config().tiktok_login;
    let mut builder = TikTokLive::builder(&name)
        .language("id")
        .region("ID")
        // Bawaan 5 kali percobaan terlalu cepat menyerah saat jaringan naik-turun.
        .max_retries(30)
        .stale_timeout(Duration::from_secs(120));
    if login.enabled {
        if let Some(cookies) = cookies(&login.session, &login.idc) {
            builder = builder.cookies(cookies);
        }
    }
    let mut stream = builder.connect().await.map_err(err)?;
    loop {
        let event = stream.next_event().await.map_err(err)?;
        // "Connected" dari pustaka muncul sebelum websocket tersambung, jadi status baru
        // hijau setelah ada data sungguhan.
        if matches!(
            event,
            Event::Member(_) | Event::Like(_) | Event::Gift(_) | Event::RoomUserSeq(_)
        ) {
            hub.set_status(Platform::Tiktok, Status::Connected);
        }
        match event {
            Event::Reconnecting { .. } => {
                hub.log("TikTok: sambungan putus, mencoba lagi");
                hub.set_status(Platform::Tiktok, Status::Connecting);
            }
            Event::Disconnected => return Err("terputus".into()),
            Event::LiveEnded(_) => return Err("live berakhir".into()),
            Event::Chat(c) => {
                hub.set_status(Platform::Tiktok, Status::Connected);
                let Some(user) = c.user else { continue };
                let (text, emotes) = with_emotes(&c.comment, &c.emotes);
                let mut m = Message::new(Platform::Tiktok, &user.nickname, shortcodes(&text));
                m.emotes = emotes;
                m.user_id = Some(user.user_id.to_string());
                m.roles.verified = user.verified;
                m.roles.member = user.is_subscribe;
                m.roles.moderator = user
                    .user_attr
                    .as_ref()
                    .is_some_and(|a| a.is_admin || a.is_super_admin);
                if let Some(id) = &c.user_identity {
                    m.roles.moderator |= id.is_moderator_of_anchor;
                    m.roles.member |= id.is_subscriber_of_anchor;
                    m.roles.owner = id.is_anchor;
                }
                m.source_id = c
                    .common
                    .as_ref()
                    .map(|c| c.msg_id.to_string())
                    .filter(|id| id != "0");
                hub.push(m);
            }
            // Gift combo dikirim berkali-kali; catat hanya saat rangkaian selesai.
            Event::Gift(g) if g.is_streak_over() => {
                let Some(user) = &g.user else { continue };
                let (gift, diamonds) = g
                    .gift_details
                    .as_ref()
                    .map_or(("Gift", 0), |d| (d.gift_name.as_str(), d.diamond_count));
                let count = g.repeat_count.max(1);
                let text = format!("{gift} x{count}");
                // Nilai "diamond" di protokol sama dengan harga koin yang dibayar penonton.
                let amount = if diamonds > 0 {
                    g.diamond_total().to_string()
                } else {
                    String::new()
                };
                let mut m =
                    Message::gift(Platform::Tiktok, &user.nickname, "", amount).with_note(text);
                m.image = g
                    .gift_details
                    .as_ref()
                    .and_then(|d| image_url(d.gift_image.as_ref()));
                m.user_id = Some(user.user_id.to_string());
                m.roles.verified = user.verified;
                m.coins = diamonds > 0;
                m.source_id = g
                    .common
                    .as_ref()
                    .map(|c| c.msg_id.to_string())
                    .filter(|id| id != "0");
                hub.push(m);
            }
            // Stiker/emote channel dikirim sebagai pesan tersendiri.
            Event::EmoteChat(c) => {
                let Some(user) = c.user else { continue };
                let (text, emotes) = with_emotes("", &c.emote_list);
                if emotes.is_empty() {
                    continue;
                }
                let mut m = Message::new(Platform::Tiktok, &user.nickname, text);
                m.emotes = emotes;
                m.user_id = Some(user.user_id.to_string());
                m.source_id = c
                    .common
                    .as_ref()
                    .map(|c| c.msg_id.to_string())
                    .filter(|id| id != "0");
                hub.push(m);
            }
            Event::SubNotify(s) => {
                let Some(user) = s.sender else { continue };
                let text = format!("subscribed ({} bulan)", s.sub_month.max(1));
                let m = Message::gift(Platform::Tiktok, &user.nickname, "", "")
                    .with_note(text)
                    .with_event(crate::model::Event::Member);
                hub.push(m);
            }
            Event::ImDelete(d) => {
                for id in d.delete_msg_ids_list {
                    hub.delete_message(Platform::Tiktok, &id.to_string());
                }
                for id in d.delete_user_ids_list {
                    hub.delete_user(Platform::Tiktok, &id.to_string());
                }
            }
            Event::RoomUserSeq(r) => {
                let show = hub.config().viewer_counts;
                hub.set_viewers(
                    Platform::Tiktok,
                    show.then_some(r.viewer_count.max(0) as u64),
                );
            }
            _ => {}
        }
    }
}

fn image_url(image: Option<&Image>) -> Option<String> {
    image?.url_list.first().cloned()
}

/// Cookie sesi untuk websocket. Karakter pemisah header ditolak.
fn cookies(session: &str, idc: &str) -> Option<String> {
    let safe = |v: &str| {
        !v.is_empty()
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_%".contains(c))
    };
    if !safe(session) {
        return None;
    }
    let mut out = format!("sessionid={session}; sessionid_ss={session}; sid_tt={session}");
    if safe(idc) {
        out.push_str(&format!("; tt-target-idc={idc}"));
    }
    Some(out)
}

/// Kode emoji bawaan TikTok ("[thumb]") menjadi emoji Unicode terdekat.
const SHORTCODES: &[(&str, &str)] = &[
    ("smile", "🙂"),
    ("happy", "😄"),
    ("angry", "😠"),
    ("cry", "😢"),
    ("embarrassed", "😳"),
    ("surprised", "😮"),
    ("wronged", "🥺"),
    ("shout", "😫"),
    ("flushed", "😳"),
    ("yummy", "😋"),
    ("complacent", "😌"),
    ("drool", "🤤"),
    ("scream", "😱"),
    ("weep", "😭"),
    ("speechless", "😶"),
    ("funnyface", "😜"),
    ("laughwithtears", "😂"),
    ("wicked", "😏"),
    ("facewithrollingeyes", "🙄"),
    ("sulk", "😒"),
    ("thinking", "🤔"),
    ("lovely", "🥰"),
    ("greedy", "🤑"),
    ("wow", "🤩"),
    ("joyful", "😁"),
    ("hehe", "😆"),
    ("slap", "🤕"),
    ("tears", "🥲"),
    ("stun", "😵"),
    ("cute", "😊"),
    ("blink", "😉"),
    ("disdain", "😒"),
    ("astonish", "😲"),
    ("rage", "😡"),
    ("cool", "😎"),
    ("excited", "🤗"),
    ("proud", "😤"),
    ("smileface", "😊"),
    ("evil", "😈"),
    ("angel", "😇"),
    ("laugh", "😆"),
    ("pride", "😌"),
    ("nap", "😴"),
    ("loveface", "😍"),
    ("awkward", "😅"),
    ("shock", "😨"),
    ("thumb", "👍"),
    ("heart", "❤️"),
    // Nama lain yang dikirim sebagian aplikasi TikTok.
    ("laughcry", "😂"),
    ("joy", "😂"),
    ("lol", "😂"),
    ("sob", "😭"),
    ("crying", "😭"),
    ("loudcry", "😭"),
    ("sad", "😞"),
    ("love", "😍"),
    ("kiss", "😘"),
    ("blush", "😊"),
    ("shy", "😳"),
    ("sweat", "😅"),
    ("smirk", "😏"),
    ("sleepy", "😴"),
    ("sick", "🤢"),
    ("shocked", "😨"),
    ("like", "👍"),
    ("ok", "👌"),
    ("clap", "👏"),
    ("pray", "🙏"),
    ("fire", "🔥"),
    ("rose", "🌹"),
    ("gift", "🎁"),
    ("party", "🥳"),
];

fn shortcodes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('[') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let found = rest.find(']').and_then(|end| {
            let name = rest[1..end].to_ascii_lowercase();
            let emoji = SHORTCODES.iter().find(|(n, _)| *n == name)?.1;
            Some((emoji, end + 1))
        });
        match found {
            Some((emoji, len)) => {
                out.push_str(emoji);
                rest = &rest[len..];
            }
            None => {
                out.push('[');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Posisi dari TikTok dihitung dalam unit UTF-16 (emoji = 2), ubah ke indeks karakter.
fn char_index(text: &str, utf16: usize) -> usize {
    let mut units = 0;
    for (i, c) in text.chars().enumerate() {
        if units >= utf16 {
            return i;
        }
        units += c.len_utf16();
    }
    text.chars().count()
}

/// Sisipkan penanda emote ke teks pada posisinya (indeks karakter).
fn with_emotes(comment: &str, list: &[EmoteData]) -> (String, Vec<Emote>) {
    let mut chars: Vec<char> = comment.chars().collect();
    let mut found: Vec<(usize, Emote)> = list
        .iter()
        .filter_map(|e| {
            let detail = e.emote.as_ref()?;
            let url = image_url(detail.image.as_ref())?;
            let code = format!("[e{}]", detail.emote_id);
            let at = char_index(comment, usize::try_from(e.place_in_comment).unwrap_or(0));
            Some((
                at,
                Emote {
                    code,
                    url,
                    word: false,
                },
            ))
        })
        .collect();
    // Dari belakang supaya posisi sebelumnya tidak bergeser.
    found.sort_by_key(|f| std::cmp::Reverse(f.0));
    let mut emotes: Vec<Emote> = Vec::new();
    for (at, emote) in found {
        let at = at.min(chars.len());
        chars.splice(at..at, emote.code.chars());
        if !emotes.iter().any(|e| e.code == emote.code) {
            emotes.push(emote);
        }
    }
    (chars.into_iter().collect(), emotes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shortcodes_positions_and_cookies() {
        assert_eq!(
            super::shortcodes("ok [thumb][x] [Smile] ["),
            "ok 👍[x] 🙂 ["
        );
        assert_eq!(super::char_index("😀ab", 3), 2);
        assert_eq!(super::char_index("ab", 9), 2);
        assert!(super::cookies("a;b", "").is_none());
        assert!(super::cookies("abc123", "x\r\n")
            .unwrap()
            .ends_with("sid_tt=abc123"));
    }
}
