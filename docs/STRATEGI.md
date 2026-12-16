# Strategi: Buffett untuk IDX

Strateginya dibangun di atas tiga pertanyaan dari surat-surat Warren Buffett:
1. **Apakah bisnisnya bagus?** Bisnis bagus punya moat, ROE tinggi yang konsisten, dan utang rendah.
2. **Berapa nilainya?** Nilai bisnis adalah owner earnings masa depan yang didiskontokan ke hari ini.
3. **Apakah harganya jauh di bawah nilainya?** Selisihnya adalah margin of safety.

Analisis teknikal hanya dipakai untuk **timing**, agar tidak membeli saat harga masih jatuh bebas.

## 1. Skor Buffett (0–100)

Semua parameter ada di `src/score.rs`.

| Pilar | Bobot | Kriteria (non-bank) |
|---|---|---|
| Moat & kualitas | 35 | ROE rata-rata ≥ 20% (15 poin), ROE ≥ 15% setiap tahun (10), margin bersih ≥ 10% (5), margin kotor stabil, deviasi ≤ 3 poin persen (5) |
| Kekuatan keuangan | 20 | DER ≤ 0,5 (8), utang jangka panjang ≤ 3× laba (4), interest coverage ≥ 5× (4), current ratio ≥ 1,2 (4) |
| Owner earnings & kas | 20 | FCF positif setiap tahun (8), konversi FCF/laba ≥ 80% (6), owner earnings positif (6) |
| Pertumbuhan konsisten | 15 | Pertumbuhan EPS ≥ 10% (6), nilai buku per saham ≥ 8% (4), uji laba ditahan: setiap Rp1 laba ditahan menghasilkan ≥ Rp1 nilai pasar (5) |
| Ramah pemegang saham | 10 | Tanpa dilusi saham (5), dividen rutin (5) |

**Bank** memakai pilar berbeda karena DER dan FCF tidak bermakna untuk bank: ROE (25), ROA ≥ 1,5% (10), ekuitas/aset ≥ 14% (20), tidak ada tahun rugi (10), dan pertumbuhan laba (10). Tandai bank dengan kata `bank` di `data/universe.txt`.

**Owner earnings** = laba bersih + depresiasi − capex. Ini definisi Buffett dalam surat tahun 1986, dengan seluruh capex dianggap capex pemeliharaan agar hasilnya konservatif.

**Kelas:** A ≥ 80, B 65–79, C < 65 (dilewati).

**Data tidak lengkap:** kriteria yang datanya tidak tersedia di Yahoo tidak dihitung, lalu skor diskalakan. Kalau kurang dari 60% bobot yang punya data, bot menandai saham itu **DATA KURANG** dan tidak memberi sinyal.

## 2. Nilai intrinsik

Tingkat diskonto = yield SBN 10 tahun + premi risiko ekuitas (default 6,5% + 4% = 10,5%). Perbarui `sbn_yield` di `data/config.json` beberapa bulan sekali.

Nilai intrinsik akhir adalah **median** dari tiga model, supaya hasilnya tidak bergantung pada satu asumsi:

| Model | Non-bank | Bank |
|---|---|---|
| DCF 2 tahap | Basis = nilai terkecil antara owner earnings dan laba (median 3 tahun) | Basis = laba bersih |
| Earnings power | EPS ÷ diskonto (tanpa pertumbuhan) | sama |
| Pembanding | Graham number √(22,5 × EPS × BVPS) | P/BV wajar = (ROE − 3%) ÷ (diskonto − 3%) |

Pertumbuhan DCF memakai yang **terkecil** dari pertumbuhan EPS, pertumbuhan nilai buku, dan ROE × (1 − payout), dengan batas 15%. Tahun 1–5 tumbuh penuh, tahun 6–10 melambat ke 3%, lalu nilai terminal tumbuh 3%.

Laporan keuangan dalam USD (misalnya emiten batu bara) dikonversi ke Rupiah dengan kurs hari ini.

## 3. Aturan entry

Syarat: kelas A/B **dan** harga ≤ nilai intrinsik × (1 − MoS). MoS minimal 25% untuk kelas A dan 35% untuk kelas B.

| Tahap | Porsi jatah | Harga |
|---|---|---|
| Entry 1 | 33% | Nilai intrinsik × (1 − MoS) |
| Entry 2 | 33% | Entry 1 − 10% |
| Entry 3 | 34% | Entry 2 − 10% |

Jatah per saham adalah 15% modal. Harga sudah dibulatkan ke fraksi harga BEI, dan jumlah lot sudah memperhitungkan fee beli 0,15%.

**Pemicu teknikal** (minimal satu harus aktif untuk status **BELI**; tanpa pemicu statusnya **ZONA BELI – tunggu konfirmasi**):
- Harga tutup kembali di atas MA20 dengan volume ≥ 1,5× rata-rata 20 hari (dalam 3 hari terakhir).
- RSI(14) naik melewati 30 (dalam 5 hari terakhir).
- Higher low: titik terendah 10 hari terakhir lebih tinggi dari 10 hari sebelumnya, dan harga di atas MA20.

## 4. Aturan jual

Hanya berlaku untuk saham yang tercatat di `/posisi`. Prioritas dari atas ke bawah:

1. **JUAL – fundamental rusak**: skor < 65 pada dua pemindaian berturut-turut, atau ROE tahun terakhir < 10%. Ini alasan jual utama ala Buffett.
2. **JUAL SEMUA**: harga ≥ 1,5× nilai intrinsik.
3. **JUAL SEBAGIAN (50%)**: harga ≥ 1,3× nilai intrinsik.
4. **REVIEW TESIS**: harga turun 20% dari harga rata-rata. Ini **bukan** perintah jual otomatis; cek ulang apakah alasan membeli masih berlaku.
5. **TAMBAH**: harga sampai di Entry 2/3, masih kelas A/B, dan ada pemicu teknikal.
6. Selain itu: **TAHAN**.

## 5. Investigasi kerugian

Setiap `/jual` di bawah harga rata-rata memicu laporan penyebab:
- Skor fundamental turun > 10 poin sejak beli → bisnisnya memburuk.
- Nilai intrinsik turun > 15% → asumsi awal terlalu optimis.
- Harga beli > 80% nilai intrinsik saat itu → margin of safety terlalu tipis.
- Beli tanpa sinyal BELI/TAMBAH dari bot → timing tidak dikonfirmasi.

## 6. Batasan yang perlu diketahui

- Yahoo gratis biasanya hanya menyimpan **4 tahun** laporan tahunan. Konsistensi jangka panjang (Buffett suka 10 tahun) tidak bisa dinilai penuh, jadi cek riwayat lebih panjang di Stockbit untuk kandidat final.
- Laba satu kali (misalnya hasil penjualan aset) bisa menaikkan nilai intrinsik. Selalu baca laporan keuangan sebelum membeli.
- Kurs USD memakai kurs hari ini untuk semua tahun.
- Moat kualitatif (merek, lisensi, efek jaringan) tidak bisa diukur dari angka. Skor hanya proksi kuantitatifnya.
