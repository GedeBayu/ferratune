# Arsitektur Teknis FerraTune

Dokumen ini adalah keputusan desain awal yang disepakati sebelum kode ditulis.
Aturan proyek: diskusi dulu, Rust sebagai bahasa utama, dan selalu sertakan
saran/rekomendasi (termasuk rekomendasi untuk tidak melakukan sesuatu).

## Target

- Windows 10/11 x64 (pengembangan dan pengujian utama di Windows 11).
- Satu file `FerraTune.exe`, tanpa Electron, tanpa webview, tanpa runtime
  tambahan, tanpa background service di MVP.
- Installer Inno Setup dengan icon dan uninstaller.
- Pembaruan dari GitHub Releases dengan verifikasi SHA-256.

Mesin target pengembangan: laptop gaming AMD Ryzen 7 7435HS, RTX 4050 Laptop
GPU 6 GB, RAM 12 GB DDR5 single-channel (1 dari 2 slot), dua SSD NVMe
512 GB, Windows 11 IoT Enterprise LTSC 25H2. Catatan desain dari mesin ini:

- Deteksi RAM satu slot dan rekomendasikan upgrade dual-channel; jangan
  berpura-pura "RAM cleaner" menyelesaikan bottleneck hardware.
- Cleaner hanya menyentuh drive sistem (C:) secara default; drive data dan
  USB harus dipilih eksplisit oleh pengguna.
- Windows LTSC sudah ramping, jadi service optimizer (v0.2) harus ekstra
  hati-hati dan ekspektasi hasilnya kecil.

## Gambaran umum

```text
┌────────────────────────────────────────────────────────┐
│ UI egui (thread utama)                                 │
│ Dashboard │ Cleaner │ Startup │ Valorant Boost │ Atur  │
└──────────────┬─────────────────────────────────────────┘
               │ perintah + event progres (channel)
┌──────────────▼─────────────────────────────────────────┐
│ Worker threads (scan, hapus, jaringan, proses)         │
│ UI tidak pernah memblokir; semua tugas bisa dibatalkan │
└──────────────┬─────────────────────────────────────────┘
               │
┌──────────────▼─────────────────────────────────────────┐
│ Platform Windows (crate `windows`)                     │
│ Known Folders, registry, power plan, proses, tray      │
└────────────────────────────────────────────────────────┘
```

Prinsip: thread UI hanya menggambar dan menerima input. Scan disk,
penghapusan, enumerasi proses, dan HTTP berjalan di worker thread dan
melaporkan progres lewat channel. Setiap tugas panjang punya token
pembatalan.

## Struktur repo (rencana)

```text
ferratune/
├── Cargo.toml
├── src/
│   ├── main.rs            # titik masuk, manifest, tray, jendela egui
│   ├── app.rs             # state aplikasi dan routing tab
│   ├── ui/                # dashboard, cleaner, startup, boost, settings
│   ├── core/              # tipe domain murni, tanpa dependensi Windows
│   ├── features/
│   │   ├── dashboard.rs   # info CPU/RAM/disk/GPU
│   │   ├── cleaner.rs     # definisi kategori, scan, hapus aman
│   │   ├── startup.rs     # enumerasi + aktif/nonaktif reversibel
│   │   ├── boost.rs       # tutup aplikasi pilihan, power plan
│   │   └── updater.rs     # GitHub Releases + SHA-256
│   ├── platform/          # pembungkus Win32 yang tipis dan teruji
│   ├── config.rs          # config.toml di %APPDATA%\FerraTune
│   └── logging.rs         # log lokal di %LOCALAPPDATA%\FerraTune\logs
├── assets/                # ferratune.ico (multi-ukuran) dan sumber icon
├── installer/
│   └── ferratune.iss      # skrip Inno Setup
├── docs/
│   └── ARCHITECTURE.md
├── .github/workflows/     # CI + rilis
├── README.md
├── ROADMAP.md
├── CHANGELOG.md
├── HANDOFF.md
└── LICENSE                # The Unlicense
```

