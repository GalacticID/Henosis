//! Gambar dari internet (emote, gift, lencana member): diunduh sekali, dikecilkan, cache dibatasi.
use eframe::egui;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::Semaphore;

const MAX_ENTRIES: usize = 300;
const MAX_BYTES: usize = 1_500_000;
const MAX_FRAMES: usize = 60;
/// Total piksel tekstur yang disimpan (kira-kira 40 MB).
const MAX_PIXELS: usize = 10_000_000;
const SIDE: u32 = 72;
const SIDE_ANIMATED: u32 = 56;
/// Hanya server gambar milik platform; alamat lain diabaikan.
const HOSTS: [&str; 14] = [
    // Emote pihak ketiga.
    "7tv.app",
    "betterttv.net",
    "frankerfacez.com",
    "ggpht.com",
    "googleusercontent.com",
    "ytimg.com",
    "youtube.com",
    "jtvnw.net",
    "kick.com",
    "tiktokcdn.com",
    "tiktokcdn-us.com",
    "tiktokcdn-eu.com",
    // Gambar gift YouTube dan Bits Twitch.
    "gstatic.com",
    "d3aqoihi2n8ty8.cloudfront.net",
];

/// Satu gambar; lebih dari satu frame = animasi.
struct Picture {
    frames: Vec<(egui::TextureHandle, u32)>,
    total_ms: u32,
    pixels: usize,
}

pub enum Image {
    Loading,
    Ready(egui::TextureId),
    Failed,
}

#[derive(Default)]
struct Cache {
    map: HashMap<String, Option<Option<Picture>>>,
    order: VecDeque<String>,
    pixels: usize,
}

/// Frame yang tampil sekarang.
fn frame(ctx: &egui::Context, p: &Picture, animate: bool) -> egui::TextureId {
    if animate && p.total_ms > 0 && p.frames.len() > 1 {
        let now = (ctx.input(|i| i.time) * 1000.0) as u64;
        let mut at = (now % u64::from(p.total_ms)) as u32;
        for (t, ms) in &p.frames {
            if at < *ms {
                ctx.request_repaint_after(Duration::from_millis(u64::from((*ms - at).max(33))));
                return t.id();
            }
            at -= ms;
        }
    }
    p.frames[0].0.id()
}

