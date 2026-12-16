//! Data gratis dari Yahoo Finance (endpoint publik, tanpa login). Harga IDX tertunda kira-kira 10 menit.
use crate::{fundamentals::Financials, technical::Bar};
use serde_json::Value;
use std::collections::{BTreeSet, HashMap};

const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) bot-saham";

pub fn agent() -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .user_agent(UA);
    if let Some(p) = std::env::var("HTTPS_PROXY")
        .ok()
        .and_then(|p| ureq::Proxy::new(p).ok())
    {
        b = b.proxy(p);
    }
    b.build()
}

fn get(a: &ureq::Agent, url: &str) -> Result<Value, String> {
    // Yahoo kadang membalas 429 saat ramai; coba ulang singkat.
    for wait in [0u64, 2, 5] {
        std::thread::sleep(std::time::Duration::from_secs(wait));
        match a.get(url).call() {
            Ok(r) => return r.into_json().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(429, _)) => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Yahoo membatasi permintaan (429)".into())
}

/// Harga harian. `range`: 6mo, 1y, 5y.
pub fn daily_bars(a: &ureq::Agent, code: &str, range: &str) -> Result<Vec<Bar>, String> {
    chart(a, &format!("{code}.JK"), range)
}

/// Kurs mata uang laporan ke Rupiah (mis. emiten batu bara melapor dalam USD).
pub fn fx_to_idr(a: &ureq::Agent, ccy: &str) -> Result<f64, String> {
    chart(a, &format!("{ccy}IDR=X"), "5d")?
        .last()
        .map(|b| b.close)
        .ok_or(format!("kurs {ccy}/IDR tidak tersedia"))
}

fn chart(a: &ureq::Agent, symbol: &str, range: &str) -> Result<Vec<Bar>, String> {
    let url = format!(
        "https://query1.finance.yahoo.com/v8/finance/chart/{symbol}?range={range}&interval=1d"
    );
    let v = get(a, &url)?;
    let r = &v["chart"]["result"][0];
    let q = &r["indicators"]["quote"][0];
    let (c, vol) = (q["close"].as_array(), q["volume"].as_array());
    let (Some(c), Some(vol)) = (c, vol) else {
        return Err(format!("{symbol}: tidak ada data harga"));
    };
    Ok(c.iter()
        .zip(vol)
        .filter_map(|(c, v)| {
            Some(Bar {
                close: c.as_f64()?,
                volume: v.as_f64().unwrap_or(0.0),
            })
        })
        .collect())
}

/// Nama kanonik -> tipe deret Yahoo (urutan = prioritas).
const TYPES: &[(&str, &[&str])] = &[
    ("revenue", &["TotalRevenue", "OperatingRevenue"]),
    ("gross_profit", &["GrossProfit"]),
    ("net_income", &["NetIncomeCommonStockholders", "NetIncome"]),
    ("ebit", &["EBIT", "OperatingIncome"]),
    (
        "interest",
        &["InterestExpense", "InterestExpenseNonOperating"],
    ),
    ("equity", &["StockholdersEquity"]),
    ("total_assets", &["TotalAssets"]),
    ("total_debt", &["TotalDebt"]),
    (
        "lt_debt",
        &["LongTermDebt", "LongTermDebtAndCapitalLeaseObligation"],
    ),
    ("current_assets", &["CurrentAssets"]),
    ("current_liab", &["CurrentLiabilities"]),
    (
        "cfo",
        &[
            "OperatingCashFlow",
            "CashFlowFromContinuingOperatingActivities",
        ],
    ),
    ("capex", &["CapitalExpenditure"]),
    (
        "dna",
        &["DepreciationAndAmortization", "ReconciledDepreciation"],
    ),
    ("shares", &["OrdinarySharesNumber", "ShareIssued"]),
    ("dividends", &["CashDividendsPaid"]),
];

/// Laporan keuangan tahunan (biasanya 4 tahun terakhir), dikonversi ke Rupiah.
pub fn financials(a: &ureq::Agent, code: &str) -> Result<Financials, String> {
    let types: Vec<String> = TYPES
        .iter()
        .flat_map(|(_, ts)| ts.iter().map(|t| format!("annual{t}")))
        .collect();
    let now = chrono::Utc::now().timestamp();
    let url = format!(
        "https://query2.finance.yahoo.com/ws/fundamentals-timeseries/v1/finance/timeseries/{code}.JK?symbol={code}.JK&type={}&period1={}&period2={now}",
        types.join(","),
        now - 8 * 365 * 86400
    );
    let v = get(a, &url)?;
    let mut series: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    let mut ccy = "IDR".to_string();
    for r in v["timeseries"]["result"].as_array().into_iter().flatten() {
        let Some(t) = r["meta"]["type"][0].as_str() else {
            continue;
        };
        let pts = r[t].as_array().cloned().unwrap_or_default();
        if (t.ends_with("NetIncomeCommonStockholders") || t.ends_with("NetIncome"))
            && let Some(c) = pts.iter().find_map(|p| p["currencyCode"].as_str())
        {
            ccy = c.to_string();
        }
        series.insert(
            t.to_string(),
            pts.iter()
                .filter_map(|p| {
                    Some((
                        p["asOfDate"].as_str()?.to_string(),
                        p["reportedValue"]["raw"].as_f64()?,
                    ))
                })
                .collect(),
        );
    }
    let mut f = align(&series);
    if ccy != "IDR" {
        // shortcut: kurs hari ini dipakai untuk semua tahun; cukup untuk rasio & valuasi kasar.
        let rate = fx_to_idr(a, &ccy)?;
        for (k, v) in f.rows.iter_mut() {
            if *k != "shares" {
                v.iter_mut().flatten().for_each(|x| *x *= rate);
            }
        }
    }
    Ok(f)
}

/// Sejajarkan semua deret per tanggal laporan (lama -> baru).
fn align(series: &HashMap<String, Vec<(String, f64)>>) -> Financials {
    let dates: BTreeSet<&str> = series.values().flatten().map(|(d, _)| d.as_str()).collect();
    let mut f = Financials::default();
    for (key, names) in TYPES {
        let Some(s) = names
            .iter()
            .find_map(|n| series.get(&format!("annual{n}")).filter(|s| !s.is_empty()))
        else {
            continue;
        };
        let m: HashMap<&str, f64> = s.iter().map(|(d, v)| (d.as_str(), *v)).collect();
        f.rows
            .insert(key, dates.iter().map(|d| m.get(d).copied()).collect());
    }
    // Buang tahun tanpa laba bersih agar rasio tetap sejajar.
    if let Some(ni) = f.rows.get("net_income").cloned() {
        for v in f.rows.values_mut() {
            *v = v
                .iter()
                .zip(&ni)
                .filter(|(_, n)| n.is_some())
                .map(|(x, _)| *x)
                .collect();
        }
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sejajarkan_tanggal() {
        let mut s = HashMap::new();
        s.insert(
            "annualNetIncome".into(),
            vec![("2023-12-31".into(), 10.0), ("2024-12-31".into(), 12.0)],
        );
        s.insert("annualTotalDebt".into(), vec![("2024-12-31".into(), 5.0)]);
        s.insert(
            "annualCapitalExpenditure".into(),
            vec![("2022-12-31".into(), -1.0)],
        );
        let f = align(&s);
        assert_eq!(f.get("net_income"), &[Some(10.0), Some(12.0)]);
        assert_eq!(f.get("total_debt"), &[None, Some(5.0)]);
        assert_eq!(f.get("capex"), &[None, None]);
    }
}
