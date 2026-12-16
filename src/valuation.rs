//! Nilai intrinsik per saham: median dari beberapa model konservatif.
use crate::fundamentals::Metrics;

pub const MAX_GROWTH: f64 = 0.15;
pub const TERMINAL: f64 = 0.03;

fn median(v: &mut Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let n = v.len();
    Some(if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    })
}

fn last3(v: &[f64]) -> Vec<f64> {
    v[v.len().saturating_sub(3)..].to_vec()
}

/// Pertumbuhan konservatif: terkecil dari EPS, nilai buku, dan ROE x laba ditahan; maks 15%.
pub fn estimate_growth(m: &Metrics) -> f64 {
    let mut c: Vec<f64> = [m.eps_cagr, m.bvps_cagr].into_iter().flatten().collect();
    if let Some(r) = m.roe_avg {
        c.push(r * (1.0 - m.payout.unwrap_or(0.0)));
    }
    match c.into_iter().reduce(f64::min) {
        Some(g) => g.clamp(0.0, MAX_GROWTH),
        None => 0.0,
    }
}

/// Tahun 1-5 tumbuh `g`, tahun 6-10 melambat linear ke pertumbuhan terminal, lalu nilai terminal.
pub fn dcf_two_stage(base: f64, g: f64, r: f64) -> Option<f64> {
    if base <= 0.0 || r <= TERMINAL {
        return None;
    }
    let (mut value, mut cash) = (0.0, base);
    for t in 1..=10 {
        let gt = if t <= 5 {
            g
        } else {
            g + (TERMINAL - g) * (t - 5) as f64 / 5.0
        };
        cash *= 1.0 + gt;
        value += cash / (1.0 + r).powi(t);
    }
    let tv = cash * (1.0 + TERMINAL) / (r - TERMINAL);
    Some(value + tv / (1.0 + r).powi(10))
}

pub fn graham_number(eps: f64, bvps: f64) -> Option<f64> {
    (eps > 0.0 && bvps > 0.0).then(|| (22.5 * eps * bvps).sqrt())
}

/// Nilai wajar bank: P/BV wajar = (ROE - g) / (r - g).
pub fn bank_excess_return(bvps: f64, roe: f64, r: f64) -> Option<f64> {
    (bvps > 0.0 && r > TERMINAL && roe > TERMINAL).then(|| bvps * (roe - TERMINAL) / (r - TERMINAL))
}

pub struct Valuation {
    pub iv: Option<f64>,
    pub models: Vec<(String, f64)>,
    pub growth: f64,
}

pub fn intrinsic_value(m: &Metrics, is_bank: bool, r: f64) -> Valuation {
    let growth = estimate_growth(m);
    let eps = m.eps.last().copied();
    let bvps = m.bvps.last().copied();
    let mut models: Vec<(String, f64)> = vec![];
    let mut add = |name: &str, v: Option<f64>| {
        if let Some(v) = v.filter(|v| *v > 0.0 && v.is_finite()) {
            models.push((name.into(), v));
        }
    };

    if let (Some(e), Some(n)) = (eps, m.net_income.last().copied().filter(|n| *n != 0.0)) {
        let per_share = e / n; // = 1 / jumlah saham
        let ni_med = median(&mut last3(&m.net_income));
        let base = if is_bank {
            ni_med
        } else {
            // Ambil yang lebih kecil antara owner earnings dan laba bersih: konservatif.
            median(&mut last3(&m.owner_earnings))
                .zip(ni_med)
                .map(|(o, n)| o.min(n))
        };
        add(
            "DCF owner earnings",
            base.and_then(|b| dcf_two_stage(b * per_share, growth, r)),
        );
    }
    if let Some(e) = eps.filter(|e| *e > 0.0) {
        add("Earnings power (tanpa tumbuh)", Some(e / r));
    }
    if is_bank {
        add(
            "Excess return (P/BV wajar)",
            bvps.zip(m.roe_avg)
                .and_then(|(b, roe)| bank_excess_return(b, roe, r)),
        );
    } else {
        add(
            "Graham number",
            eps.zip(bvps).and_then(|(e, b)| graham_number(e, b)),
        );
    }
    let mut vals: Vec<f64> = models.iter().map(|x| x.1).collect();
    Valuation {
        iv: median(&mut vals),
        models,
        growth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fundamentals::{compute, tests::sample};

    #[test]
    fn dcf_tanpa_tumbuh_mendekati_perpetuitas() {
        // Tanpa pertumbuhan tahap 1, nilai harus di bawah perpetuitas dengan g terminal.
        let v = dcf_two_stage(100.0, 0.0, 0.10).unwrap();
        assert!(v > 100.0 / 0.10 && v < 100.0 * 1.03 / 0.07);
    }

    #[test]
    fn dcf_tolak_input_buruk() {
        assert!(dcf_two_stage(-1.0, 0.1, 0.1).is_none());
        assert!(dcf_two_stage(1.0, 0.1, 0.02).is_none());
    }

    #[test]
    fn pertumbuhan_dibatasi() {
        let mut m = compute(&sample());
        m.eps_cagr = Some(0.5);
        m.bvps_cagr = Some(0.4);
        m.roe_avg = Some(0.9);
        m.payout = Some(0.0);
        assert_eq!(estimate_growth(&m), MAX_GROWTH);
        assert_eq!(estimate_growth(&Metrics::default()), 0.0);
    }

    #[test]
    fn nilai_intrinsik_ada() {
        let m = compute(&sample());
        let v = intrinsic_value(&m, false, 0.105);
        assert_eq!(v.models.len(), 3);
        assert!(v.iv.unwrap() > 0.0);
    }
}
