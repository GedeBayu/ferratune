# Handoff FerraTune

Dokumen ini untuk siapa pun yang melanjutkan proyek ini, termasuk agent AI
lain. Baca ini dulu sebelum mengubah apa pun.

## Aturan proyek (dari pemilik)

1. **Berdiskusi terlebih dahulu** dan tidak langsung membuat/membangun
   program atau fitur baru tanpa kesepakatan.
2. **Rust adalah bahasa pemrograman utama** bila memungkinkan, karena
   terkenal sangat ringan.
3. **Selalu sediakan saran/rekomendasi**, termasuk bila rekomendasinya
   adalah untuk tidak melakukan sesuatu.

## Keputusan yang sudah diambil

- Nama program: **FerraTune** — tagline "Ringan. Bersih. Siap main."
- Target: Windows, aplikasi desktop ringan Rust + egui, satu file `.exe`.
- Satu program gabungan: disk & Windows cleaner, RAM & service optimizer,
  dan mode Valorant Boost.
- **Valorant Boost bukan cheat**: hanya alat bantu membersihkan cache dan
  menutup aplikasi background pilihan pengguna agar FPS stabil. Dilarang
  menyentuh proses Valorant/Vanguard, injeksi, overlay, macro, mengubah
  prioritas proses game, atau bypass anti-cheat.
- Installer memakai **Inno Setup**, lengkap dengan icon.
- Ada fitur **periksa pembaruan** dari GitHub Releases, supaya pengguna
  tidak mengunduh program dari chat.
- Repo GitHub **publik** dan **sepenuhnya terbuka tanpa batasan**
  (The Unlicense), supaya prosesnya tercatat dan bisa dilanjutkan agent
  lain bila pemilik berganti agent.
- MVP v0.1.0 disepakati: dashboard, cleaner dengan pratinjau, startup
  manager reversibel, Valorant Boost dasar, pengaturan/tray, installer
  Inno Setup, update check + SHA-256.
- Tidak ada registry cleaner umum, FPS overlay, atau macro. Lihat `ROADMAP.md` dan
  `docs/ARCHITECTURE.md`.

## Status terakhir (v0.2.0-alpha.13, 2026-12-31)

Semua modul utama sudah tergabung dan sebagian besar teruji di laptop
pemilik. Prerelease per milestone ada di GitHub Releases; updater dalam
aplikasi mengambilnya (dengan jalur cadangan umpan rilis bila API GitHub
kena batas 403).

- Dashboard, Cleaner + analisis disk + Deep Uninstaller, Startup Manager:
  selesai dan teruji.
- Valorant Boost: selesai dan teruji (otomatis buka/tutup game, power
  plan, tutup aplikasi latar pilihan, cache, standby RAM, notifikasi,
  tray sembunyi dari taskbar). Prioritas proses game TIDAK diubah.
- RenAccel: selesai dan teruji, termasuk skema settings RawAccel 1.7,
  terapkan profil saat aplikasi dibuka, layout grid ringkas, sens
  Valorant tersimpan.
- VoiceMixer: selesai; panel VoiceMeeter terhubung, volume per aplikasi,
  Bind to master menjaga SELISIH (aplikasi 2% di master 60% menjadi 4%
  saat master 62%) dan mengikuti perubahan master dari luar aplikasi.
- KeyRemapper: mapping, keyboard visual 100%, Copilot TAP latch, dan
  auto-pause bekerja; mapping di dalam jendela FerraTune sendiri belum
  berfungsi dan DILEWATI atas keputusan pemilik (2026-12-25). Jangan
  menghabiskan putaran tes pemilik untuk ini tanpa persetujuan baru.
- RAM & Service Optimizer (milestone 46-47, dari ram_optimizer pemilik):
  RAM penuh, service pihak ketiga Automatic ke Manual dengan
  backup/restore, Memory Compression, info RAM saat ini dan pesan
  Bersih seperti versi PowerShell. Milestone 48 (perbaikan dari
  review Alpha, 2026-12-25): backup ditulis sebelum perubahan
  pertama dan restore mempertahankan backup untuk service yang
  gagal dipulihkan; tombol RAM/service di worker thread dengan
  daftar dimuat ulang sesudah apply/restore. Teruji di laptop
  pemilik 2026-12-25 (RAM penuh 5,7→3,3 GB, 0 kandidat service,
  Memory Compression Aktif, restore jujur tanpa backup; siklus
  apply/restore tidak teruji karena 0 kandidat).
- Milestone 49 (perbaikan P1 review Alpha, keputusan pemilik
  2026-12-25): Boost menutup aplikasi secara sopan, yang menolak
  dibiarkan + notifikasi, daftar default kosong; power plan jujur
  dan dikembalikan saat Auto Boost dimatikan; helper admin path
  tetap + `--include-recent` dibaca; cache shader tidak dicentang
  default; label Memory Compression ganda dihapus. Teruji di
  laptop pemilik 2026-12-25 (berjalan lancar).
