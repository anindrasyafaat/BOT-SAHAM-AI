# Bot Saham ala Warren Buffett (IDX + Telegram)

Mesin analisis saham Bursa Efek Indonesia berbasis prinsip Warren Buffett, ditulis dalam **Rust**.
Bot ini memberi skor kualitas bisnis, menghitung nilai intrinsik, lalu menentukan **zona beli**, **pemicu entry**, dan **sinyal jual**.
Semua hasil dikirim ke room chat **Telegram** secara terjadwal.

**100% gratis**: data Yahoo Finance, Telegram Bot API, dan GitHub Actions. Tidak ada API berbayar maupun langganan.

> Alat bantu analisis, bukan jaminan profit atau nasihat investasi berlisensi. Keputusan dan order tetap di tangan Anda.

## Apa yang dilakukan

| Kapan (WIB) | Tugas |
|---|---|
| Sabtu 08.00 | Memindai fundamental semua saham di `data/universe.txt`, lalu mengirim Top 10 |
| Senin–Jumat 16.30 | Mengirim sinyal harian (hanya yang statusnya berubah) |
| Senin–Jumat tiap 30 menit, malam & akhir pekan tiap 2 jam | Membalas perintah Telegram |

Perintah Telegram: `/analisa BBCA` · `/top` · `/posisi` · `/watchlist` · `/tambah KODE` · `/hapus KODE` · `/beli KODE HARGA LOT` · `/jual KODE HARGA LOT` · `/modal ANGKA` · `/chatid` · `/bantuan`

Contoh alert (modal Rp50 juta):

```
BBRI · ZONA BELI - tunggu konfirmasi
Harga 2.900 · Nilai intrinsik 4.332 · MoS 33,1% (syarat 25,0%)
Skor Buffett 81 (A) · data 100,0%
• Harga sudah murah, tunggu pemicu teknikal.
  Entry 1: ≤ 3.240 · 7 lot
  Entry 2: ≤ 2.910 · 8 lot
  Entry 3: ≤ 2.620 · 9 lot
RSI 39 · MA20 3.044 · MA50 2.959
```

Kode saham di setiap alert adalah tautan ke halaman saham tersebut di Stockbit.

## Dokumentasi

1. [Setup: menyambungkan bot ke room chat Telegram](docs/SETUP.md) (sekitar 10 menit, sekali saja)
2. [Strategi: skor Buffett, nilai intrinsik, aturan entry & jual](docs/STRATEGI.md)
3. [Workflow harian & manajemen risiko](docs/WORKFLOW.md)

## Struktur

```
src/
  yahoo.rs         data harga & laporan keuangan (Yahoo, tertunda ~10 menit)
  fundamentals.rs  ROE, DER, owner earnings, FCF, CAGR
  score.rs         skor Buffett 0-100 (aturan khusus bank)
  valuation.rs     DCF owner earnings, Graham number, excess return bank
  technical.rs     RSI, MA20/50, pemicu entry
  signals.rs       aturan beli bertahap, jual, investigasi kerugian
  telegram.rs      Telegram Bot API
  idx.rs           fraksi harga BEI, lot, fee
  main.rs          jadwal & perintah bot
data/
  universe.txt     daftar saham yang dipindai (edit bebas)
  config.json      parameter strategi (yield SBN, margin of safety, dll.)
  state.json       watchlist, posisi, jurnal (dibuat otomatis)
  fundamentals.json  cache skor & valuasi (dibuat otomatis)
```

## Menjalankan di komputer sendiri

```bash
cargo build --release
./target/release/bot-saham analyze BBCA          # analisa satu saham di terminal
./target/release/bot-saham cmd "/beli BBRI 3000 10"  # jalankan perintah bot tanpa Telegram
cargo test                                        # tes otomatis
```

Tanpa `TELEGRAM_BOT_TOKEN` dan `TELEGRAM_CHAT_ID`, semua pesan dicetak ke terminal.

## Catatan

- File `OKComputer_AI Trading Command Center.zip` adalah proyek lama dan tidak dipakai oleh bot ini.
- Repo ini **publik**, jadi `data/state.json` (posisi, modal, jurnal) bisa dilihat orang. Kalau ingin privat, ubah repo menjadi private di Settings. Kuota gratis 2.000 menit/bulan tetap cukup karena jadwal di atas memakai sekitar 800 menit/bulan.
