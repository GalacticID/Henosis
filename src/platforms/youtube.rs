//! YouTube: endpoint web live chat (InnerTube). Tanpa API key pribadi dan tanpa kuota, tapi tidak resmi.
use super::*;
use crate::hub::Hub;
use crate::model::{Emote, Event, Message, Platform, Status};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

const WEB: &str = "https://www.youtube.com";

/// Penonton siaran utama dan siaran kedua; `u64::MAX` = belum diketahui.
type Viewers = Arc<[AtomicU64; 2]>;

fn report_viewers(hub: &Hub, viewers: &Viewers, slot: usize, n: u64) {
    viewers[slot].store(n, Ordering::Relaxed);
    let total = viewers
        .iter()
        .map(|v| v.load(Ordering::Relaxed))
        .filter(|v| *v != u64::MAX)
        .sum();
    hub.set_viewers(Platform::Youtube, Some(total));
}

/// Tugas tambahan ikut berhenti saat koneksi utama berhenti.
struct StopOnDrop(tokio::task::JoinHandle<()>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub async fn run(hub: Arc<Hub>, target: String) -> Result<()> {
    let http = http()?;
    let video = find_video(&http, &target).await?;
    let viewers: Viewers = Arc::new([AtomicU64::new(u64::MAX), AtomicU64::new(u64::MAX)]);
    let shorts = hub.config().youtube_shorts;
    let _second = shorts.enabled.then(|| {
        StopOnDrop(tokio::spawn(second_stream(
            hub.clone(),
            http.clone(),
            (target.clone(), shorts.target),
            video.clone(),
            viewers.clone(),
        )))
    });
    let providers = hub.config().emote_providers;
    if providers.seventv || providers.bttv {
        let (hub, http, video) = (hub.clone(), http.clone(), video.clone());
        tokio::spawn(async move {
            // ID channel hanya ada di halaman video.
            let Ok(page) = get(&http, &format!("{WEB}/watch?v={video}")).await else {
                return;
            };
            if let Some(id) = quoted(&page, "\"channelId\":\"") {
                super::emotes::load(hub, Platform::Youtube, id.to_string()).await;
            }
        });
    }
    chat(&hub, &http, &video, &viewers, 0).await
}

/// Siaran kedua (Shorts) untuk live ganda. Gagal di sini tidak memutus siaran utama.
async fn second_stream(
    hub: Arc<Hub>,
    http: reqwest::Client,
    (channel, manual): (String, String),
    primary: String,
    viewers: Viewers,
) {
    loop {
        let found = if manual.trim().is_empty() {
            other_live(&http, &channel, &primary).await
        } else {
            find_video(&http, &manual).await
        };
        match found {
            Ok(video) if video != primary => {
                hub.log(&format!("YouTube: siaran kedua {video} disambungkan"));
                if let Err(e) = chat(&hub, &http, &video, &viewers, 1).await {
                    hub.log(&format!("YouTube (siaran kedua): {e}"));
                }
                viewers[1].store(u64::MAX, Ordering::Relaxed);
            }
            Ok(_) => hub.log("YouTube: siaran kedua sama dengan siaran utama"),
            Err(e) => hub.log(&format!("YouTube (siaran kedua): {e}")),
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

/// Cari siaran live lain di tab "Live" channel yang sama.
async fn other_live(http: &reqwest::Client, channel: &str, primary: &str) -> Result<String> {
    let name = handle(channel.trim().trim_end_matches("/live"))
        .map_err(|_| "isi ID/URL siaran Shorts, atau pakai @handle sebagai tujuan utama")?;
    let path = if name.len() == 24 && name.starts_with("UC") {
        format!("channel/{name}")
    } else {
        format!("@{name}")
    };
    let page = get(http, &format!("{WEB}/{path}/streams")).await?;
    let data = initial_data(&page).ok_or("daftar siaran tidak dikenali")?;
    let mut live = Vec::new();
    live_videos(&data, &mut live);
    live.into_iter()
        .find(|id| id != primary)
        .ok_or_else(|| "tidak ada siaran kedua yang sedang live".into())
}

fn live_videos(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (key, child) in map {
                let id = match key.as_str() {
                    "videoRenderer" | "gridVideoRenderer" => child["videoId"].as_str(),
                    "lockupViewModel" => child["contentId"].as_str(),
                    _ => None,
                };
                match id {
                    Some(id) => {
                        let text = child.to_string();
                        if [
                            "\"style\":\"LIVE\"",
                            "LIVE_NOW",
                            "BADGE_STYLE_LIVE",
                            "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE",
                        ]
                        .iter()
                        .any(|mark| text.contains(mark))
                        {
                            out.push(id.to_string());
                        }
                    }
                    None => live_videos(child, out),
                }
            }
        }
        Value::Array(list) => list.iter().for_each(|c| live_videos(c, out)),
        _ => {}
    }
}

async fn chat(
    hub: &Arc<Hub>,
    http: &reqwest::Client,
    video: &str,
    viewers: &Viewers,
    slot: usize,
) -> Result<()> {
    let page = get(http, &format!("{WEB}/live_chat?is_popout=1&v={video}")).await?;
    let key = quoted(&page, "\"INNERTUBE_API_KEY\":\"")
        .ok_or("halaman chat tidak dikenali")?
        .to_string();
    let version = quoted(&page, "\"INNERTUBE_CLIENT_VERSION\":\"")
        .ok_or("versi klien tidak ditemukan")?
        .to_string();
    let data =
        initial_data(&page).ok_or("live chat tidak tersedia (video tidak live atau chat mati)")?;
    let renderer = &data["contents"]["liveChatRenderer"];
    // Pilih "Semua chat", bukan "Chat teratas".
    let all = &renderer["header"]["liveChatHeaderRenderer"]["viewSelector"]
        ["sortFilterSubMenuRenderer"]["subMenuItems"][1];
    let mut continuation = all["continuation"]["reloadContinuationData"]["continuation"]
        .as_str()
        .map(str::to_string)
        .or_else(|| next_continuation(renderer).map(|c| c.0))
        .ok_or("live chat tidak aktif")?;

    let context = json!({ "client": { "clientName": "WEB", "clientVersion": version } });
    let mut viewers_due = tokio::time::Instant::now();
    let mut first = true;
    let mut failures = 0;
    loop {
        if tokio::time::Instant::now() >= viewers_due {
            viewers_due += Duration::from_secs(30);
            if hub.config().viewer_counts {
                let body = json!({ "context": context, "videoId": video });
                if let Ok(v) = post(
                    http,
                    &format!("{WEB}/youtubei/v1/updated_metadata?key={key}"),
                    &body,
                )
                .await
                {
                    if let Some(n) = viewer_count(&v) {
                        report_viewers(hub, viewers, slot, n);
                    }
                }
            } else {
                hub.set_viewers(Platform::Youtube, None);
            }
        }
        let body = json!({ "context": context, "continuation": continuation });
        let response = match post(
            http,
            &format!("{WEB}/youtubei/v1/live_chat/get_live_chat?key={key}"),
            &body,
        )
        .await
        {
            Ok(r) => r,
            Err(e) => {
                failures += 1;
                if failures >= 3 {
                    return Err(e);
                }
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        };
        failures = 0;
        let chat = &response["continuationContents"]["liveChatContinuation"];
        let Some((next, wait_ms)) = next_continuation(chat) else {
            return Err("live chat berakhir".into());
        };
        continuation = next;
        if slot == 0 {
            hub.set_status(Platform::Youtube, Status::Connected);
        }
        let actions = chat["actions"].as_array().map_or(&[][..], Vec::as_slice);
        for mut m in parse_actions(actions) {
            m.backlog = first;
            hub.push(m);
        }
        for d in parse_deletions(actions) {
            match d {
                Deletion::Message(id) => hub.delete_message(Platform::Youtube, &id),
                Deletion::Author(id) => hub.delete_user(Platform::Youtube, &id),
            }
        }
        first = false;
        tokio::time::sleep(Duration::from_millis(wait_ms.clamp(1000, 5000))).await;
    }
}

/// Terima ID video, URL video, @handle, atau ID channel (UC…).
async fn find_video(http: &reqwest::Client, target: &str) -> Result<String> {
    let t = target.trim();
    let is_id = |s: &str| {
        s.len() == 11
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    for marker in ["watch?v=", "youtu.be/", "/live/", "/shorts/", "&v="] {
        if let Some((_, rest)) = t.split_once(marker) {
            let id: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect();
            if is_id(&id) {
                return Ok(id);
            }
        }
    }
    // ID video polos selalu mengandung campuran; handle tanpa "@" tetap dicoba sebagai handle.
    if is_id(t) && t.chars().any(|c| c.is_ascii_digit() || c == '-') {
        return Ok(t.to_string());
    }
    let name = handle(t.trim_end_matches("/live"))?;
    let path = if name.len() == 24 && name.starts_with("UC") {
        format!("channel/{name}")
    } else {
        format!("@{name}")
    };
    let page = get(http, &format!("{WEB}/{path}/live")).await?;
    quoted(
        &page,
        "<link rel=\"canonical\" href=\"https://www.youtube.com/watch?v=",
    )
    .filter(|id| is_id(id))
    .map(str::to_string)
    .ok_or_else(|| "channel tidak sedang live".into())
}

async fn get(http: &reqwest::Client, url: &str) -> Result<String> {
    // Cookie SOCS melewati halaman persetujuan cookie di sebagian negara.
    let r = http
        .get(url)
        .header("Cookie", "SOCS=CAI")
        .header("Accept-Language", "en")
        .send()
        .await
        .map_err(err)?;
    r.error_for_status().map_err(err)?.text().await.map_err(err)
}

async fn post(http: &reqwest::Client, url: &str, body: &Value) -> Result<Value> {
    let r = http.post(url).json(body).send().await.map_err(err)?;
    r.error_for_status().map_err(err)?.json().await.map_err(err)
}

fn quoted<'a>(page: &'a str, marker: &str) -> Option<&'a str> {
    page.split_once(marker)?.1.split_once('"').map(|p| p.0)
}

fn initial_data(page: &str) -> Option<Value> {
    let start = page.find("ytInitialData")?;
    let json = &page[start + page[start..].find('{')?..];
    serde_json::Deserializer::from_str(json)
        .into_iter::<Value>()
        .next()?
        .ok()
}

fn next_continuation(chat: &Value) -> Option<(String, u64)> {
    let c = &chat["continuations"][0];
    [
        "invalidationContinuationData",
        "timedContinuationData",
        "reloadContinuationData",
    ]
    .iter()
    .find_map(|k| {
        let token = c[k]["continuation"].as_str()?;
        Some((
            token.to_string(),
            c[k]["timeoutMs"].as_u64().unwrap_or(3000),
        ))
    })
}

fn viewer_count(v: &Value) -> Option<u64> {
    v["actions"].as_array()?.iter().find_map(|a| {
        let r = &a["updateViewershipAction"]["viewCount"]["videoViewCountRenderer"];
        let raw = r["originalViewCount"]
            .as_str()
            .map(str::to_string)
            .or_else(|| Some(runs(&r["viewCount"])))?;
        raw.chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
            .parse()
            .ok()
    })
}

/// Gabungkan teks "runs" (teks biasa + emoji).
fn runs(v: &Value) -> String {
    rich(v).0
}

/// Gambar ukuran terbesar dari daftar `{url}`.
fn thumbnail(list: &Value) -> Option<String> {
    let url = list.as_array()?.last()?["url"].as_str()?;
    Some(if url.starts_with("//") {
        format!("https:{url}")
    } else {
        url.to_string()
    })
}

/// Teks beserta emote khusus channel yang perlu digambar.
fn rich(v: &Value) -> (String, Vec<Emote>) {
    let mut emotes: Vec<Emote> = Vec::new();
    if let Some(s) = v["simpleText"].as_str() {
        return (s.to_string(), emotes);
    }
    let text = v["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            r["text"].as_str().map(str::to_string).unwrap_or_else(|| {
                let e = &r["emoji"];
                if e["isCustomEmoji"].as_bool() != Some(true) {
                    return e["emojiId"].as_str().unwrap_or("").to_string();
                }
                let code = e["shortcuts"][0].as_str().unwrap_or("").to_string();
                if let Some(url) = thumbnail(&e["image"]["thumbnails"]) {
                    if !code.is_empty() && !emotes.iter().any(|x| x.code == code) {
                        emotes.push(Emote {
                            word: false,
                            code: code.clone(),
                            url,
                        });
                    }
                }
                code
            })
        })
        .collect();
    (text, emotes)
}

