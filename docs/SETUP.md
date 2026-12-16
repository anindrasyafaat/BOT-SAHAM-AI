# Setup: menyambungkan bot ke room chat Telegram

Butuh sekitar 10 menit, sekali saja. Semuanya gratis.

## 1. Buat bot di Telegram

1. Buka Telegram, cari **@BotFather** (centang biru), lalu tekan **Start**.
2. Kirim `/newbot`.
3. Isi nama bot, misalnya `Saham Buffett Anindra`.
4. Isi username yang berakhiran `bot`, misalnya `saham_buffett_anindra_bot`.
5. BotFather membalas dengan **token** seperti `123456789:AA...`. Simpan baik-baik.

> **Jangan pernah** menempel token di chat, di kode, atau di file repo. Token hanya ditaruh sebagai GitHub Secret (langkah 3). Siapa pun yang memegang token bisa mengendalikan bot Anda.

## 2. Siapkan room chat

Pilih salah satu.

**A. Grup (room chat bersama)**
1. Buat grup Telegram baru, misalnya `Sinyal Saham`.
2. Tambahkan bot Anda sebagai anggota.
3. Agar bot bisa membaca perintah seperti `/analisa BBCA` di grup, buka @BotFather → `/setprivacy` → pilih bot → **Disable**. Cara lain: jadikan bot admin grup.

**B. Chat pribadi**
Buka bot Anda, lalu tekan **Start**.

Lalu, di grup atau chat pribadi tersebut, kirim `/chatid`.

## 3. Simpan token di GitHub Secrets

1. Buka repo di GitHub → **Settings** → **Secrets and variables** → **Actions** → **New repository secret**.
2. Buat secret `TELEGRAM_BOT_TOKEN` berisi token dari BotFather.

## 4. Ambil ID chat

1. Buka tab **Actions** → **bot-saham** → **Run workflow**, pilih `chatid`, lalu jalankan.
2. Buka hasil run, lalu langkah **Jalankan chatid**. Di sana tercantum baris seperti:
   ```
   -1001234567890  supergroup  Sinyal Saham
   ```
   ID grup diawali tanda minus. Untuk chat pribadi, ID-nya berupa angka positif.
3. Buat secret kedua `TELEGRAM_CHAT_ID` berisi angka tersebut, termasuk tanda minusnya.

Kalau daftarnya kosong, kirim `/chatid` lagi di grup lalu ulangi langkah 1. Telegram hanya menyimpan pesan baru selama 24 jam.

## 5. Uji koneksi

Jalankan **Run workflow** dengan pilihan `setup`. Bot akan:
- mendaftarkan menu perintah (muncul saat Anda mengetik `/`), dan
- mengirim pesan "✅ Bot terhubung ke room chat ini" ke room chat Anda.

Setelah itu, jalankan `weekly` sekali untuk mengisi skor semua saham (sekitar 3 menit). Sesudahnya, jadwal otomatis berjalan sendiri.

## 6. Atur modal (opsional)

Kirim `/modal 50000000` di room chat. Rencana entry akan menampilkan jumlah lot, dengan maksimal 15% modal per saham.

## Keamanan

- Bot **hanya** melayani perintah dari chat yang ID-nya ada di `TELEGRAM_CHAT_ID`. Orang lain yang menemukan bot Anda tidak bisa memakainya, kecuali untuk `/chatid`.
- Bot tidak pernah meminta password Stockbit atau broker, dan tidak bisa melakukan order.

## Kenapa Stockbit tidak disambungkan langsung

Stockbit tidak menyediakan API publik resmi. Cara tidak resminya butuh token login akun Anda dan berisiko melanggar ketentuan layanan Stockbit. Sebagai gantinya:
- Setiap kode saham di alert adalah tautan ke `stockbit.com/symbol/KODE`, untuk melihat chart dan tick live lalu order manual.
- Watchlist bot (`/watchlist`) bisa Anda salin ke watchlist Stockbit.
- Harga Entry 1/2/3 dari bot bisa Anda pasang sebagai price alert di aplikasi Stockbit.

## Soal data tick live

Tidak ada sumber gratis dan legal untuk tick real-time IDX. Penyedia real-time seperti Invezgo mulai dari Rp499.900/bulan. Bot memakai Yahoo Finance yang tertunda sekitar 10 menit, dan itu cukup karena keputusan didasarkan pada valuasi dan harga penutupan. Untuk tick live saat akan order, pakai aplikasi Stockbit atau broker Anda.
