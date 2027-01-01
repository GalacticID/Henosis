//! OBS lewat obs-websocket v5 (bawaan OBS 28+): sambung ulang chat saat live, peringatan koneksi.
use crate::config::Obs;
use crate::hub::Hub;
use crate::model::{Message, Status};
use crate::platforms::{err, ws_connect, ws_next, ws_send, Result, WsStream};
use crate::supervisor::Command;
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;

pub async fn run(hub: Arc<Hub>, cfg: Obs, commands: mpsc::UnboundedSender<Command>) {
    let mut monitor = Monitor::default();
    loop {
        set_status(&hub, Status::Connecting);
        let reason = match session(&hub, &cfg, &commands, &mut monitor).await {
            Err(e) => e,
            Ok(()) => "selesai".into(),
        };
        if monitor.live && cfg.warnings {
            hub.push(Message::system(format!(
                "⚠ OBS terputus saat live: {reason}"
            )));
        }
        monitor = Monitor::default();
        {
            let mut store = hub.store();
            (store.obs_live, store.obs_kbps) = (false, None);
        }
        hub.log(&format!("OBS: {reason}"));
        set_status(&hub, Status::Error(reason));
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

fn set_status(hub: &Hub, status: Status) {
    hub.store().obs_status = status;
    hub.wake();
}

pub fn auth_string(password: &str, salt: &str, challenge: &str) -> String {
    let b64 = base64::engine::general_purpose::STANDARD;
    let secret = b64.encode(Sha256::digest(format!("{password}{salt}")));
    b64.encode(Sha256::digest(format!("{secret}{challenge}")))
}

async fn read_json(ws: &mut WsStream) -> Result<Value> {
    loop {
        if let Some(text) = ws_next(ws, Duration::from_secs(20)).await? {
            return serde_json::from_str(&text).map_err(err);
        }
    }
}

async fn session(
    hub: &Arc<Hub>,
    cfg: &Obs,
    commands: &mpsc::UnboundedSender<Command>,
    monitor: &mut Monitor,
) -> Result<()> {
    let mut ws = ws_connect(&format!("ws://{}:{}", cfg.host.trim(), cfg.port)).await?;
    let hello = read_json(&mut ws).await?;
    // eventSubscriptions 64 = kategori Outputs (mulai/berhenti stream).
    let mut identify = json!({ "op": 1, "d": { "rpcVersion": 1, "eventSubscriptions": 64 } });
    let auth = &hello["d"]["authentication"];
    if let (Some(salt), Some(challenge)) = (auth["salt"].as_str(), auth["challenge"].as_str()) {
        identify["d"]["authentication"] = json!(auth_string(&cfg.password, salt, challenge));
    }
    ws_send(&mut ws, identify.to_string()).await?;
    let identified = read_json(&mut ws)
        .await
        .map_err(|e| format!("login OBS gagal (cek password): {e}"))?;
    if identified["op"] != 2 {
        return Err("login OBS gagal (cek password)".into());
    }
    set_status(hub, Status::Connected);

    let mut poll = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = poll.tick() => {
                let request = json!({ "op": 6, "d": { "requestType": "GetStreamStatus", "requestId": "status" } });
                ws_send(&mut ws, request.to_string()).await?;
            }
            frame = ws_next(&mut ws, Duration::from_secs(15)) => {
                let Some(frame) = frame? else { continue };
                let v: Value = serde_json::from_str(&frame).map_err(err)?;
                let d = &v["d"];
                if v["op"] == 5 && d["eventType"] == "StreamStateChanged" {
                    match d["eventData"]["outputState"].as_str() {
                        Some("OBS_WEBSOCKET_OUTPUT_STARTED") => {
                            *monitor = Monitor { live: true, ..Monitor::default() };
                            if cfg.reconnect_on_live {
                                let _ = commands.send(Command::ReconnectAll);
                            }
                        }
                        Some("OBS_WEBSOCKET_OUTPUT_STOPPED") => *monitor = Monitor::default(),
                        _ => {}
                    }
                } else if v["op"] == 7 && d["requestId"] == "status" {
                    let warning = monitor.update(&d["responseData"], cfg, Instant::now());
                    {
                        let mut store = hub.store();
                        (store.obs_live, store.obs_kbps) = (monitor.live, monitor.kbps);
                    }
                    hub.wake();
                    if let (Some(w), true) = (warning, cfg.warnings) {
                        hub.push(Message::system(w));
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Monitor {
    live: bool,
    last: Option<(u64, u64, u64, Instant)>,
    low_samples: u32,
    last_warning: Option<Instant>,
    kbps: Option<u32>,
}

impl Monitor {
    /// Olah satu GetStreamStatus; kembalikan peringatan (maksimal sekali per 30 detik).
    pub fn update(&mut self, data: &Value, cfg: &Obs, now: Instant) -> Option<String> {
        let min_kbps = cfg.min_bitrate_kbps;
        self.live = data["outputActive"].as_bool().unwrap_or(false);
        if !self.live {
            self.last = None;
            self.low_samples = 0;
            self.kbps = None;
            return None;
        }
        let number = |k: &str| data[k].as_f64().unwrap_or(0.0) as u64;
        let (bytes, skipped, total) = (
            number("outputBytes"),
            number("outputSkippedFrames"),
            number("outputTotalFrames"),
        );
        let previous = self.last.replace((bytes, skipped, total, now));
        let mut problems = Vec::new();
        if cfg.warn_reconnect && data["outputReconnecting"].as_bool() == Some(true) {
            problems.push("OBS sedang menyambung ulang ke server".to_string());
        }
        if cfg.warn_reconnect && data["outputCongestion"].as_f64().unwrap_or(0.0) > 0.5 {
            problems.push("jaringan macet".to_string());
        }
        if let Some((b, s, t, at)) = previous {
            let secs = now.duration_since(at).as_secs_f64();
            if secs > 0.5 && bytes >= b {
                let kbps = ((bytes - b) as f64 * 8.0 / 1000.0 / secs) as u32;
                self.kbps = Some(kbps);
                self.low_samples = if kbps < min_kbps {
                    self.low_samples + 1
                } else {
                    0
                };
                if cfg.warn_bitrate && self.low_samples >= 3 {
                    problems.push(format!("bitrate rendah: {kbps} kbps"));
                }
            }
            let frames = total.saturating_sub(t);
            let dropped = skipped.saturating_sub(s);
            if cfg.warn_dropped && frames > 0 && dropped * 20 > frames {
                problems.push(format!("frame hilang {}%", dropped * 100 / frames));
            }
        }
        let cooled = self
            .last_warning
            .is_none_or(|w| now.duration_since(w) >= Duration::from_secs(30));
        if problems.is_empty() || !cooled {
            return None;
        }
        self.last_warning = Some(now);
        Some(format!("⚠ Stream: {}", problems.join(", ")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warns_on_low_bitrate_with_cooldown() {
        let mut m = Monitor::default();
        let start = Instant::now();
        let cfg = Obs::default();
        let warnings: Vec<bool> = (0..20u64)
            .map(|i| {
                let data = json!({"outputActive": true, "outputBytes": i * 1000, "outputTotalFrames": i * 120, "outputSkippedFrames": 0});
                m.update(&data, &cfg, start + Duration::from_secs(i * 2)).is_some()
            })
            .collect();
        assert_eq!(warnings.iter().filter(|w| **w).count(), 2);
        assert!(!warnings[0] && !warnings[2] && warnings[3]);
    }

    #[test]
    fn auth_matches_protocol() {
        // Dihitung independen dengan hashlib Python.
        assert_eq!(
            auth_string("pw", "salt", "challenge"),
            "u2LyppGkAjwgvCNaKsAc4tztRWLqv1i85slC7KiH71Q="
        );
    }
}