#[derive(Debug, PartialEq)]
pub enum Deletion {
    Message(String),
    Author(String),
}

pub fn parse_deletions(actions: &[Value]) -> Vec<Deletion> {
    actions
        .iter()
        .filter_map(|a| {
            let by_message = ["markChatItemAsDeletedAction", "removeChatItemAction"]
                .iter()
                .find_map(|k| a[*k]["targetItemId"].as_str());
            if let Some(id) = by_message {
                return Some(Deletion::Message(id.to_string()));
            }
            [
                "markChatItemsByAuthorAsDeletedAction",
                "removeChatItemByAuthorAction",
            ]
            .iter()
            .find_map(|k| a[*k]["externalChannelId"].as_str())
            .map(|id| Deletion::Author(id.to_string()))
        })
        .collect()
}

pub fn parse_actions(actions: &[Value]) -> Vec<Message> {
    actions
        .iter()
        .filter_map(|a| to_message(&a["addChatItemAction"]["item"]))
        .collect()
}

/// Teks pada format "view model" baru: bisa string, `{content}`, atau runs.
fn view_text(v: &Value) -> String {
    v.as_str()
        .or_else(|| v["content"].as_str())
        .map_or_else(|| runs(v), str::to_string)
}

/// Angka tepat sebelum kata "Jewel".
fn jewels(text: &str) -> Option<String> {
    let before = &text[..text.find("Jewel")?];
    let number = before.split_whitespace().next_back()?;
    number
        .chars()
        .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
        .then(|| number.to_string())
}

