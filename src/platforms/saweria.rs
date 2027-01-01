//! Saweria: stream donasi realtime memakai stream key (tidak resmi).
use super::*;
use crate::hub::Hub;
use crate::model::{Event, Message, Platform, Status};
use serde_json::Value;
use std::sync::Arc;

pub async fn run(hub: Arc<Hub>, stream_key: String) -> Result<()> {
    let key = stream_key.trim();
    if key.is_empty()
        || !key
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("stream key tidak valid".into());
    }
    let mut ws = ws_connect(&format!("wss://events.saweria.co/stream?streamKey={key}")).await?;
    hub.set_status(Platform::Saweria, Status::Connected);
    let mut ping = tokio::time::interval(Duration::from_secs(30));
    loop {
        tokio::select! {
            frame = ws_next(&mut ws, Duration::from_secs(100)) => {
                let Some(frame) = frame? else { continue };
                for m in parse(&frame) {
                    hub.push(m);
                }
            }
            _ = ping.tick() => {
                use futures_util::SinkExt;
                ws.send(tokio_tungstenite::tungstenite::Message::Ping(Default::default())).await.map_err(err)?;
            }
        }
    }
}

fn parse(frame: &str) -> Vec<Message> {
    let Ok(v) = serde_json::from_str::<Value>(frame) else {
        return Vec::new();
    };
    if v["type"] != "donation" {
        return Vec::new();
    }
    v["data"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            let amount = d["amount"]
                .as_u64()
                .or_else(|| d["amount"].as_str()?.parse().ok())
                .map(rupiah)
                .unwrap_or_default();
            let user = d["donator"].as_str().unwrap_or("Anonim");
            let mut m = Message::gift(
                Platform::Saweria,
                user,
                d["message"].as_str().unwrap_or(""),
                amount,
            )
            .with_event(Event::Donation);
            m.source_id = d["id"].as_str().map(str::to_string);
            m
        })
        .collect()
}

pub fn rupiah(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::from("Rp");
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn donation_and_rupiah() {
        let m = super::parse(
            r#"{"type":"donation","data":[{"amount":"1500000","donator":"A","message":"hi"}]}"#,
        );
        assert_eq!(m[0].amount.as_deref(), Some("Rp1.500.000"));
        assert!(super::parse("x").is_empty());
        assert_eq!(super::rupiah(500), "Rp500");
    }
}
