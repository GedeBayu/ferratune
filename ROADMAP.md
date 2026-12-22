# Roadmap FerraTune

Status: desain disepakati, kode belum ditulis. Urutan ini bisa berubah
setelah diskusi, sesuai aturan proyek: diskusi dulu sebelum membangun.

## v0.1.0 — MVP

- [ ] Kerangka aplikasi egui: tab Dashboard, Cleaner, Startup, Valorant
      Boost, Pengaturan; tema gelap; minimize ke system tray
- [ ] Dashboard: CPU, RAM, disk, GPU, versi Windows, proses terberat
- [ ] Deteksi slot RAM dan rekomendasi dual-channel bila hanya satu modul
- [ ] Disk & Windows Cleaner: scan pratinjau per kategori, centang manual,
      laporan hasil, log
- [ ] Startup Manager reversibel dengan label rekomendasi
- [ ] Valorant Boost dasar: tutup aplikasi pilihan pengguna, power plan
      performa dengan restore, cache opsional, disclaimer bukan cheat
- [ ] Konfigurasi `config.toml`, log lokal, tanpa telemetri
- [ ] Icon aplikasi dan installer Inno Setup
- [ ] Periksa pembaruan dari GitHub Releases + verifikasi SHA-256
- [ ] CI GitHub Actions: fmt, clippy, test, build; rilis dari tag versi

## v0.2.0 — Service optimizer yang aman

- [ ] Katalog service kurasi manual dengan penjelasan bahasa manusia
- [ ] Profil: Aman, Gaming, dan Kembalikan ke semula
- [ ] Backup kondisi awal setiap service dan restore satu klik
- [ ] Daftar terlarang permanen: service keamanan Windows dan Vanguard
- [ ] Uji di VM dengan snapshot sebelum rilis

## v0.3.0 — Kenyamanan

- [ ] Jadwal pembersihan otomatis (opsional, default mati)
- [ ] Pencari file besar dan duplikat dengan pratinjau
- [ ] Profil persiapan untuk game lain selain Valorant
- [ ] Ekspor log dengan penyamaran nama pengguna

## Tidak direncanakan

- Registry cleaner
- RAM purge paksa / mengosongkan standby list
- FPS overlay, macro, mengubah prioritas proses game
- Driver updater, antivirus, "skor kesehatan" buatan
- Apa pun yang menyentuh proses Valorant/Vanguard
