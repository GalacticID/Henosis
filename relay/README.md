# Relay webhook Tako

Tako mengirim webhook ke alamat publik. Relay menerimanya lalu meneruskannya ke Henosis di PC lewat WebSocket.
Panduan ini untuk **link pribadi** (dipasang pengguna sendiri, panduannya juga ada di aplikasi).

| File | Untuk |
|---|---|
| `worker.js`, `wrangler.toml`, `deploy.bat` | Cloudflare Workers (disarankan) |
| `node/` | server Node biasa: VPS, Railway, atau Render |

## Pasang

Perlu akun Cloudflare (paket gratis) dan [Node.js](https://nodejs.org).

```
cd relay
npx wrangler login
npx wrangler deploy
```

Wrangler menampilkan alamat seperti `https://henosis-relay.<akun>.workers.dev`.

Di Windows, langkah login dan deploy bisa diganti dengan klik dua kali `deploy.bat`.

- Link pribadi: isi alamat itu di Henosis, **Akun > Tako > Link pribadi > Alamat relay**.

Uji di komputer sendiri: `npx wrangler dev`, lalu pakai alamat `http://127.0.0.1:8787`.

## Server Node

```
cd relay/node
npm install
npm start
```

Port diambil dari `PORT` (bawaan 8787). Relay harus bisa diakses lewat HTTPS. Paket gratis Render tidur setelah
15 menit tanpa trafik masuk dan butuh sekitar 1 menit untuk bangun.

## Batas paket gratis Cloudflare

100.000 request per hari, dipakai bersama oleh semua pengguna relay; reset pukul 00:00 UTC (07:00 WIB).
Lihat [harga Durable Objects](https://developers.cloudflare.com/durable-objects/platform/pricing).
Cloudflare Pages tidak bisa mendefinisikan Durable Object, jadi relay ini berupa Worker (`*.workers.dev`).

## Keamanan dan privasi

- Isi donasi (nama, jumlah, pesan) lewat relay ini dan tidak disimpan.
- Webhook Token tetap di PC pengguna. Tanda tangan diperiksa oleh aplikasi, bukan oleh relay.
  Kalau token dikosongkan, siapa pun yang tahu URL webhook bisa mengirim donasi palsu.
- Donasi yang datang saat aplikasi tertutup tidak disimpan; relay membalas `503`.