Satu crate dulu, bukan workspace banyak crate. Modul dipisah berdasarkan
fitur; `core` tidak boleh bergantung pada Windows supaya logika pentingnya
bisa diuji unit test di mana saja. Workspace baru dipertimbangkan kalau
ukuran kode memang menuntutnya.

## Dependensi kandidat

Versi persis diverifikasi saat pembangunan dimulai; daftar ini adalah arah,
bukan kunci mati.

| Kebutuhan | Kandidat | Catatan |
| --- | --- | --- |
| GUI | `eframe` / `egui` | Rust murni, ringan, tanpa webview |
| Info sistem | `sysinfo` | CPU, RAM, proses, disk |
| Win32 | `windows` | registry, Known Folders, power plan, Shell |
| Tray | `tray-icon` | minimize ke system tray |
| Konfigurasi | `serde` + `toml` | `config.toml` yang bisa dibaca manusia |
| HTTP updater | `ureq` (rustls) | sinkron dan ringan; tanpa runtime async |
| Hash | `sha2` | verifikasi checksum installer |
| Versi | `semver` | perbandingan versi rilis |

Rekomendasi: **tanpa Tokio di MVP**. Semua pekerjaan latar cukup dengan
thread standar + channel. Runtime async hanya ditambah bila ada kebutuhan
nyata, bukan karena kebiasaan.

## Model hak akses (privilege)

- Aplikasi berjalan sebagai pengguna biasa (`asInvoker`), **bukan** admin
  secara default.
- Tindakan yang butuh admin (mis. temp sistem, cache Windows Update)
  dijalankan lewat mode helper terekskalasi dari exe yang sama, misalnya
  `FerraTune.exe --elevated-task <id-kategori>`, yang memicu prompt UAC.
- Helper hanya menerima ID kategori dari daftar yang diizinkan (allowlist).
  Ia **tidak** menerima path bebas, perintah bebas, atau argumen shell dari
  proses utama, dan memvalidasi ulang targetnya sendiri sebelum menghapus.
- Kalau pengguna menolak UAC, kategori itu dilewati dan dicatat di log;
  aplikasi tetap berjalan normal.

## Mesin cleaner

Kategori pembersihan didefinisikan secara deklaratif: nama, penjelasan
bahasa manusia, akar folder (dari Known Folders / variabel lingkungan
resmi), pola file, umur minimum, dan apakah butuh admin.

Aturan keamanan penghapusan:

1. Scan dulu, tampilkan pratinjau ukuran per kategori; tidak ada yang
   dihapus sebelum pengguna mencentang dan menekan tombol bersihkan.
2. Path dinormalisasi (canonicalize) dan wajib berada di bawah akar
   kategori yang diizinkan; di luar itu ditolak.
3. Symlink/junction tidak diikuti keluar dari akar kategori.
4. File terkunci atau sedang dipakai dilewati dan dilaporkan, tidak dipaksa.
5. Recycle Bin dikosongkan lewat API Shell resmi, bukan menghapus folder
   `$Recycle.Bin` secara manual.
6. Laporan akhir menyebut berapa byte yang benar-benar bebas, bukan
   perkiraan sebelum penghapusan.
7. Tidak ada registry cleaner. Manfaatnya kecil, risikonya nyata.

## Startup manager

- Sumber: kunci registry `Run` (HKCU dan HKLM) dan folder Startup.
  Task Scheduler dipertimbangkan setelah MVP.
- Menonaktifkan memakai mekanisme `StartupApproved` yang sama seperti
  Task Manager, sehingga reversibel dan konsisten dengan Windows.
- Setiap entri menampilkan nama, penerbit/path, dan label rekomendasi:
  aman dinonaktifkan, sebaiknya dibiarkan, atau jangan disentuh.
- Kondisi awal disimpan sebagai backup JSON sebelum perubahan pertama.

## Valorant Boost

Batas aman yang tidak boleh dilanggar:

- Tidak menyentuh proses Valorant/Vanguard: tanpa injeksi, tanpa membaca
  atau menulis memori game, tanpa mengubah prioritas proses, tanpa overlay,
  tanpa macro, tanpa bypass anti-cheat.
