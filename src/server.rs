//! Server lokal: overlay OBS, editor overlay, halaman HP, dan penerima donasi.
//! Semua rute butuh kunci `?k=` supaya situs lain atau tetangga WiFi tidak bisa membaca/mengubah.
use crate::config::{self, Overlay, Server};
use crate::hub::Hub;
use crate::model::{Message, Platform};
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use std::convert::Infallible;
use std::sync::Arc;

const FONT: &[u8] = include_bytes!("../assets/fonts/Montserrat-Regular.ttf");

const CHAT_FONT: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");

#[derive(Clone)]
struct App {
    hub: Arc<Hub>,
}

impl App {
    /// Pengaturan server terkini, supaya kunci lama langsung tidak berlaku.
    fn cfg(&self) -> Server {
        self.hub.config().server
    }
}

#[derive(Deserialize)]
struct Key {
    #[serde(default)]
    k: String,
}

pub async fn run(hub: Arc<Hub>, cfg: Server) -> std::io::Result<()> {
    let host = if cfg.lan { "0.0.0.0" } else { "127.0.0.1" };
    let listener = tokio::net::TcpListener::bind((host, cfg.port)).await?;
    axum::serve(listener, router(hub)).await
}

const JAKARTA_FONT: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf");

fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route(
            "/overlay",
            get(|s, q| page(s, q, include_str!("../web/overlay.html"))),
        )
        .route(
            "/alert",
            get(|s, q| page(s, q, include_str!("../web/overlay.html"))),
        )
        .route(
            "/editor",
            get(|s, q| page(s, q, include_str!("../web/editor.html"))),
        )
        .route(
            "/phone",
            get(|s, q| page(s, q, include_str!("../web/phone.html"))),
        )
        .route(
            "/font.ttf",
            get(|| async { ([(header::CONTENT_TYPE, "font/ttf")], FONT) }),
        )
        .route(
            "/chat.ttf",
            get(|| async { ([(header::CONTENT_TYPE, "font/ttf")], CHAT_FONT) }),
        )
        .route(
            "/emoji.ttf",
            get(|| async {
                match crate::model::emoji_font() {
                    Some(font) => (
                        [
                            (header::CONTENT_TYPE, "font/ttf"),
                            (header::CACHE_CONTROL, "max-age=86400"),
                        ],
                        font,
                    )
                        .into_response(),
                    None => StatusCode::NOT_FOUND.into_response(),
                }
            }),
        )
        .route(
            "/jakarta.ttf",
            get(|| async { ([(header::CONTENT_TYPE, "font/ttf")], JAKARTA_FONT) }),
        )
        .route(
            "/common.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/common.js"),
                )
            }),
        )
        .route("/logo/{name}", get(logo))
        .route("/icon/{role}", get(icon))
        .route("/api/style", get(style))
        .route("/events", get(events))
        .route("/api/overlay", get(get_overlay).post(set_overlay))
        .route("/custom.css", get(custom_css))
        .layer(DefaultBodyLimit::max(16 * 1024))
        .with_state(App { hub })
}

