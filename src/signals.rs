//! Aturan entry & jual dari skor Buffett, nilai intrinsik, dan timing teknikal.
use crate::{
    idx,
    store::{Config, Fund, Position},
    technical::Tech,
};

pub const BUY: &str = "BELI";
pub const WAIT: &str = "ZONA BELI - tunggu konfirmasi";
pub const WATCH: &str = "PANTAU";
pub const EXPENSIVE: &str = "MAHAL";
pub const SKIP: &str = "LEWATI";
pub const NODATA: &str = "DATA KURANG";
pub const HOLD: &str = "TAHAN";
pub const ADD: &str = "TAMBAH";
pub const SELL_PART: &str = "JUAL SEBAGIAN";
pub const SELL_ALL: &str = "JUAL SEMUA";
pub const SELL_FUND: &str = "JUAL - fundamental rusak";
pub const REVIEW: &str = "REVIEW TESIS";

/// Status yang layak dikirim sebagai alert.
pub const ACTIONABLE: [&str; 7] = [BUY, WAIT, ADD, SELL_PART, SELL_ALL, SELL_FUND, REVIEW];

#[derive(Debug, Clone)]
pub struct Step {
    pub label: &'static str,
    pub price: f64,
    pub lots: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct Eval {
    pub status: &'static str,
    pub reasons: Vec<String>,
    pub iv: Option<f64>,
    pub mos_now: Option<f64>,
    pub mos_req: Option<f64>,
    pub plan: Vec<Step>,
}

/// 3 tahap beli 33/33/34% dari jatah maksimal per saham.
pub fn entry_plan(iv: f64, mos: f64, capital: f64, cfg: &Config) -> Vec<Step> {
    let e1 = idx::round_down(iv * (1.0 - mos));
    let budget = capital * cfg.max_per_stock;
    [
        ("Entry 1", e1, 0.33),
        ("Entry 2", idx::round_down(e1 * 0.9), 0.33),
        ("Entry 3", idx::round_down(e1 * 0.81), 0.34),
    ]
    .into_iter()
    .map(|(label, price, s)| Step {
        label,
        price,
        lots: (budget > 0.0).then(|| idx::lots_for(budget * s, price)),
    })
    .collect()
}

pub fn evaluate(
    fund: Option<&Fund>,
    tech: &Tech,
    price: f64,
    cfg: &Config,
    capital: f64,
    pos: Option<&Position>,
    history: &[u32],
) -> Eval {
    let mut e = Eval {
        status: NODATA,
        reasons: vec![],
        iv: None,
        mos_now: None,
        mos_req: None,
        plan: vec![],
    };
    if let Some(f) = fund
        .filter(|f| f.score.coverage >= cfg.min_coverage && f.score.grade == "C" && pos.is_none())
    {
        e.status = SKIP;
        e.reasons.push(format!(
            "Skor {} < {}: belum memenuhi standar Buffett.",
            f.score.score, cfg.score_min
        ));
        return e;
    }
    let Some((f, iv)) = fund
        .and_then(|f| f.iv.map(|iv| (f, iv)))
        .filter(|(f, _)| f.score.coverage >= cfg.min_coverage)
    else {
        e.reasons.push(
            "Data fundamental gratis tidak lengkap; tidak ada sinyal agar tidak menyesatkan."
                .into(),
        );
        return e;
    };
    let grade = f.score.grade.as_str();
    let mos_req = if grade == "A" { cfg.mos_a } else { cfg.mos_b };
    let mos_now = 1.0 - price / iv;
    e.iv = Some(iv);
    e.mos_now = Some(mos_now);
    e.mos_req = Some(mos_req);
    e.plan = entry_plan(iv, mos_req, capital, cfg);
    let set = |mut e: Eval, s, r: Vec<String>| {
        e.status = s;
        e.reasons = r;
        e
    };

    if let Some(p) = pos {
        let last2 = &history[history.len().saturating_sub(2)..];
        let roe_bad = f.metrics.roe_last.is_some_and(|r| r < 0.10);
        if (last2.len() == 2 && last2.iter().all(|s| *s < cfg.score_min)) || roe_bad {
            return set(
                e,
                SELL_FUND,
                vec![format!(
                    "Skor < {} dua kali berturut-turut atau ROE terakhir < 10%.",
                    cfg.score_min
                )],
            );
        }
        if price >= iv * cfg.sell_all {
            return set(
                e,
                SELL_ALL,
                vec![format!("Harga >= {}x nilai intrinsik.", cfg.sell_all)],
            );
        }
        if price >= iv * cfg.sell_partial {
            return set(
                e,
                SELL_PART,
                vec![format!(
                    "Harga >= {}x nilai intrinsik; jual 50%.",
                    cfg.sell_partial
                )],
            );
        }
        if price <= p.avg * (1.0 - cfg.review_drawdown) {
            return set(
                e,
                REVIEW,
                vec![format!(
                    "Turun {:.0}% dari harga rata-rata. Cek ulang tesis, bukan jual otomatis.",
                    cfg.review_drawdown * 100.0
                )],
            );
        }
        let next = e
            .plan
            .iter()
            .find(|s| s.price < p.avg && price <= s.price)
            .map(|s| s.label);
        if let (Some(l), true, true) = (next, grade != "C", !tech.active.is_empty()) {
            return set(
                e,
                ADD,
                vec![format!("Harga di {l} dan ada konfirmasi teknikal.")],
            );
        }
        return set(e, HOLD, vec![]);
    }

    if grade == "C" {
        return set(
            e,
            SKIP,
            vec![format!(
                "Skor {} < {}: belum memenuhi standar Buffett.",
                f.score.score, cfg.score_min
            )],
        );
    }
    if mos_now >= mos_req {
        return if tech.active.is_empty() {
            set(
                e,
                WAIT,
                vec!["Harga sudah murah, tunggu pemicu teknikal.".into()],
            )
        } else {
            let r = tech.active.clone();
            set(e, BUY, r)
        };
    }
    if mos_now < -(cfg.sell_partial - 1.0) {
        return set(e, EXPENSIVE, vec![]);
    }
    set(e, WATCH, vec![])
}

/// Investigasi kerugian: cari penyebab paling mungkin.
pub fn post_mortem(p: &Position, sell: f64, now: Option<&Fund>) -> Vec<String> {
    let mut out = vec![format!(
        "Rugi {}% (beli rata-rata {:.0}, jual {:.0}).",
        format!("{:.1}", (1.0 - sell / p.avg) * 100.0).replace('.', ","),
        p.avg,
        sell
    )];
    if let (Some(s0), Some(f)) = (p.score_at_entry, now)
        && f.score.score + 10 < s0
    {
        out.push(format!(
            "Fundamental memburuk: skor {s0} -> {}.",
            f.score.score
        ));
    }
    if let (Some(iv0), Some(iv)) = (p.iv_at_entry, now.and_then(|f| f.iv))
        && iv < iv0 * 0.85
    {
        out.push(format!(
            "Nilai intrinsik turun {:.0}%: asumsi awal terlalu optimis.",
            (iv / iv0 - 1.0) * 100.0
        ));
    }
    if p.iv_at_entry.is_some_and(|iv0| p.avg > iv0 * 0.8) {
        out.push("Margin of safety saat beli tipis (< 20%).".into());
    }
    if !p.had_trigger {
        out.push("Beli tanpa konfirmasi teknikal dari bot.".into());
    }
    if out.len() == 1 {
        out.push("Tidak ada kesalahan jelas dari data; kemungkinan volatilitas pasar. Cek apakah tesis masih utuh.".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::score::Score;

    fn fund(grade: &str, iv: f64) -> Fund {
        Fund {
            score: Score {
                score: if grade == "A" { 85 } else { 70 },
                grade: grade.into(),
                coverage: 0.9,
                ..Default::default()
            },
            iv: Some(iv),
            ..Default::default()
        }
    }

    fn tech(active: bool) -> Tech {
        Tech {
            ok: true,
            active: if active { vec!["x".into()] } else { vec![] },
            ..Default::default()
        }
    }

    #[test]
    fn beli_hanya_dengan_mos_dan_pemicu() {
        let c = Config::default();
        let f = fund("A", 1000.0);
        assert_eq!(
            evaluate(Some(&f), &tech(true), 700.0, &c, 0.0, None, &[]).status,
            BUY
        );
        assert_eq!(
            evaluate(Some(&f), &tech(false), 700.0, &c, 0.0, None, &[]).status,
            WAIT
        );
        assert_eq!(
            evaluate(Some(&f), &tech(true), 900.0, &c, 0.0, None, &[]).status,
            WATCH
        );
        assert_eq!(
            evaluate(Some(&f), &tech(true), 1400.0, &c, 0.0, None, &[]).status,
            EXPENSIVE
        );
    }

    #[test]
    fn kelas_b_butuh_mos_lebih_besar() {
        let f = fund("B", 1000.0);
        assert_eq!(
            evaluate(
                Some(&f),
                &tech(true),
                700.0,
                &Config::default(),
                0.0,
                None,
                &[]
            )
            .status,
            WATCH
        );
    }

    #[test]
    fn aturan_jual() {
        let c = Config::default();
        let f = fund("A", 1000.0);
        let p = Position {
            lots: 10,
            avg: 700.0,
            opened: String::new(),
            score_at_entry: Some(85),
            iv_at_entry: Some(1000.0),
            had_trigger: true,
        };
        assert_eq!(
            evaluate(Some(&f), &tech(false), 1310.0, &c, 0.0, Some(&p), &[]).status,
            SELL_PART
        );
        assert_eq!(
            evaluate(Some(&f), &tech(false), 1500.0, &c, 0.0, Some(&p), &[]).status,
            SELL_ALL
        );
        assert_eq!(
            evaluate(Some(&f), &tech(false), 550.0, &c, 0.0, Some(&p), &[]).status,
            REVIEW
        );
        assert_eq!(
            evaluate(Some(&f), &tech(false), 900.0, &c, 0.0, Some(&p), &[60, 50]).status,
            SELL_FUND
        );
        assert_eq!(
            evaluate(Some(&f), &tech(false), 900.0, &c, 0.0, Some(&p), &[85]).status,
            HOLD
        );
    }

    #[test]
    fn data_kurang_tanpa_sinyal() {
        let mut f = fund("A", 1000.0);
        f.score.coverage = 0.3;
        assert_eq!(
            evaluate(
                Some(&f),
                &tech(true),
                100.0,
                &Config::default(),
                0.0,
                None,
                &[]
            )
            .status,
            NODATA
        );
        assert_eq!(
            evaluate(None, &tech(true), 100.0, &Config::default(), 0.0, None, &[]).status,
            NODATA
        );
        let mut rugi = fund("B", 1.0);
        rugi.iv = None;
        rugi.score.grade = "C".into();
        assert_eq!(
            evaluate(
                Some(&rugi),
                &tech(true),
                100.0,
                &Config::default(),
                0.0,
                None,
                &[]
            )
            .status,
            SKIP
        );
    }

    #[test]
    fn rencana_entry_bertahap() {
        let plan = entry_plan(1000.0, 0.25, 100_000_000.0, &Config::default());
        let prices: Vec<f64> = plan.iter().map(|s| s.price).collect();
        assert_eq!(prices, vec![750.0, 675.0, 605.0]);
        assert!(plan[0].lots.unwrap() > 0);
    }
}
