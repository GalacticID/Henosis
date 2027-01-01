<p align="center">
  <img src="assets/logo.png" alt="Henosis" width="128">
</p>

<h1 align="center">Henosis</h1>

<p align="center">Aplikasi livestream all-in-one untuk Windows, ditulis dalam Rust. Gratis, tanpa API key.</p>

> [!WARNING]
> **Pre-alpha, versi 0.0.1.** Masih akan ada bug, fitur yang belum selesai, dan perubahan antar versi. Beberapa fitur belum diuji di live sungguhan. Jangan diandalkan untuk live penting.

<p align="center">
  <a href="https://tako.id/Henosis">Donasi</a>
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Bahasa Indonesia</b>
</p>

## Fitur

Modul pertama adalah **LiveChat**. Tiap bagiannya bisa dinyalakan atau dimatikan.

- Chat YouTube, TikTok, Twitch, dan Kick dalam satu jendela, dengan logo platform, emote, status koneksi, dan jumlah penonton.
- Tata letak Gabung, Atas-bawah, atau Kiri-kanan. Gaya baris, warna, ikon peran, dan logo bisa diatur.
- Tab Semua, Gift, dan Bot, pencarian, serta filter bot, perintah `!`, dan pengguna tertentu.
- Kartu gift dan donasi (Super Chat, gift TikTok, sub, bits, dan raid Twitch, Saweria, Tako) lengkap dengan gambar gift.
- Pop-out yang bisa diubah ukurannya: latar tembus pandang atau gelembung, selalu di atas, tembus klik, tempel ke pinggir, bisa disembunyikan dari rekaman layar.
- Overlay OBS 8 tema dengan contoh langsung. Diedit di aplikasi atau browser, atau unggah CSS sendiri.
- Overlay alert gift terpisah dengan link sendiri.
- Baca chat di HP dengan memindai QR.
- OBS WebSocket: sambung ulang saat mulai live, peringatan koneksi, bitrate, dan frame.
- Pemberitahuan kalau sebuah platform tidak terjangkau dari negara Anda.
- Tombol ↺ pada opsi yang diubah untuk kembali ke bawaan.
- YouTube Shorts sebagai live kedua saat double livestream.
- Emoji berwarna berupa paket unduhan yang bisa dihapus untuk menghemat ruang.
- Ekspor, impor, dan hapus data.
- Bahasa Indonesia dan Inggris.

## Kebutuhan

- Windows 10 atau 11, 64-bit.
- OBS Studio untuk overlay.

## Pasang

