//! Semua unduhan aplikasi: paket tambahan (bisa dihapus dan diunduh lagi) dan pembaruan.
use crate::hub::Hub;
use crate::platforms::{self, err, Result};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Bagian besar yang tidak ikut di dalam .exe. Menambah paket: tambahkan di `PACKS`
/// dan teks `pack_<id>` + `tip_pack_<id>` di `lang/*.json`.
pub struct Pack {
    pub id: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub bytes: usize,
}

pub const EMOJI: Pack = Pack {
    id: "emoji",
    file: "NotoColorEmoji.ttf",
    url: "https://raw.githubusercontent.com/googlefonts/noto-emoji/v2.047/fonts/NotoColorEmoji.ttf",
    sha256: "39ee3c587e10e89669b9ff32703261d10d5f9c4dd5ad147b6b5a1c5200591817",
    bytes: 10_643_852,
};

pub const PACKS: &[Pack] = &[EMOJI];

/// Status paket yang sedang diproses (kosong = lihat apakah filenya ada).
#[derive(Clone)]
pub enum PackState {
    Busy,
    Failed(String),
}

impl Pack {
    pub fn path(&self, data_dir: &Path) -> PathBuf {
        data_dir.join("packs").join(self.file)
    }

    pub fn installed(&self, data_dir: &Path) -> bool {
        std::fs::metadata(self.path(data_dir)).is_ok_and(|m| m.len() == self.bytes as u64)
    }

    /// Isi paket jika ada dan utuh.
    pub fn read(&self, data_dir: &Path) -> Option<Vec<u8>> {
        let data = std::fs::read(self.path(data_dir)).ok()?;
        (data.len() == self.bytes && sha256_hex(&data) == self.sha256).then_some(data)
    }

    pub fn remove(&self, data_dir: &Path) -> std::io::Result<()> {
        match std::fs::remove_file(self.path(data_dir)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Unduh ke memori dengan batas ukuran supaya jawaban aneh tidak menghabiskan RAM.
async fn get(url: &str, max: usize) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .user_agent(platforms::USER_AGENT)
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(err)?;
    let mut response = client
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(err)?;
    let mut data = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(err)? {
        if data.len() + chunk.len() > max {
            return Err("file terlalu besar / file too large".into());
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

/// Tulis lewat file sementara supaya unduhan yang terputus tidak meninggalkan file rusak.
fn store(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(err)?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, data).map_err(err)?;
    std::fs::rename(&tmp, path).map_err(err)
}

pub async fn install_pack(hub: Arc<Hub>, pack: &'static Pack) {
    {
        let mut store_ = hub.store();
        if matches!(store_.packs.get(pack.id), Some(PackState::Busy)) {
            return;
        }
        store_.packs.insert(pack.id, PackState::Busy);
    }
    hub.wake();
    let result = async {
        let data = get(pack.url, pack.bytes).await?;
        if sha256_hex(&data) != pack.sha256 {
            return Err("isi file tidak cocok / checksum mismatch".to_string());
        }
        // Pengguna bisa menekan Hapus saat unduhan berjalan.
        if hub.config().removed_packs.iter().any(|p| p == pack.id) {
            return Ok(());
        }
        store(&pack.path(&crate::config::data_dir()), &data)
    }
    .await;
    {
        let mut store_ = hub.store();
        match result {
            Ok(()) => {
                store_.packs.remove(pack.id);
                store_.asset_rev += 1;
            }
            Err(e) => {
                store_.packs.insert(pack.id, PackState::Failed(e));
            }
        }
    }
    hub.wake();
}

// ---------------------------------------------------------------- Pembaruan

const LATEST: &str = "https://api.github.com/repos/GalacticID/Henosis/releases/latest";
/// Aset hanya diterima dari halaman rilis repo ini.
const ASSET_PREFIX: &str = "https://github.com/galacticid/henosis/releases/download/";
pub const INSTALLER: &str = "Henosis-Setup.exe";
const SUMS: &str = "SHA256SUMS.txt";

#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    pub tag: String,
    installer: Option<String>,
    sums: Option<String>,
}

impl Release {
    pub fn newer(&self) -> bool {
        newer(&self.tag, env!("CARGO_PKG_VERSION"))
    }

    pub fn installable(&self) -> bool {
        self.installer.is_some() && self.sums.is_some()
    }
}

#[derive(Debug, Clone)]
pub enum Install {
    Busy,
    Ready(PathBuf),
    Failed(String),
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let core = version.trim().trim_start_matches(['v', 'V']);
    let core = core.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(str::parse);
    let mut out = [0; 3];
    for slot in &mut out {
        *slot = parts.next().unwrap_or(Ok(0)).ok()?;
    }
    Some(out)
}

/// Apakah `tag` lebih baru dari versi yang sedang berjalan.
fn newer(tag: &str, current: &str) -> bool {
    matches!((numbers(tag), numbers(current)), (Some(a), Some(b)) if a > b)
}

fn parse_release(v: &serde_json::Value) -> Option<Release> {
    let tag = v["tag_name"].as_str()?.to_string();
    let asset = |name: &str| {
        v["assets"].as_array()?.iter().find_map(|a| {
            let url = a["browser_download_url"].as_str()?;
            (a["name"] == name && url.to_ascii_lowercase().starts_with(ASSET_PREFIX))
                .then(|| url.to_string())
        })
    };
    Some(Release {
        installer: asset(INSTALLER),
        sums: asset(SUMS),
        tag,
    })
}

async fn latest() -> Result<Release> {
    let response = platforms::http()?.get(LATEST).send().await.map_err(err)?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("belum ada rilis / no release yet".into());
    }
    let v: serde_json::Value = response
        .error_for_status()
        .map_err(err)?
        .json()
        .await
        .map_err(err)?;
    parse_release(&v).ok_or_else(|| "jawaban tidak dikenali".into())
}

pub async fn check_update(hub: Arc<Hub>) {
    let result = latest().await;
    if let Ok(release) = &result {
        if release.newer() {
            let text = format!("Henosis {} tersedia / is available (Info)", release.tag);
            hub.push(crate::model::Message::system(text));
        }
    }
    hub.store().update = Some(result);
    hub.wake();
}

/// Baris "<sha256>  <nama>" seperti keluaran `sha256sum`.
fn expected_sum(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        (parts.next()?.trim_start_matches('*') == name).then(|| hash.to_ascii_lowercase())
    })
}

