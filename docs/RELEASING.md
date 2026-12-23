# Rilis FerraTune

Rilis dibuat per versi di GitHub Releases. Binary Windows dikompilasi
di mesin Linux pengembang dengan cross-compile (target MSVC yang sama
seperti CI), lalu diunggah sebagai aset rilis. CI GitHub tetap jalan
sebagai verifikasi di Windows asli, bukan jalur distribusi utama.

## Langkah

1. Pastikan `cargo fmt --check`, clippy (termasuk target Windows), dan
   `cargo test` lolos.
2. Cross-compile dari Linux:

   ```sh
   cargo xwin build --release --target x86_64-pc-windows-msvc
   ```

   Persiapan sekali saja: `rustup target add x86_64-pc-windows-msvc`,
   pasang `cargo-xwin` dan `llvm` (untuk `llvm-rc`, penyematan icon).
   Unduhan Windows SDK/CRT pertama kali besar; build berikutnya
   incremental dan cepat.
3. Kemas `ferratune.exe` sebagai `FerraTune.exe` dalam
   `FerraTune-v<versi>-windows-x64.zip`, buat berkas `.sha256` untuk
   zip tersebut.
4. Buat GitHub Release dengan tag `v<versi>` (prerelease untuk
   milestone yang belum lengkap), unggah zip + `.sha256` + `FerraTune.exe` + `FerraTune.exe.sha256` (aset exe dipakai updater dalam aplikasi), tulis
   catatan rilis berbahasa Indonesia: isi, cara menjalankan, dan
   batas kemampuan apa adanya.
5. Installer Inno Setup menyusul untuk rilis MVP lengkap; sebelum itu
   rilis berupa zip portable. Binary belum ditandatangani kode,
   jadi Windows SmartScreen mungkin memberi peringatan.

- Naikkan `CURRENT_VERSION` di `src/updater.rs` agar sama dengan tag
  rilis sebelum cross-compile; updater membandingkan versi itu dengan
  rilis terbaru di GitHub (termasuk prerelease).