/// Gift berbayar "Jewels" (format baru YouTube).
fn jewel_gift(r: &Value) -> Option<Message> {
    let user = view_text(&r["authorName"]);
    let mut text = view_text(&r["text"]);
    if text.is_empty() {
        text = view_text(&r["content"]);
    }
    if text.is_empty() {
        text = view_text(&r["giftImageA11yLabel"]);
    }
    if user.is_empty() && text.is_empty() {
        return None;
    }
    // "sent Heart for 10 Jewels": harganya dipisah ke label supaya terlihat dan bisa disembunyikan.
    let jewels = jewels(&text).or_else(|| jewels(&view_text(&r["giftImageA11yLabel"])));
    let note = match (jewels.as_ref(), text.rsplit_once(" for ")) {
        (Some(_), Some((what, price))) if price.contains("Jewel") => what,
        _ => text.as_str(),
    };
    let amount = jewels.clone().unwrap_or_default();
    let mut m = Message::gift(Platform::Youtube, author(&user), "", amount).with_note(note.trim());
    m.coins = jewels.is_some();
    m.image = thumbnail(&r["giftImage"]["sources"]);
    m.source_id = r["id"].as_str().map(str::to_string);
    m.user_id = r["authorExternalChannelId"].as_str().map(str::to_string);
    Some(m)
}

