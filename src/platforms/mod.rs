//! Konektor tiap platform. Masing-masing `run` kembali saat koneksi putus; supervisor menyambung ulang.
pub mod emotes;
pub mod kick;
pub mod saweria;
pub mod tako;
pub mod tiktok;
pub mod twitch;
pub mod youtube;

use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as Ws;

pub type Result<T> = std::result::Result<T, String>;
pub type WsStream =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";

pub fn http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(err)
}

pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub async fn ws_connect(url: &str) -> Result<WsStream> {
    let connect = tokio_tungstenite::connect_async(url);
    let (ws, _) = tokio::time::timeout(Duration::from_secs(20), connect)
        .await
        .map_err(|_| "timeout".to_string())?
        .map_err(err)?;
    Ok(ws)
}

pub async fn ws_send(ws: &mut WsStream, text: impl Into<String>) -> Result<()> {
    use futures_util::SinkExt;
    ws.send(Ws::text(text.into())).await.map_err(err)
}

/// Baca satu frame teks. `None` = hanya ping/pong. Error jika tidak ada data sama sekali selama `idle`.
pub async fn ws_next(ws: &mut WsStream, idle: Duration) -> Result<Option<String>> {
    use futures_util::StreamExt;
    match tokio::time::timeout(idle, ws.next()).await {
        Err(_) => Err("tidak ada data (timeout)".into()),
        Ok(None) => Err("koneksi ditutup".into()),
        Ok(Some(Err(e))) => Err(err(e)),
        Ok(Some(Ok(Ws::Text(t)))) => Ok(Some(t.as_str().to_owned())),
        Ok(Some(Ok(Ws::Close(_)))) => Err("koneksi ditutup server".into()),
        Ok(Some(Ok(_))) => Ok(None),
    }
}

/// Nama pengguna yang aman dipakai di URL/perintah: menerima "@nama" atau URL profil.
pub fn handle(target: &str) -> Result<String> {
    let t = target.trim();
    // Buang query hanya untuk URL, supaya "#channel" tetap diterima.
    let t = if t.contains('/') {
        t.split(['?', '#']).next().unwrap_or("")
    } else {
        t
    };
    let t = t.trim_end_matches('/');
    let last = t.rsplit('/').find(|s| *s != "live").unwrap_or(t);
    let name = last.trim_start_matches(['@', '#']);
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
    {
        return Err(format!("nama channel tidak valid: {target}"));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    #[test]
    fn handle_accepts_names_and_urls() {
        assert_eq!(super::handle(" @Budi_01 ").unwrap(), "Budi_01");
        assert_eq!(
            super::handle("https://www.tiktok.com/@budi.x/live?lang=id").unwrap(),
            "budi.x"
        );
        assert_eq!(super::handle("https://kick.com/abc/").unwrap(), "abc");
        assert!(super::handle("a b\r\nJOIN #x").is_err());
        assert!(super::handle("").is_err());
    }
}
