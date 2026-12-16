//! Timing teknikal sederhana agar tidak menangkap pisau jatuh.

#[derive(Debug, Clone, Copy)]
pub struct Bar {
    pub close: f64,
    pub volume: f64,
}

#[derive(Debug, Clone, Default)]
pub struct Tech {
    pub ok: bool,
    pub active: Vec<String>,
    pub rsi: f64,
    pub ma20: f64,
    pub ma50: f64,
}

/// RSI Wilder (setara pandas ewm alpha=1/n, adjust=False).
pub fn rsi(close: &[f64], n: usize) -> Vec<f64> {
    let a = 1.0 / n as f64;
    let mut out = vec![f64::NAN; close.len()];
    let (mut up, mut down) = (0.0, 0.0);
    for i in 1..close.len() {
        let d = close[i] - close[i - 1];
        let (u, dn) = (d.max(0.0), (-d).max(0.0));
        if i == 1 {
            (up, down) = (u, dn);
        } else {
            up = a * u + (1.0 - a) * up;
            down = a * dn + (1.0 - a) * down;
        }
        out[i] = if down == 0.0 {
            100.0
        } else {
            100.0 - 100.0 / (1.0 + up / down)
        };
    }
    out
}

/// Rata-rata bergerak n hari yang berakhir di indeks i.
fn ma(v: &[f64], i: usize, n: usize) -> f64 {
    v[i + 1 - n..=i].iter().sum::<f64>() / n as f64
}

pub fn triggers(bars: &[Bar]) -> Tech {
    if bars.len() < 60 {
        return Tech::default();
    }
    let c: Vec<f64> = bars.iter().map(|b| b.close).collect();
    let v: Vec<f64> = bars.iter().map(|b| b.volume).collect();
    let last = c.len() - 1;
    let r = rsi(&c, 14);
    let mut active = vec![];

    if (last - 2..=last).any(|i| {
        c[i] > ma(&c, i, 20) && c[i - 1] <= ma(&c, i - 1, 20) && v[i] >= 1.5 * ma(&v, i, 20)
    }) {
        active.push("Tutup kembali di atas MA20 dengan volume >= 1,5x".to_string());
    }
    if (last - 4..=last).any(|i| r[i] > 30.0 && r[i - 1] <= 30.0) {
        active.push("RSI keluar dari oversold (naik melewati 30)".to_string());
    }
    let low = |a: usize, b: usize| c[a..b].iter().copied().fold(f64::INFINITY, f64::min);
    if low(c.len() - 10, c.len()) > low(c.len() - 20, c.len() - 10) && c[last] > ma(&c, last, 20) {
        active.push("Higher low di atas MA20".to_string());
    }
    Tech {
        ok: true,
        active,
        rsi: r[last],
        ma20: ma(&c, last, 20),
        ma50: ma(&c, last, 50),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bars(closes: &[f64]) -> Vec<Bar> {
        closes
            .iter()
            .map(|c| Bar {
                close: *c,
                volume: 1000.0,
            })
            .collect()
    }

    #[test]
    fn rsi_naik_terus_100() {
        let c: Vec<f64> = (1..=30).map(|x| x as f64).collect();
        assert_eq!(*rsi(&c, 14).last().unwrap(), 100.0);
    }

    #[test]
    fn data_pendek_tidak_ok() {
        assert!(!triggers(&bars(&[1.0; 10])).ok);
    }

    #[test]
    fn pemulihan_dari_oversold() {
        // Turun tajam 60 hari lalu memantul 3 hari: RSI keluar dari < 30.
        let mut c: Vec<f64> = (0..60).map(|i| 1000.0 - i as f64 * 10.0).collect();
        c.extend([420.0, 445.0, 470.0]);
        let t = triggers(&bars(&c));
        assert!(t.ok);
        assert!(t.active.iter().any(|a| a.contains("RSI")), "{t:?}");
    }
}