/// Nama tampil tanpa "@" dari handle YouTube.
fn author(name: &str) -> &str {
    let name = name.trim();
    name.strip_prefix('@').unwrap_or(name)
}

fn to_message(item: &Value) -> Option<Message> {
    let (kind, r) = item.as_object()?.iter().next()?;
    if kind == "giftMessageViewModel" {
        return jewel_gift(r);
    }
    let name = runs(&r["authorName"]);
    let user = author(&name);
    let (text, emotes) = rich(&r["message"]);
    let mut m = match kind.as_str() {
        "liveChatTextMessageRenderer" => Message::new(Platform::Youtube, user, text),
        "liveChatPaidMessageRenderer" => Message::gift(
            Platform::Youtube,
            user,
            text,
            runs(&r["purchaseAmountText"]),
        )
        .with_event(Event::SuperChat),
        "liveChatPaidStickerRenderer" => {
            let mut m = Message::gift(Platform::Youtube, user, "", runs(&r["purchaseAmountText"]))
                .with_note("Super Sticker")
                .with_event(Event::SuperChat);
            m.image = thumbnail(&r["sticker"]["thumbnails"]);
            m
        }
        "liveChatMembershipItemRenderer" => {
            let head = runs(&r["headerSubtext"]);
            Message::gift(Platform::Youtube, user, text, "")
                .with_note(head)
                .with_event(Event::Member)
        }
        "liveChatSponsorshipsGiftPurchaseAnnouncementRenderer" => {
            let h = &r["header"]["liveChatSponsorshipsHeaderRenderer"];
            let mut m = Message::gift(Platform::Youtube, author(&runs(&h["authorName"])), "", "")
                .with_note(runs(&h["primaryText"]))
                .with_event(Event::Member);
            apply_badges(&mut m, &h["authorBadges"]);
            m.image = thumbnail(&h["image"]["thumbnails"]);
            m.source_id = r["id"].as_str().map(str::to_string);
            return Some(m);
        }
        _ => return None,
    };
    m.emotes = emotes;
    apply_badges(&mut m, &r["authorBadges"]);
    m.source_id = r["id"].as_str().map(str::to_string);
    m.user_id = r["authorExternalChannelId"].as_str().map(str::to_string);
    Some(m)
}

