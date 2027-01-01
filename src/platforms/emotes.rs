//! Emote 7TV, BTTV, FFZ, dan gambar badge subscriber. Dimuat sekali tiap tersambung;
//! kegagalan di sini tidak pernah memutus chat.
use super::{err, http, Result};
use crate::hub::Hub;
use crate::model::Platform;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

/// Kode emote ke alamat gambarnya.
pub type Set = HashMap<String, String>;
const MAX_EMOTES: usize = 6000;

async fn json(http: &reqwest::Client, url: String) -> Result<Value> {
    let r = http.get(url).send().await.map_err(err)?;
    r.error_for_status().map_err(err)?.json().await.map_err(err)
}

fn add(set: &mut Set, code: Option<&str>, url: String) {
    if let Some(code) = code {
        let valid = !code.is_empty() && code.len() <= 60 && !code.contains(char::is_whitespace);
        if valid && set.len() < MAX_EMOTES {
            set.insert(code.to_string(), url);
        }
    }
}

fn list(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

fn seventv(set: &mut Set, emotes: &Value) {
    for e in list(emotes) {
        if let Some(host) = e["data"]["host"]["url"].as_str() {
            add(set, e["name"].as_str(), format!("https:{host}/2x.webp"));
        }
    }
}

fn bttv(set: &mut Set, emotes: &Value) {
    for e in list(emotes) {
        if let Some(id) = e["id"].as_str() {
            add(
                set,
                e["code"].as_str(),
                format!("https://cdn.betterttv.net/emote/{id}/2x"),
            );
        }
    }
}

fn ffz(set: &mut Set, sets: &Value) {
    for s in sets.as_object().into_iter().flat_map(|o| o.values()) {
        for e in list(&s["emoticons"]) {
            let url = ["2", "1"]
                .iter()
                .find_map(|size| e["animated"][size].as_str().or(e["urls"][size].as_str()));
            if let Some(url) = url {
                let url = match url.strip_prefix("//") {
                    Some(rest) => format!("https://{rest}"),
                    None => url.to_string(),
                };
                add(set, e["name"].as_str(), url);
            }
        }
    }
}

/// Ambil emote global lalu emote channel (channel menimpa global bila namanya sama).
/// `id` = room-id Twitch, ID channel YouTube (UC…), atau user_id Kick.
pub async fn load(hub: Arc<Hub>, p: Platform, id: String) {
    let providers = hub.config().emote_providers;
    let Ok(http) = http() else { return };
    let mut set = Set::new();
    let mut failed: Vec<&str> = Vec::new();
    let slug = p.id();
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return;
    }
    if providers.ffz && p == Platform::Twitch {
        match json(&http, "https://api.frankerfacez.com/v1/set/global".into()).await {
            Ok(v) => ffz(&mut set, &v["sets"]),
            Err(_) => failed.push("FFZ"),
        }
        if let Ok(v) = json(
            &http,
            format!("https://api.frankerfacez.com/v1/room/id/{id}"),
        )
        .await
        {
            ffz(&mut set, &v["sets"]);
        }
    }
    if providers.bttv && matches!(p, Platform::Twitch | Platform::Youtube) {
        match json(
            &http,
            "https://api.betterttv.net/3/cached/emotes/global".into(),
        )
        .await
        {
            Ok(v) => bttv(&mut set, &v),
            Err(_) => failed.push("BTTV"),
        }
        // Channel tanpa akun BTTV menjawab 404; itu wajar.
        let url = format!("https://api.betterttv.net/3/cached/users/{slug}/{id}");
        if let Ok(v) = json(&http, url).await {
            bttv(&mut set, &v["channelEmotes"]);
            bttv(&mut set, &v["sharedEmotes"]);
        }
    }
    if providers.seventv {
        match json(&http, "https://7tv.io/v3/emote-sets/global".into()).await {
            Ok(v) => seventv(&mut set, &v["emotes"]),
            Err(_) => failed.push("7TV"),
        }
        if let Ok(v) = json(&http, format!("https://7tv.io/v3/users/{slug}/{id}")).await {
            seventv(&mut set, &v["emote_set"]["emotes"]);
        }
    }
    if !failed.is_empty() {
        hub.log(&format!(
            "{}: emote {} gagal dimuat",
            p.name(),
            failed.join(", ")
        ));
    }
    if !set.is_empty() {
        hub.log(&format!("{}: {} emote pihak ketiga", p.name(), set.len()));
    }
    hub.set_emotes(p, set);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_all_three_providers() {
        let mut set = Set::new();
        seventv(
            &mut set,
            &json!([{"name": "A", "data": {"host": {"url": "//cdn.7tv.app/emote/x"}}}]),
        );
        bttv(&mut set, &json!([{"id": "y", "code": "B"}]));
        ffz(
            &mut set,
            &json!({"3": {"emoticons": [{"name": "C", "urls": {"1": "//cdn.frankerfacez.com/emote/9/1"}}]}}),
        );
        add(&mut set, Some("a b"), String::new());
        assert_eq!(set["A"], "https://cdn.7tv.app/emote/x/2x.webp");
        assert_eq!(set["B"], "https://cdn.betterttv.net/emote/y/2x");
        assert_eq!(set["C"], "https://cdn.frankerfacez.com/emote/9/1");
        assert_eq!(set.len(), 3);
    }
}
