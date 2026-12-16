# Workflow harian & manajemen risiko

## Ritme kerja

| Kapan | Bot | Anda (5–15 menit) |
|---|---|---|
| **Sabtu pagi** | Mengirim Ringkasan mingguan Top 10 | Pilih 1–3 kandidat. `/analisa KODE` untuk detail. Baca laporan keuangan terakhirnya di Stockbit. Yang lolos: `/tambah KODE` |
| **Hari bursa 16.30** | Mengirim sinyal yang berubah | Kalau ada **BELI**: buka tautan Stockbit, cek chart, lalu pasang order limit di harga Entry. Kalau ada **JUAL/REVIEW**: baca alasannya, lalu putuskan |
| **Setelah order terisi** | – | Catat dengan `/beli KODE HARGA LOT` atau `/jual KODE HARGA LOT` agar bot memantau posisi |
| **Akhir Apr, Jul, Okt, Mar** | Laporan keuangan baru masuk di pemindaian Sabtu berikutnya | Untuk setiap posisi, tanyakan: apakah alasan saya membeli masih benar? |

Tip: pasang harga Entry 1/2/3 sebagai **price alert di Stockbit**. Dengan begitu Anda dapat notifikasi real-time dari Stockbit, sementara bot memberi konteks fundamentalnya.

## Arti status

| Status | Arti | Tindakan |
|---|---|---|
| BELI | Murah + bisnis bagus + ada konfirmasi teknikal | Pertimbangkan Entry 1 |
| ZONA BELI – tunggu konfirmasi | Murah tapi harga belum berhenti turun | Pantau; pasang alert |
| PANTAU | Bisnis bagus, belum cukup murah | Tunggu |
| MAHAL | > 30% di atas nilai intrinsik | Jangan kejar |
| LEWATI | Skor < 65 | Abaikan |
| DATA KURANG | Data gratis tidak lengkap | Analisa manual bila tertarik |
| TAHAN / TAMBAH | Untuk posisi yang dimiliki | Sesuai aturan di STRATEGI.md |
| JUAL SEBAGIAN / SEMUA | Sudah jauh di atas nilai intrinsik | Ambil untung bertahap |
| JUAL – fundamental rusak | Bisnis memburuk | Keluar walau rugi |
| REVIEW TESIS | Turun 20% | Cek ulang; jangan panik |

## Manajemen risiko

- **Maksimal 15% modal per saham** (lot di rencana entry sudah dibatasi).
- **Maksimal 35% modal per sektor.** Bot belum menghitung ini otomatis, jadi cek sendiri di `/posisi`.
- **Minimal 10% kas** untuk peluang saat pasar jatuh.
- **5–8 saham** sudah cukup terdiversifikasi untuk gaya Buffett.
- **Beli bertahap 3 kali.** Jangan habiskan jatah di Entry 1.
- **Jangan beli tanpa membaca** laporan keuangan dan berita terbaru emiten. Skor hanya penyaring.
- **Catat setiap transaksi.** Jurnal dan investigasi kerugian hanya berguna kalau datanya lengkap.

## Perawatan

| Kapan | Apa |
|---|---|
| Tiap 3 bulan | Perbarui `sbn_yield` di `data/config.json` sesuai yield SBN 10 tahun terbaru |
| Tiap 6 bulan | Sesuaikan `data/universe.txt` dengan konstituen IDX80 terbaru |
| Kalau bot diam | Buka tab **Actions** di GitHub, lalu lihat run yang gagal. GitHub menonaktifkan jadwal setelah 60 hari tanpa aktivitas, tetapi commit data otomatis dari bot menjaganya tetap aktif |

## Biaya

| Komponen | Biaya |
|---|---|
| Yahoo Finance | Gratis |
| Telegram Bot API | Gratis |
| GitHub Actions | Gratis tanpa batas (repo publik), atau sekitar 800 dari 2.000 menit gratis per bulan (repo privat) |