async fn logo(
    State(app): State<App>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Response {
    let look = app.hub.config().appearance;
    let platform = Platform::from_id(name.trim_end_matches(".png"));
    let source = platform.and_then(|p| {
        p.brand_logo()
            .filter(|_| look.donation_logos)
            .map(|d| (format!("{}-brand", p.id()), d))
            .or_else(|| p.logo().map(|d| (p.id().to_string(), d)))
    });
    match source {
        Some((tone, data)) if look.mono_logos => {
            let img = image::load_from_memory(data)
                .ok()
                .map(|i| crate::model::mono_logo(&tone, &i.thumbnail(64, 64).to_rgba8()));
            image_response("image/png", png(img))
        }
        Some((_, data)) => image_response("image/png", data.to_vec()),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

const ROLES: [&str; 4] = ["favorite", "moderator", "member", "verified"];

fn role_style<'a>(a: &'a config::Appearance, role: &str) -> Option<&'a config::RoleStyle> {
    match role {
        "favorite" => Some(&a.favorite),
        "moderator" => Some(&a.moderator),
        "member" => Some(&a.member),
        "verified" => Some(&a.verified),
        _ => None,
    }
}

/// Ikon peran: gambar milik pengguna jika ada, selain itu emoji bawaan.
async fn icon(
    State(app): State<App>,
    Query(q): Query<Key>,
    axum::extract::Path(role): axum::extract::Path<String>,
) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    // Ikon untuk label gift dan raid tanpa gambar dari platform, dan koin.
    if let Some(emoji) = match role.as_str() {
        "gift" => Some("\u{1f381}"),
        "raid" => Some("\u{2694}"),
        _ => None,
    } {
        return image_response("image/png", crate::model::emoji_png(emoji).to_vec());
    }
    if let Some(platform) = role.strip_prefix("coin-") {
        if let Some(p) = Platform::from_id(platform) {
            let custom = config::data_dir()
                .join("logos")
                .join(format!("coin-{}.png", p.id()));
            let data = match tokio::fs::read(custom).await {
                Ok(d) if d.len() <= 1_000_000 => d,
                _ if p == Platform::Tiktok => {
                    include_bytes!("../assets/platforms/coin-tiktok.png").to_vec()
                }
                _ => include_bytes!("../assets/platforms/coin.png").to_vec(),
            };
            return image_response("image/png", data);
        }
    }
    let a = app.hub.config().appearance;
    let Some(r) = role_style(&a, &role) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let custom = if r.image.is_empty() {
        None
    } else {
        tokio::fs::read(&r.image).await.ok()
    };
    let (kind, data) = match custom {
        Some(d) if d.starts_with(b"\x89PNG") => ("image/png", d),
        Some(d) if d.starts_with(b"\xff\xd8") => ("image/jpeg", d),
        Some(d) if d.starts_with(b"GIF8") => ("image/gif", d),
        Some(d) if d.starts_with(b"RIFF") => ("image/webp", d),
        _ if r.icon == config::BUILTIN_ICON => {
            ("image/png", png(crate::model::role_badge(&role, r.color)))
        }
        _ => ("image/png", crate::model::emoji_png(&r.icon).to_vec()),
    };
    image_response(kind, data)
}

fn image_response(kind: &'static str, data: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        data,
    )
        .into_response()
}

fn png(img: Option<image::RgbaImage>) -> Vec<u8> {
    let mut out = std::io::Cursor::new(Vec::new());
    if let Some(img) = img {
        if img.write_to(&mut out, image::ImageFormat::Png).is_err() {
            return Vec::new();
        }
    }
    out.into_inner()
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Gaya chat dari aplikasi, supaya overlay dan HP sama dengan di PC.
async fn style(State(app): State<App>, Query(q): Query<Key>) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let s = app.hub.config();
    let a = &s.appearance;
    let mut roles = serde_json::Map::new();
    for name in ROLES {
        if let Some(r) = role_style(a, name) {
            roles.insert(
                name.into(),
                serde_json::json!({
                    "enabled": r.enabled,
                    "color": hex(r.color),
                    "zoom": r.zoom,
                    "boxed": r.image.is_empty() && r.icon == config::BUILTIN_ICON,
                    // Alamat ikut berubah saat ikon diganti supaya browser memuat ulang.
                    "version": format!("{}{}{}", r.icon, hex(r.color), r.image),
                }),
            );
        }
    }
    Json(serde_json::json!({
        "roles": roles,
        "name_color": hex(a.name_color),
        "gift_color": hex(a.gift_color),
        "mono": a.mono_logos,
        "highlight_roles": a.highlight_roles,
        "donation_logos": a.donation_logos,
        "role_icons": a.role_icons,
        "member_badges": a.member_badges,
        "role_order": a.role_order,
        "price_hidden": a.price_hidden,
        "emotes": a.show_emotes,
        "animate": a.animate_emotes,
        "images": a.show_gift_images,
        "gift_tab": s.gift_tab,
        "bot_tab": s.bot_tab,
        "hide_bots_in_all": s.hide_bots_in_all,
    }))
    .into_response()
}

