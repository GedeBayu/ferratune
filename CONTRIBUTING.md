# Berkontribusi ke FerraTune

Terima kasih sudah mau membantu. Repo ini publik dan berlisensi
The Unlicense, jadi kamu bebas fork, mengubah, dan mengirim pull request.

## Sebelum mulai

1. Baca [HANDOFF.md](HANDOFF.md) sampai habis: aturan proyek, keputusan
   yang sudah diambil, dan status terakhir ada di sana. Jangan membatalkan
   keputusan pemilik tanpa diskusi.
2. Baca [docs/DESIGN.md](docs/DESIGN.md) untuk tema Yukino Glass dan
   [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) untuk struktur kode.
3. Aturan pemilik yang tidak boleh dilanggar:
   - Diskusi dulu sebelum membangun fitur baru; selalu sertakan rekomendasi.
   - Rust bahasa utama.
   - Valorant Boost bukan cheat: jangan menyentuh proses game/Vanguard,
     jangan mengubah prioritas proses, tanpa macro/overlay/bypass.
   - Selesaikan fitur tertunda satu modul sebelum pindah modul.
   - Pengaturan/profil pengguna harus bertahan antar-update.
   - Log diagnostik live; jangan menolak input tidak valid secara diam-diam.

## Build

Butuh Rust stable. Di Windows:

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

Dari Linux, exe Windows di-cross-compile dengan cargo-xwin; lihat
[docs/RELEASING.md](docs/RELEASING.md). Perilaku khusus Windows (tray,
notifikasi, hook keyboard, driver RawAccel, VoiceMeeter) hanya bisa
diuji tuntas di Windows asli; sebutkan di PR apa yang belum teruji.

## Pull request

- Satu PR satu fitur/perbaikan yang koheren.
- Sertakan ringkasan perubahan, alasan, dan cara mengujinya.
- Perbarui CHANGELOG.md dan HANDOFF.md bila status proyek berubah.
- Jangan memasukkan data pribadi (path pengguna, screenshot berisi
  identifier, token) ke repo.
