//! Skor Buffett 0-100 dari 5 pilar.
//!
//! Kriteria yang datanya tidak tersedia tidak dihitung; skor diskalakan ke bobot yang
//! tersedia dan `coverage` mencatat berapa persen bobot yang punya data.
use crate::fundamentals::Metrics;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Score {
    pub score: u32,
    pub grade: String,
    pub coverage: f64,
    pub pillars: Vec<(String, u32, u32)>,
    pub details: Vec<(String, Option<u32>, u32)>,
}

type Crit = (&'static str, &'static str, u32, Option<u32>);

fn tier(v: f64, steps: &[(f64, u32)]) -> u32 {
    steps
        .iter()
        .find(|(t, _)| v >= *t)
        .map(|(_, p)| *p)
        .unwrap_or(0)
}

fn share(n: usize, d: usize, max: u32) -> Option<u32> {
    (d > 0).then(|| (max as f64 * n as f64 / d as f64).round() as u32)
}

fn std(v: &[f64]) -> f64 {
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

fn non_bank(m: &Metrics) -> Vec<Crit> {
    let q = "Moat & kualitas";
    let k = "Kekuatan keuangan";
    let o = "Owner earnings & kas";
    vec![
        (
            q,
            "ROE rata-rata",
            15,
            m.roe_avg
                .map(|r| tier(r, &[(0.20, 15), (0.15, 12), (0.10, 6)])),
        ),
        (
            q,
            "ROE >= 15% tiap tahun",
            10,
            share(
                m.roe.iter().filter(|r| **r >= 0.15).count(),
                m.roe.len(),
                10,
            ),
        ),
        (
            q,
            "Margin bersih",
            5,
            m.net_margin_avg.map(|x| tier(x, &[(0.10, 5), (0.05, 3)])),
        ),
        (
            q,
            "Margin kotor stabil",
            5,
            (m.gross_margin.len() >= 2)
                .then(|| tier(-std(&m.gross_margin), &[(-0.03, 5), (-0.06, 2)])),
        ),
        (
            k,
            "DER <= 0,5",
            8,
            m.der.map(|d| {
                if d <= 0.5 {
                    8
                } else if d <= 1.0 {
                    4
                } else {
                    0
                }
            }),
        ),
        (
            k,
            "Utang jk panjang <= 3x laba",
            4,
            m.lt_debt_to_ni.map(|x| if x <= 3.0 { 4 } else { 0 }),
        ),
        (
            k,
            "Interest coverage >= 5x",
            4,
            m.interest_cover.map(|x| tier(x, &[(5.0, 4), (3.0, 2)])),
        ),
        (
            k,
            "Current ratio >= 1,2",
            4,
            m.current_ratio.map(|x| tier(x, &[(1.2, 4), (1.0, 2)])),
        ),
        (
            o,
            "FCF positif tiap tahun",
            8,
            share(m.fcf.iter().filter(|x| **x > 0.0).count(), m.fcf.len(), 8),
        ),
        (
            o,
            "Konversi FCF/laba >= 80%",
            6,
            m.fcf_conversion.map(|x| tier(x, &[(0.8, 6), (0.5, 3)])),
        ),
        (
            o,
            "Owner earnings positif",
            6,
            m.owner_earnings
                .last()
                .map(|x| if *x > 0.0 { 6 } else { 0 }),
        ),
    ]
}

fn bank(m: &Metrics) -> Vec<Crit> {
    let q = "Moat & kualitas";
    let s = "Stabilitas laba";
    vec![
        (
            q,
            "ROE rata-rata",
            15,
            m.roe_avg
                .map(|r| tier(r, &[(0.20, 15), (0.15, 12), (0.10, 6)])),
        ),
        (
            q,
            "ROE >= 15% tiap tahun",
            10,
            share(
                m.roe.iter().filter(|r| **r >= 0.15).count(),
                m.roe.len(),
                10,
            ),
        ),
        (
            q,
            "ROA >= 1,5%",
            10,
            m.roa_avg
                .map(|x| tier(x, &[(0.02, 10), (0.015, 7), (0.01, 3)])),
        ),
        (
            "Kekuatan keuangan",
            "Ekuitas/aset",
            20,
            m.equity_to_assets
                .map(|x| tier(x, &[(0.14, 20), (0.12, 15), (0.10, 8)])),
        ),
        (
            s,
            "Tidak ada tahun rugi",
            10,
            (!m.net_income.is_empty()).then_some(if m.ni_loss_years == 0 { 10 } else { 0 }),
        ),
        (
            s,
            "Pertumbuhan laba",
            10,
            m.ni_cagr
                .map(|x| tier(x, &[(0.08, 10), (0.03, 5), (0.0, 2)])),
        ),
    ]
}

fn common(m: &Metrics, retained: Option<f64>) -> Vec<Crit> {
    let g = "Pertumbuhan konsisten";
    let h = "Ramah pemegang saham";
    vec![
        (
            g,
            "Pertumbuhan EPS",
            6,
            m.eps_cagr
                .map(|x| tier(x, &[(0.10, 6), (0.05, 4), (0.0, 2)])),
        ),
        (
            g,
            "Pertumbuhan nilai buku/saham",
            4,
            m.bvps_cagr.map(|x| tier(x, &[(0.08, 4), (0.0, 2)])),
        ),
        (
            g,
            "Laba ditahan Rp1 -> nilai pasar >= Rp1",
            5,
            retained.map(|x| tier(x, &[(1.0, 5), (0.5, 2)])),
        ),
        (
            h,
            "Tanpa dilusi saham",
            5,
            m.shares_change.map(|x| if x <= 0.02 { 5 } else { 0 }),
        ),
        (
            h,
            "Dividen rutin",
            5,
            share(
                m.dividend_years.min(m.net_income.len()),
                m.net_income.len(),
                5,
            ),
        ),
    ]
}

/// Kenaikan nilai pasar per Rp1 laba ditahan selama periode data.
pub fn retained_earnings_test(m: &Metrics, mcap_start: f64, mcap_now: f64) -> Option<f64> {
    if m.net_income.len() < 2 {
        return None;
    }
    let retained = m.net_income[1..].iter().sum::<f64>() * (1.0 - m.payout.unwrap_or(0.0));
    (retained > 0.0).then(|| (mcap_now - mcap_start) / retained)
}

pub fn buffett_score(m: &Metrics, is_bank: bool, retained: Option<f64>) -> Score {
    let mut crit = if is_bank { bank(m) } else { non_bank(m) };
    crit.extend(common(m, retained));
    let total: u32 = crit.iter().map(|c| c.2).sum();
    let avail_max: u32 = crit.iter().filter(|c| c.3.is_some()).map(|c| c.2).sum();
    let got: u32 = crit.iter().filter_map(|c| c.3).sum();
    let score = if avail_max > 0 {
        (100.0 * got as f64 / avail_max as f64).round() as u32
    } else {
        0
    };
    let grade = if score >= 80 {
        "A"
    } else if score >= 65 {
        "B"
    } else {
        "C"
    };

    let mut pillars: Vec<(String, u32, u32)> = vec![];
    for (p, _, mx, pts) in &crit {
        let Some(pts) = pts else { continue };
        match pillars.iter_mut().find(|x| x.0 == *p) {
            Some(x) => {
                x.1 += pts;
                x.2 += mx;
            }
            None => pillars.push((p.to_string(), *pts, *mx)),
        }
    }
    Score {
        score,
        grade: grade.into(),
        coverage: if total > 0 {
            avail_max as f64 / total as f64
        } else {
            0.0
        },
        pillars,
        details: crit
            .iter()
            .map(|(_, n, mx, p)| (n.to_string(), *p, *mx))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fundamentals::{compute, tests::sample};

    #[test]
    fn perusahaan_bagus_dapat_a() {
        let m = compute(&sample());
        let s = buffett_score(&m, false, Some(1.5));
        assert_eq!(s.grade, "A", "{s:?}");
        assert!(s.coverage > 0.8);
    }

    #[test]
    fn utang_besar_dan_rugi_dapat_c() {
        let mut f = sample();
        f.rows.insert(
            "net_income",
            vec![Some(10.0), Some(-20.0), Some(5.0), Some(2.0)],
        );
        f.rows
            .insert("total_debt", vec![None, None, None, Some(1500.0)]);
        let s = buffett_score(&compute(&f), false, None);
        assert_eq!(s.grade, "C", "{s:?}");
    }

    #[test]
    fn tanpa_data_skor_nol() {
        let s = buffett_score(&Metrics::default(), false, None);
        assert_eq!((s.score, s.coverage), (0, 0.0));
    }
}
