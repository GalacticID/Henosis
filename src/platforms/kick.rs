//! Kick: WebSocket Pusher publik (tidak resmi). ID chatroom bisa diisi manual jika API diblokir.
use super::*;
use crate::hub::Hub;
use crate::model::{Emote, Event, Message, Platform, Status};
use serde_json::{json, Value};
use std::sync::Arc;

const PUSHER: &str = "wss://ws-us2.pusher.com/app/32cbd69e4b950bf97679?protocol=7&client=js&version=8.4.0&flash=false";

pub async fn run(hub: Arc<Hub>, target: String) -> Result<()> {
    let slug = handle(&target)?.to_lowercase();
    let http = http()?;
    let manual = hub.config().kick_chatroom_id.trim().parse::<u64>().ok();
    let info = channel_info(&http, &slug).await.unwrap_or(Value::Null);
    let chatroom = manual
        .or_else(|| info["chatroom"]["id"].as_u64())
        .ok_or("ID chatroom tidak bisa diambil (diblokir Kick?). Isi manual di pengaturan")?;
    let badges = sub_badges(&info);
    if let Some(user) = info["user_id"].as_u64() {
        tokio::spawn(super::emotes::load(
            hub.clone(),
            Platform::Kick,
            user.to_string(),
        ));
    }
    let mut ws = ws_connect(PUSHER).await?;
    let subscribe = json!({ "event": "pusher:subscribe", "data": { "channel": format!("chatrooms.{chatroom}.v2"), "auth": "" } });
    ws_send(&mut ws, subscribe.to_string()).await?;
    // Gift KICKs dikirim di channel terpisah.
    if let Some(id) = info["id"].as_u64() {
        let gifts = json!({ "event": "pusher:subscribe", "data": { "channel": format!("channel_{id}"), "auth": "" } });
        ws_send(&mut ws, gifts.to_string()).await?;
    }

    let mut ping = tokio::time::interval(Duration::from_secs(60));
    let mut viewers = tokio::time::interval(Duration::from_secs(45));
    loop {
        tokio::select! {
            frame = ws_next(&mut ws, Duration::from_secs(150)) => {
                let Some(frame) = frame? else { continue };
                let Ok(v) = serde_json::from_str::<Value>(&frame) else { continue };
                match v["event"].as_str().unwrap_or("") {
                    "pusher:ping" => ws_send(&mut ws, r#"{"event":"pusher:pong","data":{}}"#).await?,
                    "pusher:error" => return Err(format!("pusher: {}", v["data"])),
                    "pusher_internal:subscription_succeeded" => hub.set_status(Platform::Kick, Status::Connected),
                    event => {
                        let data = v["data"].as_str().and_then(|d| serde_json::from_str::<Value>(d).ok());
                        let Some(data) = data else { continue };
                        if event.ends_with("MessageDeletedEvent") {
                            if let Some(id) = data["message"]["id"].as_str() {
                                hub.delete_message(Platform::Kick, id);
                            }
                        } else if event.ends_with("UserBannedEvent") {
                            if let Some(id) = data["user"]["id"].as_u64() {
                                hub.delete_user(Platform::Kick, &id.to_string());
                            }
                        } else if let Some(mut m) = to_message(event, &data) {
                            m.badge = badge_for(&badges, &data["sender"]);
                            hub.push(m);
                        }
                    }
                }
            }
            _ = ping.tick() => ws_send(&mut ws, r#"{"event":"pusher:ping","data":{}}"#).await?,
            _ = viewers.tick() => {
                if hub.config().viewer_counts {
                    if let Ok(v) = channel_info(&http, &slug).await {
                        hub.set_viewers(Platform::Kick, v["livestream"]["viewer_count"].as_u64());
                    }
                } else {
                    hub.set_viewers(Platform::Kick, None);
                }
            }
        }
    }
}

async fn channel_info(http: &reqwest::Client, slug: &str) -> Result<Value> {
    let r = http
        .get(format!("https://kick.com/api/v2/channels/{slug}"))
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(err)?;
    r.error_for_status().map_err(err)?.json().await.map_err(err)
}

/// (bulan minimum, gambar) dari info channel.
fn sub_badges(info: &Value) -> Vec<(u64, String)> {
    let mut list: Vec<(u64, String)> = info["subscriber_badges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| {
            Some((
                b["months"].as_u64()?,
                b["badge_image"]["src"].as_str()?.to_string(),
            ))
        })
        .collect();
    list.sort();
    list
}

fn badge_for(badges: &[(u64, String)], sender: &Value) -> Option<String> {
    let months = sender["identity"]["badges"]
        .as_array()?
        .iter()
        .find(|b| b["type"] == "subscriber")?["count"]
        .as_u64()
        .unwrap_or(1);
    badges
        .iter()
        .rev()
        .find(|(min, _)| *min <= months)
        .map(|(_, url)| url.clone())
}

/// Sub baru, host, dan KICKs. Bentuk datanya tidak didokumentasikan Kick, jadi dibaca longgar.
fn to_event(event: &str, d: &Value) -> Option<Message> {
    let gift = |user: &str, amount: String, note: &str, kind: Event| {
        Some(
            Message::gift(Platform::Kick, user, "", amount)
                .with_note(note)
                .with_event(kind),
        )
    };
    if event.ends_with("SubscriptionEvent") {
        let months = d["months"].as_u64().unwrap_or(1);
        return gift(
            d["username"].as_str()?,
            String::new(),
            &format!("subscribed ({months} bulan)"),
            Event::Member,
        );
    }
    if event.ends_with("StreamHostEvent") {
        let viewers = d["number_viewers"].as_u64().unwrap_or(0).to_string();
        return gift(d["host_username"].as_str()?, viewers, "host", Event::Raid);
    }
    if event.contains("KicksGifted") {
        let amount = d["gift"]["amount"].as_u64()?;
        let name = d["gift"]["name"].as_str().unwrap_or("KICKs");
        let mut m = gift(
            d["sender"]["username"].as_str()?,
            amount.to_string(),
            name,
            Event::Gift,
        )?;
        m.text = d["message"].as_str().unwrap_or_default().to_string();
        m.coins = true;
        return Some(m);
    }
    None
}

fn to_message(event: &str, d: &Value) -> Option<Message> {
    if event.ends_with("GiftedSubscriptionsEvent") {
        let count = d["gifted_usernames"].as_array().map_or(1, Vec::len);
        let user = d["gifter_username"].as_str()?;
        return Some(
            Message::gift(Platform::Kick, user, "", format!("x{count}"))
                .with_note("gifted subscriptions")
                .with_event(Event::Member),
        );
    }
    if !event.ends_with("ChatMessageEvent") {
        return to_event(event, d);
    }
    let sender = &d["sender"];
    let (text, emotes) = read_emotes(d["content"].as_str()?);
    let mut m = Message::new(Platform::Kick, sender["username"].as_str()?, text);
    m.emotes = emotes;
    m.user_id = sender["id"].as_u64().map(|id| id.to_string());
    for badge in sender["identity"]["badges"]
        .as_array()
        .into_iter()
        .flatten()
    {
        match badge["type"].as_str().unwrap_or("") {
            "broadcaster" => (m.roles.owner, m.roles.moderator) = (true, true),
            "moderator" => m.roles.moderator = true,
            "subscriber" | "founder" | "vip" | "og" => m.roles.member = true,
            "verified" => m.roles.verified = true,
            _ => {}
        }
    }
    m.source_id = d["id"].as_str().map(str::to_string);
    Some(m)
}

/// "[emote:123:nama]" menjadi "nama" plus gambar emotenya.
fn read_emotes(s: &str) -> (String, Vec<Emote>) {
    let mut out = String::new();
    let mut emotes: Vec<Emote> = Vec::new();
    let mut rest = s;
    while let Some(i) = rest.find("[emote:") {
        out.push_str(&rest[..i]);
        let Some(end) = rest[i..].find(']') else {
            rest = &rest[i..];
            break;
        };
        if let Some((id, name)) = rest[i + 7..i + end].split_once(':') {
            out.push_str(name);
            let numeric = !id.is_empty() && id.chars().all(|c| c.is_ascii_digit());
            if numeric && !name.is_empty() && !emotes.iter().any(|e| e.code == name) {
                emotes.push(Emote {
                    code: name.into(),
                    url: format!("https://files.kick.com/emotes/{id}/fullsize"),
                    word: false,
                });
            }
        }
        rest = &rest[i + end + 1..];
    }
    out.push_str(rest);
    (out, emotes)
}

#[cfg(test)]
mod tests {
    #[test]
    fn events_and_badges() {
        use serde_json::json;
        let m = super::to_message(
            "KicksGifted",
            &json!({"sender": {"username": "a"}, "gift": {"amount": 5, "name": "Rocket"}}),
        )
        .unwrap();
        assert!(m.coins);
        assert_eq!(m.amount.as_deref(), Some("5"));
        let badges = super::sub_badges(&json!({"subscriber_badges": [
            {"months": 3, "badge_image": {"src": "b"}}, {"months": 1, "badge_image": {"src": "a"}}]}));
        let sender = json!({"identity": {"badges": [{"type": "subscriber", "count": 4}]}});
        assert_eq!(super::badge_for(&badges, &sender).as_deref(), Some("b"));
    }

    #[test]
    fn emotes() {
        let (text, list) = super::read_emotes("a [emote:1:KEKW] b");
        assert_eq!(text, "a KEKW b");
        assert_eq!(list[0].url, "https://files.kick.com/emotes/1/fullsize");
        assert_eq!(super::read_emotes("[emote:rusak").0, "[emote:rusak");
    }
}
