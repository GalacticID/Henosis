//! Menjalankan/menghentikan konektor dan server sesuai pengaturan, dengan sambung ulang otomatis.
use crate::config::{Obs, Server, Settings};
use crate::download;
use crate::hub::Hub;
use crate::model::{Message, Platform, Status};
use crate::platforms;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

pub enum Command {
    /// Pengaturan berubah: mulai/hentikan yang perlu saja.
    Apply,
    /// Sambung ulang semua chat (tombol atau saat OBS mulai live).
    ReconnectAll,
    /// Cek rilis terbaru di GitHub (hanya saat diminta pengguna).
    CheckUpdate,
    /// Unduh installer rilis terbaru (setelah pengguna menekan tombol).
    DownloadUpdate,
    /// Unduh paket tambahan.
    InstallPack(&'static crate::download::Pack),
}

#[derive(Default)]
struct Running {
    platforms: HashMap<Platform, (String, JoinHandle<()>)>,
    /// Platform yang sudah dicek pemblokirannya di sesi ini.
    probed: std::collections::HashSet<Platform>,
    server: Option<(Server, JoinHandle<()>)>,
    obs: Option<(Obs, JoinHandle<()>)>,
}

pub async fn run(
    hub: Arc<Hub>,
    tx: mpsc::UnboundedSender<Command>,
    mut rx: mpsc::UnboundedReceiver<Command>,
) {
    let mut running = Running::default();
    apply(&hub, &tx, &mut running);
    while let Some(command) = rx.recv().await {
        match command {
            Command::CheckUpdate => {
                tokio::spawn(download::check_update(hub.clone()));
                continue;
            }
            Command::DownloadUpdate => {
                tokio::spawn(download::download_update(hub.clone()));
                continue;
            }
            Command::InstallPack(pack) => {
                tokio::spawn(download::install_pack(hub.clone(), pack));
                continue;
            }
            Command::Apply | Command::ReconnectAll => {}
        }
        if matches!(command, Command::ReconnectAll) {
            for (_, (_, task)) in running.platforms.drain() {
                task.abort();
            }
        }
        apply(&hub, &tx, &mut running);
    }
}

/// Teks yang menentukan apakah koneksi harus dibuat ulang.
fn signature(s: &Settings, p: Platform) -> Option<String> {
    if p == Platform::Tako {
        let t = &s.tako;
        let url = t.relay().trim();
        return (t.enabled && !url.is_empty()).then(|| format!("{url}\n{}", t.secret));
    }
    let c = s.channel(p)?;
    let target = c.target.trim();
    let providers = &s.emote_providers;
    let emotes = format!("{}{}{}", providers.seventv, providers.bttv, providers.ffz);
    let login = &s.tiktok_login;
    let extra = match p {
        Platform::Kick => format!("{} {emotes}", s.kick_chatroom_id.trim()),
        Platform::Tiktok if login.enabled => format!("{}\n{}", login.session, login.idc),
        Platform::Youtube => format!(
            "{emotes} {} {}",
            s.youtube_shorts.enabled, s.youtube_shorts.target
        ),
        Platform::Twitch => emotes,
        _ => String::new(),
    };
    (c.enabled && !target.is_empty()).then(|| format!("{target}\n{extra}"))
}

fn apply(hub: &Arc<Hub>, tx: &mpsc::UnboundedSender<Command>, running: &mut Running) {
    let s = hub.config();
    for p in Platform::CONNECTABLE {
        let wanted = signature(&s, p).filter(|_| s.livechat_enabled);
        if running.platforms.get(&p).map(|r| &r.0) == wanted.as_ref() {
            continue;
        }
        if let Some((_, task)) = running.platforms.remove(&p) {
            task.abort();
        }
        match wanted {
            Some(sig) => {
                if s.block_check && running.probed.insert(p) {
                    tokio::spawn(probe(hub.clone(), p));
                }
                hub.set_status(p, Status::Connecting);
                let target = match p {
                    Platform::Tako => s.tako.relay().to_string(),
                    _ => s.channel(p).map(|c| c.target.clone()).unwrap_or_default(),
                };
                running.platforms.insert(
                    p,
                    (sig, tokio::spawn(keep_connected(hub.clone(), p, target))),
                );
            }
            None => hub.set_status(p, Status::Off),
        }
    }

    let server = (s.livechat_enabled && s.server.enabled).then(|| s.server.clone());
    if running.server.as_ref().map(|r| &r.0) != server.as_ref() {
        let old = running.server.take();
        if let Some(cfg) = server {
            let hub = hub.clone();
            let previous = old.map(|(_, t)| {
                t.abort();
                t
            });
            let task_cfg = cfg.clone();
            running.server = Some((
                cfg,
                tokio::spawn(async move {
                    // Tunggu soket lama tertutup sebelum membuka port yang sama.
                    if let Some(t) = previous {
                        let _ = t.await;
                    }
                    if let Err(e) = crate::server::run(hub.clone(), task_cfg).await {
                        hub.push(Message::system(format!("Server overlay: {e}")));
                    }
                }),
            ));
        } else if let Some((_, task)) = old {
            task.abort();
        }
    }

    let obs = (s.livechat_enabled && s.obs.enabled).then(|| s.obs.clone());
    if running.obs.as_ref().map(|r| &r.0) != obs.as_ref() {
        if let Some((_, task)) = running.obs.take() {
            task.abort();
        }
        hub.store().obs_status = Status::Off;
        running.obs = obs.map(|cfg| {
            (
                cfg.clone(),
                tokio::spawn(crate::obs::run(hub.clone(), cfg, tx.clone())),
            )
        });
    }
}

fn home(p: Platform) -> Option<&'static str> {
    match p {
        Platform::Youtube => Some("youtube.com"),
        Platform::Tiktok => Some("tiktok.com"),
        Platform::Twitch => Some("twitch.tv"),
        Platform::Kick => Some("kick.com"),
        Platform::Saweria => Some("saweria.co"),
        Platform::Tako => Some("tako.id"),
        Platform::System => None,
    }
}