async fn fetch_installer(release: &Release) -> Result<PathBuf> {
    let (Some(installer), Some(sums)) = (&release.installer, &release.sums) else {
        return Err("rilis ini tidak punya installer / no installer in this release".into());
    };
    let sums = String::from_utf8(get(sums, 64 * 1024).await?).map_err(err)?;
    let expected = expected_sum(&sums, INSTALLER).ok_or("SHA256SUMS tidak lengkap")?;
    let data = get(installer, 200 * 1024 * 1024).await?;
    if sha256_hex(&data) != expected {
        return Err("installer rusak / checksum mismatch".into());
    }
    let path = crate::config::data_dir().join("updates").join(INSTALLER);
    store(&path, &data)?;
    Ok(path)
}

/// Unduh dan periksa installer; dijalankan antarmuka saat statusnya `Ready`.
pub async fn download_update(hub: Arc<Hub>) {
    let release = {
        let mut store_ = hub.store();
        if matches!(store_.install, Some(Install::Busy)) {
            return;
        }
        let Some(Ok(release)) = store_.update.clone() else {
            return;
        };
        store_.install = Some(Install::Busy);
        release
    };
    hub.wake();
    let state = match fetch_installer(&release).await {
        Ok(path) => Install::Ready(path),
        Err(e) => Install::Failed(e),
    };
    hub.store().install = Some(state);
    hub.wake();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_higher_versions_are_updates() {
        assert!(newer("v0.0.2", "0.0.1"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("v0.0.1", "0.0.1"));
        assert!(!newer("v0.0.1", "0.1.0"));
        assert!(!newer("latest", "0.0.1"));
    }

    #[test]
    fn release_assets_must_come_from_this_repository() {
        let asset =
            |name: &str, url: &str| serde_json::json!({"name": name, "browser_download_url": url});
        let base = "https://github.com/GalacticID/Henosis/releases/download/v1/";
        let v = serde_json::json!({"tag_name": "v1", "assets": [
            asset(INSTALLER, &format!("{base}{INSTALLER}")),
            asset(SUMS, "https://example.com/SHA256SUMS.txt"),
        ]});
        let release = parse_release(&v).unwrap();
        assert!(release.installer.is_some() && release.sums.is_none());
        assert!(!release.installable());
        let sums = format!("ABC123  {INSTALLER}\nffff *Henosis.exe\n");
        assert_eq!(expected_sum(&sums, INSTALLER).as_deref(), Some("abc123"));
        assert_eq!(expected_sum(&sums, "Henosis.exe").as_deref(), Some("ffff"));
        assert_eq!(expected_sum(&sums, "x"), None);
    }
}
