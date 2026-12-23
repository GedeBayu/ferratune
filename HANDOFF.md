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
- Service optimizer ditunda ke v0.2. Tidak ada registry cleaner, RAM purge
  paksa, FPS overlay, atau macro. Lihat `ROADMAP.md` dan
  `docs/ARCHITECTURE.md`.

## Status terakhir

- Milestone 1 selesai: kerangka egui bertema Yukino Glass + dashboard
  baca-saja, deteksi admin otomatis, deteksi slot RAM, tray, konfigurasi
  dan log lokal, icon bulu F (`assets/ferratune.ico`), CI Windows.
- Tema resmi: Yukino Glass, lihat `docs/DESIGN.md`. Aturan tampilan:
  tanpa nomor versi di UI, tanpa sebutan bahasa pemrograman di UI,
  daftar panjang bisa di-minimize (default tertutup, state diingat),
  label jujur.
- Artwork karakter hasil generate boleh naik ke repo atas keputusan
  pemilik (open source, tidak diperjualbelikan); catatan atribusi ada
  di `docs/DESIGN.md`.
- Milestone 2 selesai: Disk & Windows Cleaner (pindai/pratinjau per
  kategori, konfirmasi, laporan sebenarnya, helper admin UAC dengan
  daftar izin kategori, Recycle Bin + cache browser manual).
- Milestone 3: updater dalam aplikasi + log salin/bersihkan selesai;
  pemilik memprioritaskan updater agar update langsung dari software.
- Milestone 4: perluasan cleaner + analisis ruang disk selesai.
- Milestone 7: Startup Manager selesai.
- Milestone 8: Valorant Boost selesai; pengguna menyetujui saran
  tidak mengubah prioritas proses.
- Berikutnya: installer Inno Setup + ikon, lalu rilis v0.1.0 penuh;
  service optimizer v0.2; optimasi CI di akhir.
  sebelum membangun, sesuai aturan proyek. Optimasi CI ditunda sampai
  semua fitur selesai, atas keputusan pemilik.
- Batas Valorant Boost yang berlaku: tidak mengubah prioritas proses
  game. Usulan auto-boost sisi sistem (power plan, tutup aplikasi
  pilihan pengguna, senyapkan notifikasi, restore setelah game tutup)
  belum diputuskan final.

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