/// Alamat akhir masih milik platform (halaman blokir biasanya dialihkan ke domain lain).
fn same_site(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Kode negara dari jawaban `cdn-cgi/trace` Cloudflare.
fn country(trace: &str) -> Option<String> {
    let code = trace.lines().find_map(|l| l.strip_prefix("loc="))?.trim();
    (code.len() == 2 && code.chars().all(|c| c.is_ascii_uppercase())).then(|| code.to_string())
}

/// Jawaban HTTP apa pun (termasuk 403) berarti terjangkau. Kalau tidak, pastikan dulu
/// internetnya hidup sebelum menyebut platformnya diblokir.
async fn probe(hub: Arc<Hub>, p: Platform) {
    let (Some(domain), Ok(http)) = (home(p), platforms::http()) else {
        return;
    };
    let reached = match http.get(format!("https://{domain}/")).send().await {
        Ok(r) => r.url().host_str().is_some_and(|h| same_site(h, domain)),
        Err(_) => false,
    };
    if reached {
        return;
    }
    let trace = http
        .get("https://www.cloudflare.com/cdn-cgi/trace")
        .send()
        .await;
    let Ok(response) = trace else { return };
    let Some(code) = response.text().await.ok().and_then(|t| country(&t)) else {
        return;
    };
    hub.log(&format!("{} tidak terjangkau dari negara {code}", p.name()));
    hub.store().blocked.insert(p, code);
    hub.wake();
}

async fn connect_once(hub: Arc<Hub>, p: Platform, target: String) -> platforms::Result<()> {
    match p {
        Platform::Youtube => platforms::youtube::run(hub, target).await,
        Platform::Tiktok => platforms::tiktok::run(hub, target).await,
        Platform::Twitch => platforms::twitch::run(hub, target).await,
        Platform::Kick => platforms::kick::run(hub, target).await,
        Platform::Saweria => platforms::saweria::run(hub, target).await,
        Platform::Tako => platforms::tako::run(hub, target).await,
        Platform::System => Ok(()),
    }
}

/// Membatalkan tugas anak ketika tugas induk dibatalkan.
struct AbortOnDrop(JoinHandle<platforms::Result<()>>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn keep_connected(hub: Arc<Hub>, p: Platform, target: String) {
    let mut delay = 2;
    loop {
        hub.set_status(p, Status::Connecting);
        let started = Instant::now();
        // Tugas terpisah: panic di satu konektor tidak mematikan yang lain.
        let mut child = AbortOnDrop(tokio::spawn(connect_once(hub.clone(), p, target.clone())));
        let reason = match (&mut child.0).await {
            Ok(Ok(())) => "selesai".to_string(),
            Ok(Err(e)) => e,
            Err(e) => format!("galat internal: {e}"),
        };
        if started.elapsed() > Duration::from_secs(60) {
            delay = 2;
        }
        hub.set_status(p, Status::Error(reason));
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay * 2).min(60);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_detection_helpers() {
        assert_eq!(country("fl=1\nip=x\nloc=ID\n").as_deref(), Some("ID"));
        assert!(country("loc=<html>").is_none());
        assert!(same_site("www.kick.com", "kick.com"));
        assert!(!same_site("internetpositif.id", "kick.com"));
        assert!(!same_site("evilkick.com", "kick.com"));
    }
}
