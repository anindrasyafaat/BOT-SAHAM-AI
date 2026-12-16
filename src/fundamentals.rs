//! Metrik fundamental dari laporan keuangan tahunan.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Laporan keuangan: nama kanonik -> nilai tahunan (lama -> baru), sejajar per tahun.
#[derive(Default, Debug, Clone)]
pub struct Financials {
    pub rows: HashMap<&'static str, Vec<Option<f64>>>,
}

impl Financials {
    pub fn get(&self, k: &str) -> &[Option<f64>] {
        self.rows.get(k).map(|v| v.as_slice()).unwrap_or(&[])
    }
}

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Metrics {
    pub years: usize,
    pub roe: Vec<f64>,
    pub roe_avg: Option<f64>,
    pub roe_last: Option<f64>,
    pub roa_avg: Option<f64>,
    pub net_margin_avg: Option<f64>,
    pub gross_margin: Vec<f64>,
    pub der: Option<f64>,
    pub lt_debt_to_ni: Option<f64>,
    pub interest_cover: Option<f64>,
    pub current_ratio: Option<f64>,
    pub equity_to_assets: Option<f64>,
    pub owner_earnings: Vec<f64>,
    pub fcf: Vec<f64>,
    pub fcf_conversion: Option<f64>,
    pub eps: Vec<f64>,
    pub bvps: Vec<f64>,
    pub eps_cagr: Option<f64>,
    pub bvps_cagr: Option<f64>,
    pub ni_cagr: Option<f64>,
    pub ni_loss_years: usize,
    pub shares_change: Option<f64>,
    pub dividend_years: usize,
    pub net_income: Vec<f64>,
    pub payout: Option<f64>,
}

fn clean(v: &[Option<f64>]) -> Vec<f64> {
    v.iter()
        .flatten()
        .copied()
        .filter(|x| x.is_finite())
        .collect()
}

fn ratio(a: &[Option<f64>], b: &[Option<f64>]) -> Vec<Option<f64>> {
    a.iter()
        .zip(b)
        .map(|(x, y)| match (x, y) {
            (Some(x), Some(y)) if *y != 0.0 => Some(x / y),
            _ => None,
        })
        .collect()
}

