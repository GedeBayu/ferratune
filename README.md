# FerraTune

**Ringan. Bersih. Siap main.**

FerraTune adalah aplikasi desktop Windows yang ringan, ditulis dengan Rust dan egui, untuk:

- membersihkan disk dan cache Windows dengan pratinjau sebelum menghapus;
- memantau RAM dan aplikasi background terberat;
- mengatur aplikasi startup secara reversibel;
- menyiapkan laptop sebelum bermain Valorant (mode **Valorant Boost**);
- memeriksa pembaruan dari GitHub Releases.

> Status: milestone 1 selesai dibangun — kerangka aplikasi + dashboard
> bertema Yukino Glass. Cleaner, Startup Manager, dan Valorant Boost
> menyusul di milestone berikutnya. Belum ada rilis/installer.

![Dashboard FerraTune bertema Yukino Glass](docs/dashboard.png)

## Disclaimer Valorant Boost

FerraTune **bukan cheat** dan tidak berafiliasi dengan Riot Games.

Program ini tidak menyentuh, memodifikasi, atau menginjeksi proses Valorant maupun Vanguard, tidak mengubah prioritas proses game, tidak menyediakan macro, overlay, atau bypass anti-cheat. Valorant Boost hanya membantu hal-hal di sisi sistem sebelum bermain: menutup aplikasi background yang dipilih sendiri oleh pengguna, mengganti power plan Windows, dan membersihkan cache sistem bila pengguna mencentangnya.

## Prinsip

1. **Diskusi dulu** sebelum membangun fitur baru.
2. **Rust sebagai bahasa utama**, karena ringan: satu file `.exe`, tanpa Electron/webview.
3. **Selalu ada saran/rekomendasi**, termasuk rekomendasi untuk *tidak* melakukan sesuatu.
4. **Aman dan reversibel**: scan dan pratinjau dulu, tidak ada penghapusan diam-diam, perubahan bisa dikembalikan.
5. **Jujur soal performa**: tidak ada janji FPS naik. RAM kosong besar bukan tujuan; cache yang dihapus paksa bisa menyebabkan stutter.

Yang sengaja **tidak** ada: registry cleaner, RAM purge paksa, FPS overlay, macro, dan penghapusan proses sembarangan.

## MVP v0.1.0

- Dashboard CPU, RAM, disk, GPU, dan versi Windows
- Disk & Windows Cleaner dengan scan pratinjau per kategori
- Startup Manager yang reversibel
- RAM & Valorant Boost dasar (tutup aplikasi pilihan pengguna, power plan, cache opsional)
- Pengaturan, minimize ke system tray
- Installer Inno Setup lengkap dengan icon
- Periksa pembaruan dari GitHub Releases dengan verifikasi checksum SHA-256

Service optimizer direncanakan untuk v0.2 dengan daftar service aman, backup kondisi awal, dan restore satu klik. Lihat [ROADMAP.md](ROADMAP.md).

## Dokumen

- [Arsitektur teknis](docs/ARCHITECTURE.md)
- [Desain Yukino Glass](docs/DESIGN.md)
- [Roadmap](ROADMAP.md)
- [Changelog](CHANGELOG.md)
- [Handoff untuk kontributor/agent berikutnya](HANDOFF.md)

## Lisensi

[The Unlicense](LICENSE) — domain publik. Pakai, ubah, dan sebarkan sebebasnya, tanpa kewajiban apa pun.

---

*FerraTune is a lightweight Windows desktop app written in Rust (egui) for safe disk/cache cleanup, RAM and startup management, and a pre-game preparation mode. It is not a cheat and is not affiliated with Riot Games. Released into the public domain under the Unlicense.*
