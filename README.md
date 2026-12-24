# FerraTune

**Ringan. Bersih. Siap main.**

FerraTune adalah aplikasi desktop Windows ringan (Rust + egui, satu file
`.exe`, tanpa Electron/webview) yang menggabungkan cleaner, optimizer, dan
alat bantu gaming pemiliknya dalam satu program bertema Yukino Glass.

> Status: milestone 48 (prerelease). Semua modul utama sudah tergabung dan
> teruji di laptop pemilik; installer Inno Setup adalah langkah berikutnya
> menuju v0.1.0 penuh. Unduh dari GitHub Releases, atau perbarui dari dalam
> aplikasi (Pengaturan > Periksa pembaruan).

![Dashboard FerraTune bertema Yukino Glass](docs/dashboard.png)

## Fitur

- **Dashboard**: CPU, RAM (termasuk deteksi slot single/dual-channel),
  disk, GPU, aplikasi terberat.
- **Cleaner**: Disk & Windows Cleaner dengan pindai/pratinjau per kategori
  sebelum menghapus, analisis ruang disk, dan Deep Uninstaller (sisa
  folder ke Recycle Bin, sisa registry di-backup dulu).
- **Startup Manager**: kategori otomatis (boleh dimatikan / pilihanmu /
  sebaiknya tetap aktif), reversibel lewat mekanisme StartupApproved.
- **Valorant Boost**: otomatis saat Valorant dibuka/ditutup, power plan,
  tutup aplikasi latar pilihan pengguna, bersihkan cache, standby RAM,
  notifikasi tiap tindakan, tray. Ditambah RAM & Service Optimizer
  (RAM penuh, service pihak ketiga ke Manual dengan backup/restore,
  Memory Compression).
- **RenAccel**: profil kurva mouse RawAccel (termasuk 1.7), grafik kurva,
  konverter eDPI/cm-per-360, profil otomatis game/desktop, terapkan saat
  aplikasi dibuka.
- **VoiceMixer**: panel VoiceMeeter Banana (Mic, Musik VAIO, Bus B1),
  volume Windows, volume per aplikasi, dan Bind to master yang menjaga
  selisih volume (aplikasi 2% di master 60% menjadi 4% saat master 62%).
- **KeyRemapper**: mapping sederhana dan kombinasi, keyboard visual 100%,
  tombol Copilot menjadi Right Ctrl mode TAP latch, auto-pause saat
  Valorant aktif. Catatan jujur: mapping bekerja normal di aplikasi lain;
  di dalam jendela FerraTune sendiri belum berfungsi dan untuk sementara
  dilewati atas keputusan pemilik.
- **Updater dalam aplikasi** dari GitHub Releases dengan verifikasi
  SHA-256, log diagnostik live yang bisa disalin/dibersihkan.

## Disclaimer Valorant Boost

FerraTune **bukan cheat** dan tidak berafiliasi dengan Riot Games. Program
ini tidak menyentuh, memodifikasi, atau menginjeksi proses Valorant maupun
Vanguard, tidak mengubah prioritas proses game, dan tidak menyediakan
macro, overlay, atau bypass anti-cheat.

## Prinsip

1. **Diskusi dulu** sebelum membangun fitur baru.
2. **Rust sebagai bahasa utama**, karena ringan.
3. **Selalu ada saran/rekomendasi**, termasuk rekomendasi untuk *tidak*
   melakukan sesuatu.
4. **Aman dan reversibel**: pratinjau dulu, tidak ada penghapusan diam-diam.
5. **Jujur soal performa**: tidak ada janji FPS naik.
6. Selesaikan fitur tertunda satu modul sebelum pindah ke modul berikutnya.
7. Log diagnostik harus live dan mencatat kegagalan, bukan diam.

Yang sengaja **tidak** ada: registry cleaner umum, FPS overlay, macro,
pengubahan prioritas proses game.

## Kontribusi

Repo ini publik dan sepenuhnya terbuka (The Unlicense) supaya siapa pun,
termasuk agent AI lain, bisa melanjutkan atau ikut berkontribusi. Mulai
dari [CONTRIBUTING.md](CONTRIBUTING.md) dan [HANDOFF.md](HANDOFF.md):
di sana ada aturan proyek, status terakhir, cara build/rilis, dan hal yang
belum selesai.

## Dokumen

- [Handoff untuk kontributor/agent berikutnya](HANDOFF.md)
- [Panduan kontribusi](CONTRIBUTING.md)
- [Arsitektur teknis](docs/ARCHITECTURE.md)
- [Desain Yukino Glass](docs/DESIGN.md)
- [Cara rilis](docs/RELEASING.md)
- [Roadmap](ROADMAP.md)
- [Changelog](CHANGELOG.md)

## Lisensi

[The Unlicense](LICENSE) — domain publik. Pakai, ubah, dan sebarkan
sebebasnya, tanpa kewajiban apa pun.
