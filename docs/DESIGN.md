# Desain — Yukino Glass

Tema resmi FerraTune, diadaptasi dari template tema pemilik proyek
(ditetapkan 2026-12-17) untuk desktop.

- Latar full-screen: artwork banner diredupkan + overlay gradasi navy
  gelap supaya teks terbaca; konten melayang di atasnya.
- Kartu kaca: navy semi-transparan 50–55% alpha, border ice-blue tipis
  semi-transparan, sudut membulat 20, tanpa bayangan.
- Tombol kaca: semi-transparan ice-blue, sudut membulat 14, teks putih;
  aktif/terpilih lebih terang dengan glow.
- Palet: latar `#0B1220`, aksen ice-blue `#7FD4FF`, teks `#F5F9FF`,
  teks sekunder `#A9BCD6`, peringatan merah lembut `#FF9E9E`.
  Tanpa aksen hijau; status aman/aktif memakai glow ice-blue.
- Glow ice-blue pada angka/status terpenting, judul, dan garis grafik
  (glow + isian area transparan + grid ice-blue tipis).
- Header/sidebar: potret karakter + judul; aksen snowflake secukupnya.
- Ikon aplikasi: bulu membentuk huruf F, ice-blue/putih dengan aksen
  pita merah kecil, di atas kaca navy (`assets/ferratune.ico`).

## Aturan tampilan

- Jangan tampilkan nomor versi di UI.
- Jangan sebut bahasa pemrograman/teknologi di UI.
- Daftar/log panjang bisa di-minimize, default tertutup, state
  buka/tutup diingat.
- Label jujur: perkiraan disebut perkiraan, batas kemampuan
  dinyatakan apa adanya di UI.

## Catatan implementasi desktop

Efek kaca disimulasikan dengan panel semi-transparan + gradasi +
border di atas artwork yang sudah diredupkan (disiapkan di awal),
bukan blur per-frame, supaya aplikasi tetap ringan. Aset artwork
diperkecil/dikompres di `assets/`; berkas sumber beresolusi penuh
tidak ikut ke repo.

Artwork karakter adalah hasil generate untuk proyek ini. Karakter
aslinya adalah milik pemilik haknya masing-masing; proyek ini tidak
berafiliasi dengan mereka. Kode FerraTune sendiri dilepas dengan
Unlicense (lihat `LICENSE`).