/// Frame animasi GIF/WebP (diperkecil); gambar diam menghasilkan satu frame.
fn decode_frames(bytes: &[u8]) -> Option<Vec<(egui::ColorImage, u32)>> {
    use image::codecs::{gif::GifDecoder, webp::WebPDecoder};
    use image::AnimationDecoder;
    let limits = || {
        let mut l = image::Limits::default();
        l.max_image_width = Some(1024);
        l.max_image_height = Some(1024);
        l.max_alloc = Some(32 * 1024 * 1024);
        l
    };
    let cursor = || std::io::Cursor::new(bytes);
    let frames = match image::guess_format(bytes).ok()? {
        image::ImageFormat::Gif => {
            let mut d = GifDecoder::new(cursor()).ok()?;
            image::ImageDecoder::set_limits(&mut d, limits()).ok()?;
            Some(d.into_frames())
        }
        image::ImageFormat::WebP => {
            let mut d = WebPDecoder::new(cursor()).ok()?;
            image::ImageDecoder::set_limits(&mut d, limits()).ok()?;
            d.has_animation().then(|| d.into_frames())
        }
        _ => None,
    };
    let Some(frames) = frames else {
        return decode(bytes).map(|img| vec![(img, 0)]);
    };
    let out: Vec<_> = frames
        .take(MAX_FRAMES)
        .map_while(Result::ok)
        .map(|f| {
            let (num, den) = f.delay().numer_denom_ms();
            let ms = (num / den.max(1)).clamp(20, 1000);
            let img = image::DynamicImage::ImageRgba8(f.into_buffer())
                .thumbnail(SIDE_ANIMATED, SIDE_ANIMATED)
                .to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            (
                egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()),
                ms,
            )
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

pub struct Images {
    cache: Arc<Mutex<Cache>>,
    runtime: tokio::runtime::Handle,
    limit: Arc<Semaphore>,
}

fn lock(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache.lock().unwrap_or_else(|e| e.into_inner())
}

fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.contains('@')
        && HOSTS
            .iter()
            .any(|h| host == *h || host.ends_with(&format!(".{h}")))
}

/// Ubah byte gambar menjadi tekstur kecil; gambar raksasa ditolak.
pub fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().ok()?.thumbnail(SIDE, SIDE).to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

async fn download(url: &str) -> Option<Vec<(egui::ColorImage, u32)>> {
    let mut response = crate::platforms::http()
        .ok()?
        .get(url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() > MAX_BYTES {
            return None;
        }
    }
    decode_frames(&bytes)
}

impl Images {
    pub fn new(runtime: tokio::runtime::Handle) -> Self {
        Self {
            cache: Arc::default(),
            runtime,
            limit: Arc::new(Semaphore::new(4)),
        }
    }

    pub fn get(&self, ctx: &egui::Context, url: &str) -> Image {
        self.animated(ctx, url, false)
    }

    /// Seperti `get`; `animate` memutar GIF/WebP (repaint hanya diminta selagi digambar).
    pub fn animated(&self, ctx: &egui::Context, url: &str, animate: bool) -> Image {
        if !allowed(url) {
            return Image::Failed;
        }
        let mut cache = lock(&self.cache);
        if let Some(entry) = cache.map.get(url) {
            return match entry {
                None => Image::Loading,
                Some(Some(p)) => Image::Ready(frame(ctx, p, animate)),
                Some(None) => Image::Failed,
            };
        }
        while cache.map.len() >= MAX_ENTRIES || cache.pixels > MAX_PIXELS {
            let Some(old) = cache.order.pop_front() else {
                break;
            };
            if let Some(Some(Some(p))) = cache.map.remove(&old) {
                cache.pixels = cache.pixels.saturating_sub(p.pixels);
            }
        }
        cache.map.insert(url.to_string(), None);
        cache.order.push_back(url.to_string());
        drop(cache);

        let (shared, limit, ctx, url) = (
            self.cache.clone(),
            self.limit.clone(),
            ctx.clone(),
            url.to_string(),
        );
        self.runtime.spawn(async move {
            let _permit = limit.acquire().await;
            let picture = download(&url).await.map(|frames| {
                let pixels = frames.iter().map(|f| f.0.pixels().len()).sum();
                let total_ms = frames.iter().map(|f| f.1).sum();
                let frames = frames
                    .into_iter()
                    .map(|(img, ms)| {
                        let t = ctx.load_texture(&url, img, egui::TextureOptions::LINEAR);
                        (t, ms)
                    })
                    .collect();
                Picture {
                    frames,
                    total_ms,
                    pixels,
                }
            });
            let mut cache = lock(&shared);
            let added = picture.as_ref().map_or(0, |p| p.pixels);
            if let Some(entry) = cache.map.get_mut(&url) {
                *entry = Some(picture);
                cache.pixels += added;
            }
            drop(cache);
            ctx.request_repaint();
        });
        Image::Loading
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_platform_hosts_are_fetched() {
        assert!(super::allowed("https://yt3.ggpht.com/a"));
        assert!(super::allowed(
            "https://www.gstatic.com/youtube/img/pdg/gift/assets/gold_coin_v2_320x320.png"
        ));
        assert!(!super::allowed("https://evil.cloudfront.net/a"));
        assert!(super::allowed("https://files.kick.com/emotes/1/fullsize"));
        assert!(!super::allowed("http://yt3.ggpht.com/a"));
        assert!(!super::allowed("https://ggpht.com.evil.test/a"));
        assert!(!super::allowed("https://evilggpht.com/a"));
        assert!(!super::allowed("https://x@ggpht.com/a"));
        assert!(!super::allowed("https://127.0.0.1/a"));
        assert!(super::decode(b"bukan gambar").is_none());
    }
}