- Aplikasi background yang ditutup **dipilih sendiri oleh pengguna** dari
  daftar; penutupan sopan dulu (pesan tutup jendela), paksa hanya setelah
  konfirmasi. Proses sistem, Riot Client, Vanguard, dan FerraTune sendiri
  masuk daftar yang tidak bisa dipilih.
- Power plan diganti lewat API resmi Windows; GUID power plan sebelumnya
  disimpan dan dikembalikan saat mode boost selesai.
- Pembersihan cache bersifat opsional dan tidak dicentang secara default,
  karena cache shader yang dihapus harus dibangun ulang dan bisa
  menyebabkan stutter di awal permainan.
- Checklist pra-main: charger tercolok, mode performa laptop, aplikasi
  berat tertutup, koneksi stabil. FerraTune memberi rekomendasi, bukan
  janji FPS.

## Dashboard

- Angka apa adanya dari `sysinfo` dan API Windows; tanpa "skor kesehatan"
  buatan.
- RAM: total, terpakai, tersedia, dan proses terberat. Deteksi jumlah
  slot/modul RAM (untuk rekomendasi dual-channel) lewat WMI
  `Win32_PhysicalMemory` di worker thread, dengan fallback "tidak
  diketahui" bila gagal.
- Disk: kapasitas dan ruang bebas per drive, dengan peringatan bila drive
  sistem hampir penuh.

## Updater

- Endpoint: GitHub Releases API untuk repo publik ini; tanpa token yang
  ditanam di aplikasi.
- Bandingkan versi dengan `semver`; tampilkan changelog rilis.
- Aset rilis: `FerraTune-Setup-vX.Y.Z.exe` dan berkas `.sha256` pendamping.
- Unduh ke folder temp, verifikasi SHA-256, lalu jalankan installer hanya
  setelah persetujuan pengguna. Tidak ada update diam-diam.
- Tangani rate limit dan kegagalan jaringan dengan pesan yang jelas;
  kegagalan update tidak boleh mengganggu fitur lain.

## Konfigurasi, log, dan privasi

- Konfigurasi: `%APPDATA%\FerraTune\config.toml`.
- Log dan backup state: `%LOCALAPPDATA%\FerraTune\`.
- Tanpa telemetri, tanpa akun. Satu-satunya akses jaringan adalah
  pemeriksaan pembaruan ke GitHub, dan itu pun bisa dimatikan.
- Log bisa mengandung path dengan nama pengguna Windows; fitur ekspor log
  (bila ada) wajib menyamarkan nama pengguna terlebih dahulu.

## Build dan rilis

- GitHub Actions di `windows-latest`: `cargo fmt --check`,
  `cargo clippy`, `cargo test`, lalu build rilis.
- Installer dibangun dari `installer/ferratune.iss` (Inno Setup) lengkap
  dengan `assets/ferratune.ico`.
- Rilis dipicu tag `vX.Y.Z`; artefak installer + checksum diunggah ke
  GitHub Releases.
- Code signing belum ada di awal, jadi SmartScreen mungkin menampilkan
  peringatan pada installer pertama. Ini dicatat jujur di catatan rilis;
  penandatanganan dipertimbangkan bila proyek berlanjut.

## Pengujian

- Unit test untuk logika murni: keamanan path cleaner, parsing konfigurasi,
  perbandingan versi, definisi kategori.
- Test scan/hapus memakai folder fixture sementara, tidak pernah folder
  sistem sungguhan.
- Uji manual di mesin target dan, untuk fitur berisiko (cleaner sistem,
  service optimizer v0.2), di VM Windows dengan snapshot.

## Di luar cakupan MVP

- Service optimizer (v0.2, katalog service aman + backup + restore).
- Jadwal pembersihan otomatis, pencari file besar/duplikat (v0.3).
- Registry cleaner, RAM purge paksa, FPS overlay, macro, driver updater,
  antivirus: tidak direncanakan.