- v0.1.0 (2026-12-25): installer Inno Setup per-pengguna +
  RawAccel opsional dari rilis resmi + kartu TENTANG + tanpa nomor
  versi di UI + Periksa Pembaruan dua klik. Teruji di laptop
  pemilik 2026-12-26 (installer, Dashboard, Pengaturan/TENTANG).
- v0.2.0-alpha.1 (2026-12-26, keputusan pemilik: shell dulu, Skor
  Kesehatan menyusul): rail kapsul kaca + status bar + telemetri
  kanan + command bar visual. Teruji pemilik 2026-12-26 (mantap,
  tapi panel tumpang tindih) — diperbaiki di alpha.2, menunggu
  uji ulang, lolos ("Bagus").
- v0.2.0-alpha.3 (2026-12-26): Skor Kesehatan formula ketat pilihan
  pemilik + rekomendasi beraksi. Teruji pemilik 2026-12-27: skor 92 persis.
- v0.2.0-alpha.4 (2026-12-27): profil skenario otomatis pilihan pemilik.
  Kartu terkonfirmasi screenshot pemilik 2026-12-27; pemicu otomatis
  Kuliah belum terkonfirmasi.
- v0.2.0-alpha.5 (2026-12-27): command bar + checkpoint. Equalizer
  ditolak pemilik (mengubah semua suara). Snipping terkonfirmasi log pemilik (ms-screenclip terbuka berulang).
- v0.2.0-alpha.7 (2026-12-28): guard audit log + log 50 baris.
  Menunggu uji pemilik.
- v0.2.0-alpha.8 (2026-12-28): log live satu sink. Log live terkonfirmasi screenshot pemilik.
- v0.2.0-alpha.9 (2026-12-28): layout KeyRemapper ditumpuk.
  Menunggu uji pemilik.
- v0.2.0-alpha.6 (2026-12-27): fix Win+Shift+S via ms-screenclip.
  Menunggu uji pemilik.
- Log diagnostik live di semua tab yang punya log.

Berikutnya, berurutan:

1. v0.2 HUD JARVIS x Yukino (rail kaca kiri terkunci 2026-12-25),
   sesudah v0.1.0 teruji pemilik.
2. Optimasi CI di akhir, setelah semua fitur selesai (keputusan pemilik).

## Mesin target pemilik

Lenovo Legion, AMD Ryzen 7 7435HS, RTX 4050 Laptop GPU 6 GB, RAM 12 GB
DDR5 single-channel (1 dari 2 slot terisi), dua SSD NVMe 512 GB,
Windows 11 IoT Enterprise LTSC 25H2.

Implikasi desain yang sudah dibahas:

- Bottleneck terbesar adalah RAM single-channel; program harus mendeteksi
  dan merekomendasikan upgrade dual-channel, bukan menjanjikan perbaikan
  lewat "RAM cleaner".
- Cleaner hanya drive sistem secara default; drive data/USB harus dipilih
  eksplisit.
- LTSC sudah ramping; service optimizer harus ekstra hati-hati.
- Jangan pernah memasukkan data pribadi pemilik (identitas perangkat,
  alamat IP, nama jaringan, foto layar asli) ke repo publik ini.

## Status saat ini

- [x] Nama, konsep, MVP, repo publik, dan lisensi disepakati
- [x] Arsitektur teknis awal ditulis (`docs/ARCHITECTURE.md`)
- [x] Repo publik dan dokumen awal dibuat
- [ ] Kerangka kode Rust/egui (belum dimulai, menunggu kesepakatan)
- [ ] Icon dan installer Inno Setup
- [ ] Rilis pertama di GitHub Releases

## Langkah berikutnya yang direkomendasikan

1. Sepakati milestone pertama yang kecil: kerangka egui + tab kosong +
   dashboard baca-saja, lalu commit.
2. Tambahkan CI (fmt, clippy, test, build Windows) sejak commit kode
   pertama.
3. Bangun cleaner dengan test keamanan path sebelum menyentuh folder
   sistem sungguhan.
4. Icon, installer Inno Setup, dan updater menyusul setelah fitur inti
   stabil; rilis pertama ditandai tag `v0.1.0`.

## Cara bekerja di repo ini

- Diskusikan perubahan besar dulu; perubahan kecil yang jelas boleh
  langsung dikerjakan.
- Commit kecil dan deskriptif; perbarui `CHANGELOG.md` untuk perubahan
  yang terlihat pengguna.
- Perbarui dokumen ini setiap ada keputusan baru, supaya handoff berikutnya
  tidak mengulang diskusi yang sudah selesai.
