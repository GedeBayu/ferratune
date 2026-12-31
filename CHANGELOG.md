# Changelog

Semua perubahan penting FerraTune dicatat di sini.
Format mengikuti [Keep a Changelog](https://keepachangelog.com/id/1.1.0/),
dan penomoran versi mengikuti [Semantic Versioning](https://semver.org/lang/id/).

## [Unreleased]

### Added

- v0.2.0-alpha.13: Soundboard satu pad dalam satu waktu — menekan
  pad yang sama mengulang dari awal, pad lain menghentikan pad
  sebelumnya, tidak ada suara bertumpuk.
- v0.2.0-alpha.12: perbaikan hotkey Soundboard — angka baris atas
  dan numpad dianggap tombol yang sama, label hotkey diperjelas,
  pemantau hotkey mencatat log saat aktif, glyph tombol Putar yang
  tidak tampil dihapus.
- v0.2.0-alpha.11: Soundboard natif tahap 1 — tab baru, pad dari
  berkas audio pemilik (mp3/wav/ogg/flac), output dipilih sendiri
  (arahkan ke VoiceMeeter Input), monitor lokal, hotkey global per
  pad, berhenti semua, pad tersimpan antar-restart. Routing per pad
  dan auto-duck menyusul tahap 2.
- v0.2.0-alpha.10: tiga penyempurnaan dari eksperimen web Gemini
  (ferratune-web): sens setara di DPI lain pada konverter RenAccel,
  ringkasan total ukuran aplikasi tampil di Deep Uninstaller, dan
  total ukuran pada kartu Berkas terbesar. Soundboard dibahas
  sesudahnya sebagai modul tersendiri.
- v0.2.0-alpha.9: layout KeyRemapper tidak lagi menumpuk — kartu
  mapping sederhana dan kombinasi ditumpuk vertikal selebar panggung,
  halaman bisa di-scroll.
- v0.2.0-alpha.8: log live satu sink in-memory untuk semua panel,
  cermin ke ferratune.log maks 50 baris, polling panel 250 ms.
- v0.2.0-alpha.7: guard dari audit log pemilik — purge standby hanya
  >=88% + jeda 10 menit, VoiceMixer deadband, RenAccel tidak kirim
  ulang profil sama, debounce kombinasi 350 ms, error registry
  DeepUninstaller rinci, log maks 50 baris terbaru.
- v0.2.0-alpha.6: perbaikan Win+Shift+S KeyRemapper via protokol
  ms-screenclip (suntikan ditelan hook keyboard global aplikasi depan),
  fallback suntikan + log.
- v0.2.0-alpha.5: command bar berfungsi (Ctrl+K, bahasa sehari-hari,
  parser lokal) + checkpoint konfigurasi dan restore point jujur.
- v0.2.0-alpha.4: profil skenario otomatis — Mode Valorant (Valorant),
  Mode Kuliah (Revit/SketchUp, daftar tutup sopan terpisah), Mode Santai
  manual, saklar Profil Otomatis, tombol manual di Dashboard.
- v0.2.0-alpha.3: Skor Kesehatan di Dashboard — inti arc-reactor,
  formula ketat transparan (RAM, single-channel, disk, CPU, uptime,
  aplikasi terberat), rincian pengurang bisa dibuka, rekomendasi
  dengan tombol ke modul terkait, tombol BOOST.
- v0.2.0-alpha.2: perbaikan tumpang tindih shell HUD dari
  screenshot pemilik — margin luar panel kaca dihilangkan, rail dan
  telemetri tidak lagi menimpa panggung tengah, command bar ringkas.
- v0.2.0-alpha.1: shell HUD JARVIS x Yukino tahap pertama — rail
  kapsul kaca kiri dengan medalion Yukino dan ikon squircle modul
  (nama saat hover), status bar atas, telemetri kanan yang selalu
  terlihat (CPU/RAM/disk + sparkline), command bar bawah sebagai
  wadah visual (perintah menyusul di tahap profil). Perilaku semua
  modul tidak berubah. Perbaikan: baris TENTANG (GitHub/Email) kini
  benar-benar membuka tautan lewat handler bawaan Windows; area
  klik selebar baris dengan sorotan hover.
- v0.1.0: rilis penuh pertama. Installer Inno Setup per-pengguna
  (tanpa hak admin, shortcut Start Menu, opsi Desktop/autostart,
  komponen RawAccel opsional diunduh dari rilis resminya, VoiceMeeter
  tidak dibundel, uninstaller mempertahankan pengaturan kecuali
  dipilih hapus). Standar UI: kartu TENTANG di Pengaturan, nomor
  versi tidak ditampilkan di UI, Periksa Pembaruan dua klik (klik
  pertama catatan pembaruan, klik berikutnya dialog
  Unduh & Pasang / Nanti Saja).
- Milestone 49: perbaikan P1 dari review Alpha — Boost menutup
  aplikasi latar secara sopan (yang menolak dibiarkan + notifikasi,
  tidak pernah dipaksa; daftar default pengguna baru kosong), power
  plan jujur (GUID Ultimate Performance standar, kode keluar
  diperiksa, skema aktif diverifikasi, dikembalikan saat Auto Boost
  dimatikan di tengah Boost), helper admin hanya memakai path tetap
  di folder data FerraTune dan benar-benar membaca
  `--include-recent`, cache shader tidak dicentang default, label
  Memory Compression ganda dihapus.
- Milestone 48: perbaikan keamanan RAM & Service Optimizer dari
  review Alpha — backup service ditulis sebelum perubahan pertama
  (gagal menulis = tidak ada yang diubah), restore hanya menghapus
  backup untuk service yang berhasil dipulihkan dan menyebut yang
  gagal, tombol RAM/service berjalan di worker thread (jendela tidak
  membeku) dengan daftar kandidat dimuat ulang sesudah apply/restore
  supaya label Bersih selalu jujur.
- Milestone 47: info RAM & Service lebih jelas seperti versi PowerShell.
- Milestone 46: RAM & Service Optimizer di tab Valorant Boost
  (RAM penuh, service pihak ketiga ke Manual + restore,
  Memory Compression).
- Milestone 45: kombinasi KeyRemapper dikirim dengan jeda
  singkat dan tercatat di log saat terpicu.
- Milestone 44: Bind to master kembali diterapkan saat master
  berubah dari luar aplikasi, selisih tetap terjaga.
- Milestone 43: kolom KeyRemapper lebih ringkas agar tidak
  terpotong saat jendela tidak fullscreen.
- Milestone 42: keyboard visual KeyRemapper, validasi mapping
  dengan pesan error di UI dan log.
- Milestone 41: layout KeyRemapper dua kolom seperti aslinya
  dengan checkbox modifier Win/Ctrl/Alt/Shift.
- Milestone 40: updater cadangan lewat umpan rilis (anti batas
  API), log live KeyRemapper, tombol Tangkap lengkap.
- Milestone 39: log diagnostik live di semua tab; Bind hanya
  diterapkan saat slider master digeser.
- Milestone 38: tombol Tangkap untuk mengisi mapping KeyRemapper
  dengan menekan tombol/kombinasi langsung.
- Milestone 37: tab KeyRemapper (mapping sederhana/kombinasi,
  Copilot TAP latch, auto-pause Valorant).
- Milestone 36: Bind to master menjaga selisih volume aplikasi
  terhadap master.
- Milestone 35: Bind to master menjaga rasio volume aplikasi
  terhadap master (tanpa pembulatan persen).
- Milestone 34: Bind to master kini menyamakan volume aplikasi
  dengan volume master.
- Milestone 33: Bind to master diterapkan langsung saat slider
  master digeser, dengan catatan log.
- Milestone 32: VoiceMixer lengkap dengan volume per aplikasi dan
  Bind to master (tersimpan).
- Milestone 31: tab VoiceMixer (panel VoiceMeeter, audio Windows,
  log diagnostik).
- Milestone 30: grid parameter RenAccel benar-benar tiga kolom;
  sens Valorant konverter kini tersimpan.
- Milestone 29: penataan tab RenAccel dipadatkan (parameter
  dalam grid tiga kolom).
- Milestone 28: RenAccel dilengkapi seperti aslinya (tabel
  konverter, anisotropi, Gain Mode, area uji mouse, pratinjau
  settings.json & log).
- Milestone 27: opsi terapkan profil RenAccel aktif saat
  FerraTune dibuka (default aktif).
- Milestone 26: alias gamma/synchronousSpeed RawAccel ditambah.
- Milestone 25: nilai gamma dan synchronous speed RawAccel
  dipastikan positif (default 1.0 dan 5.0).
- Milestone 24: alias properti RawAccel dilengkapi (varian nama
  Y/X output DPI ratio dan kawan-kawan).
- Milestone 23: perbaikan nyata skema RawAccel (milestone 22
  ternyata tidak memuat properti barunya).
- Milestone 22: skema RawAccel dilengkapi dari kode sumbernya
  (Input speed calculation parameters dan properti wajib lain).
- Milestone 21: gabung settings RawAccel lebih dalam (blok accel
  ikut digabung) dan settings.json dicadangkan sebelum ditulis.
- Milestone 20: format settings.json disesuaikan persis skema
  RawAccel 1.6.1 (nama properti stretches, Gain / Velocity,
  Cap / Jump, mode motivity).
- Milestone 19: settings.json RawAccel digabung ke profil yang
  sudah ada supaya properti wajib versi RawAccel terbaru tidak hilang.
- Milestone 18: writer.exe RawAccel kini dipanggil dengan argumen
  path settings.json seperti RenAccel asli.
- Milestone 17: tab RenAccel: profil kurva RawAccel dengan grafik,
  konverter cm/360, profil otomatis Valorant/desktop lewat watcher
  latar, deteksi folder RawAccel.
- Milestone 16: Deep Uninstaller bisa diurutkan (nama, terbesar,
  terkecil) dan difilter (semua, bisa di-uninstall, terlindungi).
- Milestone 15: Deep Uninstaller dari RenClean sebagai sub-tab
  Cleaner: daftar aplikasi, uninstaller resmi, pindai sisa dengan
  pratinjau, folder ke Recycle Bin, registry dicadangkan dulu.
- Milestone 14: jendela tersembunyi penuh dari taskbar saat ke tray;
  deteksi Valorant Boost berjalan di thread latar sehingga tetap
  bekerja saat jendela tersembunyi.
- Milestone 13: tombol X ditangani di level native Windows
  (WM_CLOSE menjadi minimize ke tray), tidak lagi bergantung loop UI.
- Milestone 12: tombol tutup selalu meminimalkan ke tray, termasuk
  klik X kedua dan seterusnya; tombol Salin log diperbaiki.
- Milestone 11: tombol tutup meminimalkan ke tray (bukan
  menyembunyikan, yang menghentikan loop UI), aksi tray standby/cache
  berjalan langsung dari handler tray.
- Milestone 10: perbaikan akar bug jendela tidak muncul dari tray
  (permintaan tutup yang menetap menyembunyikan ulang jendela);
  identitas notifikasi dikembalikan agar notifikasi tetap muncul.
- Milestone 9: identitas notifikasi FerraTune (bukan Windows
  PowerShell), perbaikan label menu tray dan tombol Tampilkan dari tray.
- Milestone 8: Valorant Boost otomatis (power plan performa, timer
  1 ms, tutup aplikasi latar terdeteksi otomatis, cache web/shader,
  standby RAM otomatis di atas 75%), notifikasi Windows untuk setiap
  aksi, status dan aksi manual di tray, kartu rekomendasi. Prioritas
  proses game tidak diubah.
- Milestone 7: Startup Manager dengan deteksi dan kategori otomatis
  (sebaiknya tetap aktif / boleh dimatikan / pilihanmu), pilihan per
  entri, tombol matikan semua yang boleh dimatikan, toggle reversibel
  yang sama dengan Task Manager, cadangan keadaan awal.
- Milestone 6: header Cleaner dibekukan (judul, sub-tab, tombol
  pindai/analisis dan pemilih drive tetap terlihat; hanya hasil yang
  bergeser) dan menu samping diperbaiki (item aktif dengan aksen,
  kartu status di bawah).
- Milestone 5: perbaikan tampilan Analisis Ruang Disk (path panjang
  terpotong rapi, ukuran dan tombol sejajar, berkas sistem tidak bisa
  dihapus dari daftar) dan spinner kategori setelah pembersihan.
- Milestone 4: perluasan cleaner (cache Brave, Discord & VS Code,
  pilihan berkas sementara baru, cleaner disk lain per drive) dan
  Analisis Ruang Disk (folder/berkas terbesar, hapus ke Recycle Bin).
- Milestone 3: pemeriksa pembaruan di Pengaturan (otomatis saat dibuka
  atau manual, catatan rilis, unduh + verifikasi SHA-256 + pasang +
  buka ulang), log aplikasi yang bisa dilihat/disalin/dibersihkan,
  teks nama Windows di dashboard dihilangkan.
- Milestone 2: Disk & Windows Cleaner dengan pindai + pratinjau per
  kategori, konfirmasi sebelum menghapus, laporan hasil sebenarnya,
  kategori pengguna dan administrator (helper UAC dengan daftar izin),
  Recycle Bin dan cache browser sebagai pilihan manual.
- Milestone 1: kerangka aplikasi bertema Yukino Glass (sidebar Dashboard,
  Cleaner, Startup, Valorant Boost, Pengaturan), dashboard baca-saja
  (CPU, RAM, disk, GPU, versi Windows, aplikasi terberat yang bisa
  di-minimize), deteksi mode administrator, deteksi slot RAM +
  rekomendasi dual-channel, minimize ke system tray, konfigurasi dan
  log lokal, icon bulu F, dan CI Windows (fmt, clippy, test, build).
- Dokumen awal proyek: README, arsitektur teknis, roadmap, dan handoff.
- Keputusan desain MVP v0.1.0: dashboard, disk/Windows cleaner dengan
  pratinjau, startup manager reversibel, Valorant Boost dasar, installer
  Inno Setup, dan periksa pembaruan dari GitHub Releases.