1. Unduh `Henosis-Setup.exe` dari [Releases](https://github.com/GalacticID/Henosis/releases) lalu jalankan. Terpasang hanya untuk pengguna Anda, tanpa hak admin.
2. Atau unduh `Henosis.exe` saja dan jalankan dari folder mana pun.

File belum ditandatangani (code signing), jadi Windows SmartScreen atau Defender bisa memperingatkan. Pastikan file berasal dari repository ini sebelum mengizinkannya. Checksum ada di `SHA256SUMS.txt`.

Saat pertama dibuka, Henosis mengunduh paket emoji (sekitar 11 MB) dari repository [noto-emoji](https://github.com/googlefonts/noto-emoji). Bisa dihapus di *Pengaturan > Umum > Modul*; pembaruan tidak memasangnya kembali.

Pembaruan hanya dicek saat diminta (atau saat dibuka kalau Anda nyalakan) dan hanya dipasang saat Anda menekan *Perbarui sekarang*.

## Pengaturan awal

1. **Akun**: nyalakan platform, isi nama channel.
2. **Overlay OBS**: tekan *Salin URL overlay*, tambahkan di OBS sebagai Browser Source.
3. **Alert gift**: tekan *Salin URL alert*, tambahkan sebagai Browser Source kedua.
4. **HP**: izinkan HP di WiFi yang sama, izinkan di Windows Firewall, pindai QR.
5. **OBS**: di OBS buka *Tools > WebSocket Server Settings*, aktifkan, salin password ke Henosis.
6. **Saweria**: isi stream key.
7. **Tako**: pilih *Link publik* (kuota dipakai bersama) atau *Link pribadi* (relay sendiri, panduan ada di aplikasi). Tempel Webhook URL ke dasbor Tako, salin Webhook Token dari Tako ke Henosis, Simpan, lalu tekan *Test Notification*.

## Pemakaian

| Tombol | Fungsi |
|---|---|
| Ctrl+F | Cari chat |
| Ctrl+P | Buka atau tutup pop-out |
| Ctrl+Shift+L | Kunci atau buka kunci pop-out (tembus klik) |

Ketiganya bisa diganti di *Pengaturan > Tombol pintas*. Perubahan pengaturan diterapkan lewat bilah Simpan.

## Masalah umum

| Masalah | Solusi |
|---|---|
| Overlay kosong di OBS | Biarkan Henosis terbuka, pastikan server lokal aktif, salin ulang URL setelah membuat kunci baru. |
| Pop-out tertutup game | Pakai mode borderless atau windowed. Fullscreen eksklusif tidak bisa ditimpa. |
| Platform tidak terjangkau | Provider atau negara Anda mungkin memblokirnya. Henosis tidak bisa menembus blokir. |
| Donasi Tako tidak masuk | Cek Webhook URL dan Token. Link publik juga punya batas harian yang direset pukul 00:00 UTC (07:00 WIB). |
| HP tidak bisa membuka halaman | Harus satu WiFi, dan Henosis diizinkan di Windows Firewall. |

Masih bermasalah? Kirim email ke henosis.app+bugreport@gmail.com dan sertakan isi tab Log.

## Privasi

Henosis tidak punya akun dan tidak mengirim telemetri. Aplikasi terhubung ke:

- platform streaming yang Anda nyalakan, serta server gambarnya untuk emote, badge, dan gambar gift;
- relay Tako, hanya saat Tako menyala (data donasi lewat di sana);
- `cloudflare.com`, untuk membaca kode negara saat sebuah platform tidak terjangkau (bisa dimatikan);
- GitHub, untuk mengunduh paket emoji serta mengecek dan mengunduh pembaruan.

YouTube, TikTok, jumlah penonton Twitch, Kick, dan Saweria memakai endpoint **tidak resmi** yang bisa berubah sewaktu-waktu.

## Data dan hapus aplikasi

Pengaturan ada di `%APPDATA%\Henosis`. Password OBS, stream key, dan token disimpan sebagai **teks biasa** (hanya sesi TikTok yang dienkripsi di Windows), jadi jangan bagikan folder itu atau URL berisi `?k=`. *Pengaturan > Info > Data* bisa mengekspor pengaturan (tanpa password dan token), mengimpornya, atau menghapus semuanya. Uninstaller juga menghapus folder ini kecuali centangnya dilepas.

## Build dari source

Perlu [Rust](https://rustup.rs) 1.95 atau lebih baru.

```
cargo build --release
```

Hasilnya `target/release/Henosis.exe`. Link publik Tako hanya ada kalau alamat relay ditanam saat build lewat environment variable `HENOSIS_RELAY` (di GitHub Actions: secret atau variable bernama sama).

Menambah bahasa: salin `lang/en.json` menjadi `%APPDATA%\Henosis\lang\<kode>.json`, terjemahkan, buka ulang aplikasi. Untuk disertakan di aplikasi, tambahkan ke daftar `BUILTIN` di `src/i18n.rs`.

| Folder | Isi |
|---|---|
| `src/platforms/` | konektor tiap platform |
| `src/ui/` | jendela (egui) |
| `src/hub.rs` | riwayat chat, gift, status |
| `src/server.rs`, `web/` | overlay, editor, halaman HP |
| `src/obs.rs` | OBS WebSocket |
| `relay/` | relay webhook Tako: Worker Cloudflare dan server Node |
| `assets/tutorial/` | panduan dan contoh CSS overlay |
| `installer/` | installer Windows |

Cara menambah fitur dan cara merilis ada di [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Pengungkapan AI

Proyek ini dibuat dengan bantuan AI. Belum semua bagian diperiksa atau diuji.

## Lisensi

Kode: [MIT](LICENSE). Font Montserrat: [SIL OFL](assets/fonts/OFL.txt). Font Inter: [SIL OFL](assets/fonts/Inter-LICENSE.txt). Noto Color Emoji (paket unduhan) dan [Plus Jakarta Sans](assets/fonts/PlusJakartaSans-OFL.txt): SIL OFL. Logo platform adalah merek milik pemiliknya.

Ikon peran:

- <a href="https://www.flaticon.com/free-icons/sword" title="sword icons">Sword icons created by Magnific - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/star" title="star icons">Star icons created by Ilham Fitrotul Hayat - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/heart" title="heart icons">Heart icons created by Magnific - Flaticon</a>
- <a href="https://www.flaticon.com/free-icons/check-mark" title="check mark icons">Check mark icons created by Iamkikirizky - Flaticon</a>