fn mean(v: &[f64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
}

fn last(v: &[Option<f64>]) -> Option<f64> {
    clean(v).last().copied()
}

pub fn cagr(v: &[Option<f64>]) -> Option<f64> {
    let c = clean(v);
    if c.len() < 2 || c[0] <= 0.0 || *c.last()? <= 0.0 {
        return None;
    }
    Some((c[c.len() - 1] / c[0]).powf(1.0 / (c.len() - 1) as f64) - 1.0)
}

pub fn compute(f: &Financials) -> Metrics {
    let ni = f.get("net_income");
    let eq = f.get("equity");
    let rev = f.get("revenue");
    let shares = f.get("shares");
    let (capex, dna, cfo) = (f.get("capex"), f.get("dna"), f.get("cfo"));
    let at = |v: &[Option<f64>], i: usize| v.get(i).copied().flatten();

    // Owner earnings (Buffett 1986): laba + depresiasi - capex. Capex Yahoo bernilai negatif.
    let mut owner = vec![];
    let mut fcf = vec![];
    for i in 0..ni.len() {
        if let (Some(n), Some(c), Some(d)) = (at(ni, i), at(capex, i), at(dna, i)) {
            owner.push(n + d - c.abs());
        }
        if let (Some(o), Some(c)) = (at(cfo, i), at(capex, i)) {
            fcf.push(o - c.abs());
        }
    }

    let roe = ratio(ni, eq);
    let eps = ratio(ni, shares);
    let bvps = ratio(eq, shares);
    let divs = clean(f.get("dividends"));
    let ni_c = clean(ni);
    let ni_last = last(ni);
    let eq_last = last(eq);

    let mut m = Metrics {
        years: ni_c.len(),
        roe: clean(&roe),
        roe_avg: mean(&clean(&roe)),
        roe_last: last(&roe),
        roa_avg: mean(&clean(&ratio(ni, f.get("total_assets")))),
        net_margin_avg: mean(&clean(&ratio(ni, rev))),
        gross_margin: clean(&ratio(f.get("gross_profit"), rev)),
        owner_earnings: owner,
        eps: clean(&eps),
        bvps: clean(&bvps),
        eps_cagr: cagr(&eps),
        bvps_cagr: cagr(&bvps),
        ni_cagr: cagr(ni),
        ni_loss_years: ni_c.iter().filter(|x| **x <= 0.0).count(),
        dividend_years: divs.iter().filter(|x| x.abs() > 0.0).count(),
        ..Default::default()
    };
    if let Some(e) = eq_last.filter(|e| *e > 0.0) {
        // Baris "Total Debt" yang tidak ada biasanya berarti tanpa utang berbunga.
        m.der = Some(last(f.get("total_debt")).unwrap_or(0.0) / e);
    }
    if let (Some(lt), Some(n)) = (last(f.get("lt_debt")), ni_last.filter(|n| *n > 0.0)) {
        m.lt_debt_to_ni = Some(lt / n);
    }
    match (last(f.get("ebit")), last(f.get("interest"))) {
        (Some(e), Some(i)) if i != 0.0 => m.interest_cover = Some(e / i.abs()),
        (Some(e), None) if e > 0.0 => m.interest_cover = Some(99.0), // tidak ada beban bunga tercatat
        _ => {}
    }
    if let (Some(ca), Some(cl)) = (last(f.get("current_assets")), last(f.get("current_liab")))
        && cl != 0.0
    {
        m.current_ratio = Some(ca / cl);
    }
    if let (Some(ta), Some(e)) = (last(f.get("total_assets")), eq_last)
        && ta != 0.0
    {
        m.equity_to_assets = Some(e / ta);
    }
    let s = clean(shares);
    if s.len() >= 2 && s[0] > 0.0 {
        m.shares_change = Some(s[s.len() - 1] / s[0] - 1.0);
    }
    let ni_sum: f64 = ni_c.iter().sum();
    if !fcf.is_empty() && ni_sum > 0.0 {
        m.fcf_conversion = Some(fcf.iter().sum::<f64>() / ni_sum);
    }
    if let (Some(d), Some(n)) = (divs.last(), ni_last.filter(|n| *n > 0.0)) {
        m.payout = Some(d.abs() / n);
    }
    m.fcf = fcf;
    m.net_income = ni_c;
    m
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Perusahaan contoh berkualitas: ROE ~20%, tanpa utang, laba tumbuh 10%/tahun.
    pub fn sample() -> Financials {
        let s = |v: &[f64]| v.iter().map(|x| Some(*x)).collect::<Vec<_>>();
        let mut rows = HashMap::new();
        rows.insert("net_income", s(&[100.0, 110.0, 121.0, 133.1]));
        rows.insert("equity", s(&[500.0, 550.0, 605.0, 665.5]));
        rows.insert("revenue", s(&[800.0, 880.0, 968.0, 1064.8]));
        rows.insert("gross_profit", s(&[320.0, 352.0, 387.2, 425.9]));
        rows.insert("total_assets", s(&[700.0, 770.0, 847.0, 931.7]));
        rows.insert("cfo", s(&[130.0, 140.0, 155.0, 170.0]));
        rows.insert("capex", s(&[-30.0, -32.0, -35.0, -38.0]));
        rows.insert("dna", s(&[25.0, 27.0, 30.0, 33.0]));
        rows.insert("shares", s(&[10.0, 10.0, 10.0, 10.0]));
        rows.insert("dividends", s(&[-40.0, -44.0, -48.0, -53.0]));
        rows.insert("current_assets", s(&[300.0, 320.0, 350.0, 380.0]));
        rows.insert("current_liab", s(&[150.0, 160.0, 170.0, 180.0]));
        rows.insert("ebit", s(&[140.0, 150.0, 165.0, 180.0]));
        Financials { rows }
    }

    #[test]
    fn metrik_dasar() {
        let m = compute(&sample());
        assert_eq!(m.years, 4);
        assert!((m.roe_avg.unwrap() - 0.2).abs() < 1e-9);
        assert!((m.eps_cagr.unwrap() - 0.10).abs() < 1e-6);
        assert_eq!(m.der, Some(0.0));
        assert_eq!(m.interest_cover, Some(99.0));
        assert_eq!(m.owner_earnings.len(), 4);
        assert!((m.owner_earnings[0] - 95.0).abs() < 1e-9);
        assert_eq!(m.shares_change, Some(0.0));
        assert!(m.fcf_conversion.unwrap() > 0.8);
    }

    #[test]
    fn data_kosong_tidak_panik() {
        let m = compute(&Financials::default());
        assert_eq!(m.years, 0);
        assert!(m.roe_avg.is_none() && m.der.is_none());
    }
}
