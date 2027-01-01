# Membuat style overlay sendiri

1. Buka `example.css` (ada di folder yang sama) dengan Notepad.
2. Ubah warna, ukuran, atau bentuk. Simpan sebagai file `.css`.
3. Di Henosis: LiveChat > Overlay > **Unggah CSS**, pilih file Anda, lalu tekan **Simpan**.
4. Overlay di OBS berubah dalam 2 detik. Style Anda ditumpuk di atas tema yang dipilih.

## Bagian yang bisa diubah

| Selector | Bagian |
|---|---|
| `#list` | Daftar pesan (posisi, jarak) |
| `.m` | Satu baris pesan |
| `.m.odd` | Baris selang-seling |
| `.m.gift`, `.m.system` | Pesan gift dan pesan sistem |
| `.who`, `.n` | Nama pengirim |
| `.p` | Logo platform |
| `.role` | Ikon favorit/moderator/member/verified |
| `.a` | Label jumlah gift |
| `.emote`, `.giftimg` | Emote dan gambar gift |
| `#alert` | Alert besar |

## Catatan

- Tambahkan `!important` kalau perubahan tidak terlihat.
- Ukuran file maksimal 200 KB. Hanya CSS; HTML dan JavaScript tidak dijalankan.
- Jangan pakai CSS dari sumber yang tidak Anda percaya: CSS bisa memuat gambar dari internet.
- Tampilan rusak? Tekan **Hapus style**, lalu Simpan.
