//! Twitch: IRC anonim lewat WebSocket (gratis, tanpa akun). Penonton dari GQL publik (tidak resmi).
use super::*;
use crate::hub::Hub;
use crate::model::{Emote, Event, Message, Platform, Status};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub async fn run(hub: Arc<Hub>, target: String) -> Result<()> {
    let channel = handle(&target)?.to_lowercase();
    let mut ws = ws_connect("wss://irc-ws.chat.twitch.tv:443").await?;
    ws_send(&mut ws, "CAP REQ :twitch.tv/tags twitch.tv/commands").await?;
    ws_send(
        &mut ws,
        format!("NICK justinfan{}", rand::random_range(10000..99999u32)),
    )
    .await?;
    ws_send(&mut ws, format!("JOIN #{channel}")).await?;

    let http = http()?;
    let mut ping = tokio::time::interval(Duration::from_secs(60));
    let mut viewers = tokio::time::interval(Duration::from_secs(30));
    let mut last_data = tokio::time::Instant::now();
    let mut warned = false;
    let mut loaded = false;
    let badges: Arc<OnceLock<HashMap<String, String>>> = Arc::default();
    loop {
        tokio::select! {
            frame = ws_next(&mut ws, Duration::from_secs(200)) => {
                for line in frame?.iter().flat_map(|f| f.split("\r\n")) {
                    last_data = tokio::time::Instant::now();
                    let Some(line) = parse(line) else { continue };
                    match line.command {
                        "PING" => ws_send(&mut ws, "PONG :tmi.twitch.tv").await?,
                        "RECONNECT" => return Err("server meminta sambung ulang".into()),
                        "ROOMSTATE" => {
                            hub.set_status(Platform::Twitch, Status::Connected);
                            // ROOMSTATE juga dikirim saat mode chat berubah; muat sekali saja.
                            if let Some(id) = line.tags.get("room-id").filter(|_| !loaded) {
                                loaded = true;
                                tokio::spawn(super::emotes::load(hub.clone(), Platform::Twitch, id.clone()));
                                let (http, channel, badges) = (http.clone(), channel.clone(), badges.clone());
                                tokio::spawn(async move {
                                    let found = sub_badges(&http, &channel).await.unwrap_or_default();
                                    let _ = badges.set(found);
                                });
                            }
                        }
                        "PRIVMSG" | "USERNOTICE" => {
                            let mut m = to_message(&line);
                            let version = line.tags.get("badges").and_then(|b| {
                                b.split(',').find_map(|b| b.strip_prefix("subscriber/"))
                            });
                            if let Some(url) = version.and_then(|v| badges.get()?.get(v)) {
                                m.badge = Some(url.clone());
                            }
                            hub.push(m);
                        }
                        "CLEARMSG" => {
                            if let Some(id) = line.tags.get("target-msg-id") {
                                hub.delete_message(Platform::Twitch, id);
                            }
                        }
                        // Ban/timeout satu orang (tanpa target = /clear seluruh chat).
                        "CLEARCHAT" => {
                            if let Some(id) = line.tags.get("target-user-id") {
                                hub.delete_user(Platform::Twitch, id);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ = ping.tick() => {
                if last_data.elapsed() > Duration::from_secs(180) {
                    return Err("tidak ada balasan".into());
                }
                ws_send(&mut ws, "PING :henosis").await?;
            }
            _ = viewers.tick() => {
                if hub.config().viewer_counts {
                    // Kegagalan penonton tidak boleh memutus chat.
                    match viewers_with_fallback(&http, &channel).await {
                        Ok(n) => hub.set_viewers(Platform::Twitch, n),
                        Err(e) => {
                            if !warned {
                                warned = true;
                                hub.log(&format!("Twitch: jumlah penonton gagal diambil: {e}"));
                            }
                        }
                    }
                } else {
                    hub.set_viewers(Platform::Twitch, None);
                }
            }
        }
    }
}

/// GQL publik dulu; jika ditolak, pakai layanan pihak ketiga decapi.me.
/// Gambar badge subscriber milik channel, per versi badge.
async fn sub_badges(http: &reqwest::Client, channel: &str) -> Result<HashMap<String, String>> {
    let query = format!(
        "query{{user(login:\"{channel}\"){{broadcastBadges{{setID version imageURL(size:DOUBLE)}}}}}}"
    );
    let v: serde_json::Value = http
        .post("https://gql.twitch.tv/gql")
        .header("Client-ID", "kimne78kx3ncx6brgo4mv6wki5h1ko")
        .json(&serde_json::json!({ "query": query }))
        .send()
        .await
        .map_err(err)?
        .json()
        .await
        .map_err(err)?;
    Ok(v["data"]["user"]["broadcastBadges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["setID"] == "subscriber")
        .filter_map(|b| {
            Some((
                b["version"].as_str()?.to_string(),
                b["imageURL"].as_str()?.to_string(),
            ))
        })
        .collect())
}

async fn viewers_with_fallback(http: &reqwest::Client, channel: &str) -> Result<Option<u64>> {
    let first = match viewer_count(http, channel).await {
        Ok(n) => return Ok(n),
        Err(e) => e,
    };
    let text = http
        .get(format!("https://decapi.me/twitch/viewercount/{channel}"))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(err)?
        .text()
        .await
        .map_err(err)?;
    let text = text.trim();
    if let Ok(n) = text.parse() {
        Ok(Some(n))
    } else if text.contains("offline") {
        Ok(None)
    } else {
        Err(format!("{first}; decapi: {}", crate::hub::clean(text, 80)))
    }
}

async fn viewer_count(http: &reqwest::Client, channel: &str) -> Result<Option<u64>> {
    let body = serde_json::json!({ "query": "query($l:String!){user(login:$l){stream{viewersCount}}}", "variables": { "l": channel } });
    let v: serde_json::Value = http
        .post("https://gql.twitch.tv/gql")
        .header("Client-ID", "kimne78kx3ncx6brgo4mv6wki5h1ko")
        .json(&body)
        .send()
        .await
        .map_err(err)?
        .error_for_status()
        .map_err(err)?
        .json()
        .await
        .map_err(err)?;
    let user = &v["data"]["user"];
    if !user.is_object() {
        return Err("jawaban GQL tidak dikenali".into());
    }
    Ok(user["stream"]["viewersCount"].as_u64())
}

struct Line<'a> {
    tags: HashMap<&'a str, String>,
    prefix: &'a str,
    command: &'a str,
    trailing: &'a str,
}

fn parse(mut s: &str) -> Option<Line<'_>> {
    let mut tags = HashMap::new();
    if let Some(rest) = s.strip_prefix('@') {
        let (raw, rest) = rest.split_once(' ')?;
        for pair in raw.split(';') {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            tags.insert(k, unescape(v));
        }
        s = rest;
    }
    let mut prefix = "";
    if let Some(rest) = s.strip_prefix(':') {
        (prefix, s) = rest.split_once(' ')?;
    }
    let (head, trailing) = s.split_once(" :").unwrap_or((s, ""));
    let command = head.split(' ').next()?;
    (!command.is_empty()).then_some(Line {
        tags,
        prefix,
        command,
        trailing,
    })
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut chars = v.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some(':') => out.push(';'),
            Some('s') => out.push(' '),
            Some('r' | 'n') => out.push(' '),
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

fn to_message(line: &Line) -> Message {
    let tag = |k: &str| {
        line.tags
            .get(k)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    };
    let login = line.prefix.split('!').next().unwrap_or("");
    let user = tag("display-name").or(tag("login")).unwrap_or(login);
    let text = line
        .trailing
        .strip_prefix("\u{1}ACTION ")
        .map_or(line.trailing, |t| t.trim_end_matches('\u{1}'))
        .to_string();
    let emotes = parse_emotes(tag("emotes").unwrap_or(""), &text);
    let mut m = if line.command == "USERNOTICE" {
        let system = tag("system-msg").unwrap_or("");
        let id = tag("msg-id").unwrap_or("");
        // sub, resub, subgift, raid, dll. masuk tab Gift; pengumuman tetap chat.
        if id == "raid" {
            let viewers = tag("msg-param-viewerCount").unwrap_or("?");
            Message::gift(Platform::Twitch, user, text, viewers)
                .with_note(system)
                .with_event(Event::Raid)
        } else if id.contains("sub") || id.contains("gift") {
            // Jumlah hanya untuk gift sub; sub/resub cukup ditandai ikon member.
            let amount = tag("msg-param-mass-gift-count")
                .map(|n| format!("x{n}"))
                .or_else(|| id.contains("gift").then(|| "x1".to_string()));
            Message::gift(Platform::Twitch, user, text, amount.unwrap_or_default())
                .with_note(system)
                .with_event(Event::Member)
        } else {
            // Pengumuman dll: teks sistem tetap bagian dari chat.
            let joined = format!("{system} {text}");
            Message::new(Platform::Twitch, user, joined.trim())
        }
    } else if let Some(bits) = tag("bits") {
        let mut m = Message::gift(Platform::Twitch, user, text, bits);
        m.coins = true;
        m.image = Some(cheer_image(bits.parse().unwrap_or(1)));
        m
    } else {
        Message::new(Platform::Twitch, user, text)
    };
    let badges = tag("badges").unwrap_or("");
    let has = |name: &str| badges.split(',').any(|b| b.split('/').next() == Some(name));
    m.roles.owner = has("broadcaster");
    m.roles.moderator = has("moderator") || has("broadcaster");
    m.roles.member = has("subscriber") || has("founder") || has("vip");
    m.roles.verified = has("partner");
    m.source_id = tag("id").map(str::to_string);
    m.user_id = tag("user-id").map(str::to_string);
    m.emotes = emotes;
    m
}

/// Gambar Bits resmi Twitch sesuai tingkat jumlahnya.
fn cheer_image(bits: u64) -> String {
    let tier = [10_000, 5000, 1000, 100]
        .into_iter()
        .find(|t| bits >= *t)
        .unwrap_or(1);
    format!("https://d3aqoihi2n8ty8.cloudfront.net/actions/cheer/dark/static/{tier}/4.png")
}

/// Tag "25:0-4,12-16/1902:6-10": posisi dihitung per karakter.
fn parse_emotes(tag: &str, text: &str) -> Vec<Emote> {
    tag.split('/')
        .filter_map(|part| {
            let (id, ranges) = part.split_once(':')?;
            if !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            let (start, end) = ranges.split(',').next()?.split_once('-')?;
            let (start, end) = (start.parse::<usize>().ok()?, end.parse::<usize>().ok()?);
            let len = end.checked_sub(start)?.checked_add(1)?;
            let code: String = text.chars().skip(start).take(len).collect();
            (code.chars().count() == len).then(|| Emote {
                word: false,
                code,
                url: format!("https://static-cdn.jtvnw.net/emoticons/v2/{id}/default/dark/2.0"),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Kind;

    #[test]
    fn parses_privmsg_bits_and_subgift() {
        let l = parse("@badges=moderator/1,subscriber/12;bits=100;display-name=Budi;id=abc :budi!budi@budi.tmi.twitch.tv PRIVMSG #x :halo :) semua").unwrap();
        let m = to_message(&l);
        assert_eq!(
            (m.user.as_str(), m.text.as_str(), m.amount.as_deref()),
            ("Budi", "halo :) semua", Some("100"))
        );
        assert!(m.roles.moderator && m.roles.member && !m.roles.verified);

        let l = parse("@display-name=A;msg-id=subgift;system-msg=A\\sgifted\\sa\\ssub! :tmi.twitch.tv USERNOTICE #x").unwrap();
        let m = to_message(&l);
        assert_eq!(m.kind, Kind::Gift);
        assert_eq!((m.note.as_str(), m.text.as_str()), ("A gifted a sub!", ""));
        let e = parse_emotes("25:2-6,8-12/x:99-100", "é Kappa Kappa");
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].code, "Kappa");
        assert!(parse("").is_none());
        assert!(parse("@rusak").is_none());
    }
}