fn denied() -> Response {
    (StatusCode::FORBIDDEN, "kunci salah / wrong key").into_response()
}

async fn page(State(app): State<App>, Query(q): Query<Key>, html: &'static str) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::REFERRER_POLICY, "no-referrer"),
    ];
    (headers, html).into_response()
}

/// Aliran Server-Sent Events: riwayat terakhir lalu pesan baru.
async fn events(State(app): State<App>, Query(q): Query<Key>) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let receiver = app.hub.events.subscribe();
    let history: Vec<Arc<Message>> = {
        let store = app.hub.store();
        let recent: Vec<_> = store
            .chat
            .iter()
            .skip(store.chat.len().saturating_sub(50))
            .cloned()
            .collect();
        let first = recent.first().map_or(u64::MAX, |m| m.seq);
        let older = store.gifts.iter().filter(|g| g.seq < first);
        let skip = older.clone().count().saturating_sub(50);
        older.skip(skip).cloned().chain(recent).collect()
    };
    let last = history.last().map_or(0, |m| m.seq);
    let (guard, key) = (app.hub.clone(), q.k.clone());
    let live = futures_util::stream::unfold(receiver, move |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(m) if m.seq > last => return Some((m, rx)),
                // Pembaca lambat melewatkan pesan lama, koneksi tetap hidup.
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return None,
            }
        }
    });
    use futures_util::StreamExt;
    let filter = app.hub.clone();
    let stream = futures_util::stream::iter(history)
        .chain(live)
        .filter(move |m| {
            let hidden = filter
                .settings
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .is_hidden(m);
            std::future::ready(!hidden)
        })
        // Tutup aliran jika server dimatikan atau kunci diganti.
        .take_while(move |_| {
            let s = guard.config().server;
            std::future::ready(s.enabled && s.token == key)
        })
        .map(|m| Ok::<_, Infallible>(Event::default().json_data(&*m).unwrap_or_default()));
    Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response()
}

/// `?target=alert` memilih tampilan overlay alert.
#[derive(serde::Deserialize, Default)]
struct Target {
    #[serde(default)]
    target: String,
}

impl Target {
    fn alert(&self) -> bool {
        self.target == "alert"
    }
}

async fn get_overlay(
    State(app): State<App>,
    Query(q): Query<Key>,
    Query(t): Query<Target>,
) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let cfg = app.hub.config();
    let (look, hidden) = if t.alert() {
        (&cfg.alert, &cfg.show.alert)
    } else {
        (&cfg.overlay, &cfg.show.overlay)
    };
    // Animasi overlay mengikuti pengaturan animasi live chat.
    let mut body = serde_json::to_value(look).unwrap_or_default();
    body["anim_ms"] = cfg.animation.chat_ms().into();
    body["hidden"] = hidden.clone().into();
    body["price_hidden"] = cfg.appearance.price_hidden.clone().into();
    Json(body).into_response()
}

/// Gabungkan kiriman editor ke pengaturan sekarang: field yang tidak dikirim tetap.
fn merge_overlay(current: &Overlay, patch: serde_json::Value) -> Option<Overlay> {
    let mut body = serde_json::to_value(current).ok()?;
    for (key, value) in patch.as_object()? {
        body[key.as_str()] = value.clone();
    }
    serde_json::from_value(body).ok()
}

