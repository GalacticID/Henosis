//! Tako: webhook resmi Tako diteruskan relay Cloudflare (folder `relay/`) lewat WebSocket.
//! Format badan webhook belum dipublikasikan, jadi pembacaan dibuat longgar.
use super::*;
use crate::hub::{clean, Hub};
use crate::model::{Event, Message, Platform, Status};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Kanal publik pada URL webhook; rahasianya tidak bisa ditebak dari sini.
pub fn channel_id(secret: &str) -> String {
    Sha256::digest(secret.as_bytes())
        .iter()
        .take(16)
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Alamat relay yang diterima: HTTPS, atau HTTP hanya untuk uji di komputer sendiri.
fn base(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let url = if url.contains("://") {
        url.to_string()
    } else {
        format!("https://{url}")
    };
    let local = url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost");
    (url.starts_with("https://") && url.len() > 12 || local).then_some(url)
}

pub fn webhook_url(relay: &str, secret: &str) -> Option<String> {
    Some(format!("{}/h/{}", base(relay)?, channel_id(secret)))
}

pub async fn run(hub: Arc<Hub>, relay: String) -> Result<()> {
    let base = base(&relay).ok_or("alamat relay harus https://")?;
    let secret = hub.config().tako.secret;
    let url = format!("ws{}/ws/{secret}", base.trim_start_matches("http"));
    let mut ws = ws_connect(&url).await?;
    hub.set_status(Platform::Tako, Status::Connected);
    let mut ping = tokio::time::interval(Duration::from_secs(45));
    loop {
        tokio::select! {
            frame = relay_next(&mut ws) => {
                let Some(frame) = frame? else { continue };
                if frame == "pong" {
                    continue;
                }
                match parse(&frame, &hub.config().tako.token) {
                    Ok(m) => hub.push(m),
                    Err(e) => hub.push(Message::system(format!("Tako: {e}"))),
                }
            }
            _ = ping.tick() => ws_send(&mut ws, "ping").await?,
        }
    }
}

/// Seperti `ws_next`, tapi membedakan "kanal diambil alih" supaya pengguna diberi tahu.
async fn relay_next(ws: &mut WsStream) -> Result<Option<String>> {
    use futures_util::StreamExt;
    use tokio_tungstenite::tungstenite::Message as Ws;
    match tokio::time::timeout(Duration::from_secs(120), ws.next()).await {
        Err(_) => Err("tidak ada data (timeout)".into()),
        Ok(None) => Err("koneksi ditutup".into()),
        Ok(Some(Err(e))) => Err(err(e)),
        Ok(Some(Ok(Ws::Text(t)))) => Ok(Some(t.as_str().to_owned())),
        Ok(Some(Ok(Ws::Close(frame)))) => Err(closed(frame.map(|f| u16::from(f.code)))),
        Ok(Some(Ok(_))) => Ok(None),
    }
}

fn closed(code: Option<u16>) -> String {
    if code == Some(4000) {
        "URL webhook ini dipakai aplikasi/komputer lain. Tekan \"URL baru\" kalau bukan Anda".into()
    } else {
        "koneksi ditutup server".into()
    }
}

fn signed(token: &str, body: &str, signature: &str) -> bool {
    let compact = serde_json::from_str::<Value>(body)
        .ok()
        .map(|v| v.to_string());
    let signature = signature
        .trim()
        .trim_start_matches("sha256=")
        .to_lowercase();
    std::iter::once(body).chain(compact.as_deref()).any(|data| {
        let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(token.trim().as_bytes()) else {
            return false;
        };
        mac.update(data.as_bytes());
        let hex: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        hex == signature
    })
}

fn parse(frame: &str, token: &str) -> Result<Message> {
    let event: Value = serde_json::from_str(frame).map_err(|_| "pesan relay rusak")?;
    let body = event["body"].as_str().ok_or("pesan relay tanpa isi")?;
    if !token.trim().is_empty() && !signed(token, body, event["signature"].as_str().unwrap_or("")) {
        return Err("tanda tangan webhook tidak cocok; periksa Webhook Token".into());
    }
    let v: Value = serde_json::from_str(body).map_err(|_| "webhook bukan JSON")?;
    let data = if v["data"].is_object() {
        &v["data"]
    } else {
        &v
    };
    let text = |keys: &[&str]| keys.iter().find_map(|k| data[*k].as_str());
    let name = text(&[
        "gifterName",
        "supporterName",
        "supporter_name",
        "name",
        "donator",
    ]);
    let amount = data["amount"]
        .as_u64()
        .or_else(|| data["amount"].as_str()?.trim().parse().ok())
        .map(crate::platforms::saweria::rupiah);
    if name.is_none() && amount.is_none() {
        return Err(format!(
            "format webhook belum dikenali: {}",
            clean(body, 300)
        ));
    }
    let mut m = Message::gift(
        Platform::Tako,
        name.filter(|n| !n.trim().is_empty()).unwrap_or("Anonim"),
        text(&["message", "note"]).unwrap_or(""),
        amount.unwrap_or_default(),
    )
    .with_event(Event::Donation);
    m.source_id = text(&["id", "giftId", "transactionId"]).map(str::to_string);
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webhook_is_verified_and_parsed() {
        let body = r#"{"id":"g1","gifterName":"Tono","amount":25000,"message":"gas"}"#;
        let mut mac = Hmac::<Sha256>::new_from_slice(b"kunci").unwrap();
        mac.update(body.as_bytes());
        let signature: String = mac
            .finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let frame = serde_json::json!({"body": body, "signature": signature}).to_string();
        let m = parse(&frame, "kunci").unwrap();
        assert_eq!(
            (m.user.as_str(), m.amount.as_deref()),
            ("Tono", Some("Rp25.000"))
        );
        assert!(parse(&frame, "salah").is_err());
        assert!(parse(r#"{"body":"{}"}"#, "").is_err());
        assert!(parse("x", "").is_err());
    }

    #[test]
    fn each_secret_has_its_own_channel() {
        let a = webhook_url("x.workers.dev", &crate::config::random_token()).unwrap();
        let b = webhook_url("x.workers.dev", &crate::config::random_token()).unwrap();
        assert_ne!(a, b);
        assert!(closed(Some(4000)).contains("URL baru"));
        assert!(!closed(None).contains("URL baru"));
    }

    #[test]
    fn relay_urls() {
        assert!(webhook_url("", "a").is_none());
        assert!(webhook_url("http://evil.test", "a").is_none());
        assert!(webhook_url("x.workers.dev/", "a")
            .unwrap()
            .starts_with("https://x.workers.dev/h/"));
    }
}
