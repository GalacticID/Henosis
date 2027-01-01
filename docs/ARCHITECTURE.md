# Arsitektur dan cara menambah fitur

Satu proses: antarmuka egui di thread utama, dua thread tokio untuk jaringan.
`Hub` (`src/hub.rs`) menyimpan pengaturan dan riwayat; `supervisor.rs` menyalakan
atau mematikan pekerjaan sesuai pengaturan.

| Lokasi | Isi |
|---|---|
| `src/config.rs` | semua pengaturan, batas nilai, migrasi, ekspor/impor |
| `src/platforms/` | satu file per platform |
| `src/supervisor.rs` | siklus hidup konektor, server, OBS |
| `src/download.rs` | paket unduhan dan pembaruan |
| `src/server.rs`, `web/` | overlay, editor, halaman HP |
| `src/ui/` | jendela; `settings/system.rs` = Umum dan Info |

## Menambah pengaturan

1. Tambah field di `config.rs` beserta nilai bawaan dan batasnya di `sanitize`.
2. Tambah kontrolnya di halaman terkait.
3. Tambah teks `nama` dan `tip_nama` di semua `lang/*.json` (tes memeriksa kuncinya sama).
4. Daftarkan di `src/ui/search.rs` supaya bisa dicari.
5. Kalau isinya rahasia, masukkan ke `strip_secrets` dan `import_json`.

Mengubah arti atau bawaan field lama: naikkan `VERSION` dan tambah langkah di `migrate`.

## Menambah platform

1. Varian baru di `Platform` (`model.rs`) dan field `Channel` di `Settings`.
2. `src/platforms/<nama>.rs` dengan `run(hub, target)`; kembali saat koneksi putus.
3. Daftarkan di `platforms/mod.rs`, `supervisor.rs`, logo di `assets/platforms/`,
   serta `LOGOS` di `web/common.js`.

## Menambah modul

Modul seperti LiveChat dikompilasi ke dalam .exe dan punya saklar sendiri di
*Umum > Modul*. Modul yang mati tidak boleh menjalankan thread atau koneksi.
Taruh logikanya di folder sendiri (`src/<modul>/`) dan mulai dari `supervisor.rs`.

Bagian yang ukurannya besar (model, font, media) jangan ditanam di .exe: tambahkan
sebagai `Pack` di `download.rs` dengan URL berversi tetap dan SHA-256-nya.

## Menambah bahasa

Salin `lang/en.json`, terjemahkan, daftarkan di `BUILTIN` (`src/i18n.rs`).

## Merilis (lampu hijau)

Push ke `main` hanya menguji dan membangun. Pengguna baru menerima versi baru
setelah workflow **release** dijalankan manual:

1. Naikkan `version` di `Cargo.toml`, jalankan `cargo build` supaya `Cargo.lock` ikut.
2. Tambah bagian `## x.y.z` di `CHANGELOG.md` dan `CHANGELOG.id.md`.
3. Commit, push, tunggu **build** hijau, coba file dari artifact-nya.
4. GitHub > *Actions* > *release* > *Run workflow* > ketik `RILIS`.

Menarik rilis bermasalah: hapus atau jadikan *draft* di halaman Releases. Pengguna
yang sudah memasang tidak turun versi; terbitkan versi perbaikan yang lebih tinggi.