async fn set_overlay(
    State(app): State<App>,
    Query(q): Query<Key>,
    Query(t): Query<Target>,
    Json(patch): Json<serde_json::Value>,
) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let alert = t.alert();
    let current = |s: &config::Settings| {
        if alert {
            s.alert.clone()
        } else {
            s.overlay.clone()
        }
    };
    let now = current(&app.hub.config());
    let Some(mut overlay) = merge_overlay(&now, patch) else {
        return (StatusCode::UNPROCESSABLE_ENTITY, "data overlay tidak sah").into_response();
    };
    overlay.sanitize();
    // Editor browser tidak mengatur CSS pengguna; pertahankan pilihan di aplikasi.
    overlay.custom_css = now.custom_css;
    if !alert && overlay.theme == config::ALERT_THEME {
        overlay.theme = now.theme;
    }
    app.hub.update_config(|s| {
        if alert {
            s.alert = overlay.clone();
        } else {
            s.overlay = overlay.clone();
        }
    });
    if let Err(e) = config::save(&config::data_dir(), &app.hub.config()) {
        return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
    }
    Json(overlay).into_response()
}

/// Lokasi CSS milik pengguna.
pub fn custom_css_path(alert: bool) -> std::path::PathBuf {
    config::data_dir().join(if alert { "alert.css" } else { "overlay.css" })
}

pub const MAX_CSS_BYTES: u64 = 200_000;

async fn custom_css(
    State(app): State<App>,
    Query(q): Query<Key>,
    Query(t): Query<Target>,
) -> Response {
    if q.k != app.cfg().token {
        return denied();
    }
    let path = custom_css_path(t.alert());
    let small = tokio::fs::metadata(&path)
        .await
        .is_ok_and(|m| m.len() <= MAX_CSS_BYTES);
    let css = if small && app.hub.config().overlay.custom_css {
        tokio::fs::read_to_string(&path).await.unwrap_or_default()
    } else {
        String::new()
    };
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        css,
    )
        .into_response()
}

/// Alamat IP LAN komputer ini (tidak mengirim paket apa pun).
pub fn lan_ip() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn request(port: u16, raw: String) -> String {
        let mut s = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        s.write_all(raw.as_bytes()).await.unwrap();
        let mut buf = vec![0; 4096];
        let mut out = String::new();
        while let Ok(Ok(n)) =
            tokio::time::timeout(std::time::Duration::from_millis(300), s.read(&mut buf)).await
        {
            if n == 0 {
                break;
            }
            out.push_str(&String::from_utf8_lossy(&buf[..n]));
        }
        out
    }

    #[test]
    fn editor_patch_keeps_other_fields() {
        let current = Overlay {
            row_color: "#112233".into(),
            custom_css: true,
            ..Overlay::default()
        };
        let next = merge_overlay(&current, serde_json::json!({"font_size": 30})).unwrap();
        assert_eq!((next.font_size, next.row_color.as_str()), (30, "#112233"));
        assert!(merge_overlay(&current, serde_json::json!({"font_size": "x"})).is_none());
        assert!(merge_overlay(&current, serde_json::json!([])).is_none());
    }

    #[tokio::test]
    async fn keys_are_enforced_and_gifts_reach_sse() {
        let cfg = Server {
            token: "a".repeat(24),
            ..Server::default()
        };
        let settings = config::Settings {
            server: cfg.clone(),
            ..config::Settings::default()
        };
        let hub = Hub::new(settings);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = router(hub.clone());
        tokio::spawn(async move { axum::serve(listener, app).await });
        let get = |path: String| {
            request(
                port,
                format!("GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"),
            )
        };
        assert!(get("/overlay".into()).await.starts_with("HTTP/1.1 403"));
        assert!(get("/custom.css?k=salah".into())
            .await
            .starts_with("HTTP/1.1 403"));
        assert!(get("/events?k=salah".into())
            .await
            .starts_with("HTTP/1.1 403"));
        assert!(get(format!("/editor?k={}", cfg.token))
            .await
            .contains("<html"));
        hub.push(Message::gift(Platform::Tako, "Tono", "gas", "Rp25.000"));
        assert!(get(format!("/events?k={}", cfg.token))
            .await
            .contains("Rp25.000"));
        // Setelah kunci diganti, kunci lama ditolak tanpa menyalakan ulang server.
        hub.update_config(|s| s.server.token = "c".repeat(24));
        assert!(get(format!("/events?k={}", cfg.token))
            .await
            .starts_with("HTTP/1.1 403"));
    }
}
