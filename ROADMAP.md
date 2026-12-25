# Roadmap FerraTune

Status: v0.1.0, rilis penuh pertama. Semua modul utama tergabung. Urutan bisa berubah setelah
diskusi, sesuai aturan proyek: diskusi dulu sebelum membangun.

## Selesai

- [x] Kerangka egui Yukino Glass, dashboard, tray sembunyi dari taskbar
- [x] Disk & Windows Cleaner, analisis ruang disk, Deep Uninstaller
- [x] Startup Manager reversibel dengan kategori otomatis
- [x] Valorant Boost otomatis + notifikasi + standby RAM
- [x] Updater dalam aplikasi + SHA-256 (+ jalur cadangan anti batas API)
- [x] RenAccel (RawAccel 1.7), VoiceMixer (Bind menjaga selisih),
      KeyRemapper (keyboard visual 100%, Copilot TAP latch)
- [x] RAM & Service Optimizer (RAM penuh, service ke Manual + restore,
      Memory Compression) — teruji pemilik
- [x] Log diagnostik live di semua tab

## Berikutnya

- [x] Installer Inno Setup: instalasi per-pengguna, shortcut Start Menu
      (notifikasi bernama FerraTune), komponen RawAccel opsional
- [x] Kunci v0.1.0 sebagai rilis penuh (bukan prerelease)
- [ ] v0.2 HUD JARVIS x Yukino (rail kaca kiri)
- [ ] Optimasi CI (cache dependensi dan sebagainya), di akhir

## Ditunda / dilewati

- KeyRemapper di dalam jendela FerraTune sendiri: dilewati atas keputusan
  pemilik; mapping normal di aplikasi lain.
- Jadwal pembersihan otomatis, pencari duplikat: belum diputuskan.

## Tidak akan ada

Registry cleaner umum, FPS overlay, macro, pengubahan prioritas proses
game, atau apa pun yang menyentuh Valorant/Vanguard.