fn apply_badges(m: &mut Message, badges: &Value) {
    for b in badges.as_array().into_iter().flatten() {
        let b = &b["liveChatAuthorBadgeRenderer"];
        match b["icon"]["iconType"].as_str() {
            Some("OWNER") => (m.roles.owner, m.roles.moderator) = (true, true),
            Some("MODERATOR") => m.roles.moderator = true,
            Some("VERIFIED") => m.roles.verified = true,
            _ if b.get("customThumbnail").is_some() => {
                m.roles.member = true;
                m.badge = thumbnail(&b["customThumbnail"]["thumbnails"]);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_superchat_with_badges_and_initial_data() {
        let item = json!({"liveChatPaidMessageRenderer": {
            "id": "1", "authorName": {"simpleText": "Sari"},
            "purchaseAmountText": {"simpleText": "IDR 50,000"},
            "message": {"runs": [{"text": "semangat "}, {"emoji": {"emojiId": "🔥"}}]},
            "authorBadges": [{"liveChatAuthorBadgeRenderer": {"icon": {"iconType": "MODERATOR"}}},
                             {"liveChatAuthorBadgeRenderer": {"customThumbnail": {}}}]
        }});
        let m = to_message(&item).unwrap();
        assert_eq!(m.text, "semangat 🔥");
        assert_eq!(m.amount.as_deref(), Some("IDR 50,000"));
        assert!(m.roles.moderator && m.roles.member);
        assert!(to_message(&Value::Null).is_none());
        let page = r#"<script>window["ytInitialData"] = {"a":"};"};</script>"#;
        assert_eq!(initial_data(page).unwrap()["a"], "};");
    }

    #[test]
    fn custom_emoji_badge_gift_and_deletions() {
        let item = json!({"liveChatTextMessageRenderer": {
            "id": "m1", "authorExternalChannelId": "UCa", "authorName": {"simpleText": "A"},
            "message": {"runs": [{"text": "hai "}, {"emoji": {"isCustomEmoji": true, "emojiId": "UC/x",
                "shortcuts": [":wave:"], "image": {"thumbnails": [{"url": "https://yt3.ggpht.com/w"}]}}}]},
            "authorBadges": [{"liveChatAuthorBadgeRenderer": {"customThumbnail":
                {"thumbnails": [{"url": "//yt3.ggpht.com/b"}]}}}]
        }});
        let m = to_message(&item).unwrap();
        assert_eq!(m.text, "hai :wave:");
        assert_eq!(m.emotes[0].code, ":wave:");
        assert_eq!(m.badge.as_deref(), Some("https://yt3.ggpht.com/b"));

        let gift = json!({"giftMessageViewModel": {"id": "g1", "authorName": {"content": "B "},
            "text": {"content": "sent Heart for 10 Jewels"},
            "giftImage": {"sources": [{"url": "https://yt3.ggpht.com/h"}]}}});
        let g = to_message(&gift).unwrap();
        assert_eq!((g.user.as_str(), g.kind), ("B", crate::model::Kind::Gift));
        assert!(g.image.is_some());
        assert_eq!((g.amount.as_deref(), g.coins), (Some("10"), true));
        assert_eq!(g.note, "sent Heart");
        assert_eq!(jewels("no price"), None);

        let streams = json!({"a": [
            {"videoRenderer": {"videoId": "old", "badge": "none"}},
            {"videoRenderer": {"videoId": "vertical0001", "thumbnailOverlays": [{"x": {"style": "LIVE"}}]}},
            {"lockupViewModel": {"contentId": "wide00000001", "b": {"badgeStyle": "THUMBNAIL_OVERLAY_BADGE_STYLE_LIVE"}}},
        ]});
        let mut live = Vec::new();
        live_videos(&streams, &mut live);
        assert_eq!(live, ["vertical0001", "wide00000001"]);

        let actions = [
            json!({"markChatItemAsDeletedAction": {"targetItemId": "m1"}}),
            json!({"removeChatItemByAuthorAction": {"externalChannelId": "UCa"}}),
        ];
        assert_eq!(
            parse_deletions(&actions),
            [
                Deletion::Message("m1".into()),
                Deletion::Author("UCa".into())
            ]
        );
    }
}
