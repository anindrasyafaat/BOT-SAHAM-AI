//! Bot saham ala Warren Buffett untuk IDX, dengan alert & perintah Telegram.
//!
//! Pemakaian: bot-saham <weekly|daily|poll|analyze KODE|cmd "/perintah"|chatid|setup>
mod fundamentals;
mod idx;
mod score;
mod signals;
mod store;
mod technical;
mod telegram;
mod valuation;
mod yahoo;

use chrono::{FixedOffset, Utc};
use signals::Eval;
use std::collections::BTreeMap;
use store::{Config, Fund, FundCache, Position, State, Trade};
use technical::{Bar, Tech};
use telegram::{Bot, escape};

const HELP: &str = "<b>Bot Saham ala Buffett</b>
/analisa KODE – analisa lengkap (mis. /analisa BBCA)
/top – 10 kandidat terbaik dari pemindaian terakhir
/posisi – posisi & sinyal jual
/watchlist – daftar pantauan
/tambah KODE – tambah ke watchlist
/hapus KODE – hapus dari watchlist
/beli KODE HARGA LOT – catat pembelian
/jual KODE HARGA LOT – catat penjualan (+ investigasi bila rugi)
/modal ANGKA – set modal untuk hitung lot (mis. /modal 50000000)
/chatid – tampilkan ID chat ini
Harga dari Yahoo Finance, tertunda kira-kira 10 menit. Order tetap manual di Stockbit.";

const DISCLAIMER: &str = "<i>Alat bantu analisis, bukan ajakan jual/beli.</i>";

struct App {
    agent: ureq::Agent,
    cfg: Config,
    st: State,
    funds: FundCache,
    bot: Option<Bot>,
    chat: String,
}

fn now_wib() -> chrono::DateTime<FixedOffset> {
    Utc::now().with_timezone(&FixedOffset::east_opt(7 * 3600).unwrap())
}

fn rp(x: f64) -> String {
    let s = format!("{:.0}", x.abs());
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    if x < 0.0 { format!("-{out}") } else { out }
}

fn pct(x: Option<f64>) -> String {
    x.map(|v| format!("{:.1}%", v * 100.0).replace('.', ","))
        .unwrap_or("-".into())
}

fn link(code: &str) -> String {
    format!(
        "<a href=\"{}\">{}</a>",
        idx::stockbit_url(code),
        escape(code)
    )
}

impl App {
    fn new() -> Self {
        let agent = yahoo::agent();
        Self {
            bot: Bot::from_env(agent.clone()),
            agent,
            cfg: Config::load(),
            st: State::load(),
            funds: store::load_funds(),
            chat: std::env::var("TELEGRAM_CHAT_ID").unwrap_or_default(),
        }
    }

    fn send(&self, chat: &str, text: &str) {
        match &self.bot {
            Some(b) if !chat.is_empty() => {
                if let Err(e) = b.send(chat, text) {
                    eprintln!("gagal kirim Telegram: {e}");
                }
            }
            _ => println!("{text}\n"),
        }
    }

    /// Universe + watchlist + posisi, dengan penanda bank.
    fn tracked(&self) -> BTreeMap<String, bool> {
        let mut m: BTreeMap<String, bool> = store::universe().into_iter().collect();
        for c in self.st.watchlist.iter().chain(self.st.positions.keys()) {
            m.entry(c.clone())
                .or_insert_with(|| self.funds.get(c).is_some_and(|f| f.is_bank));
        }
        m
    }

    fn analyze_fund(&self, code: &str, is_bank: bool, bars5y: &[Bar]) -> Result<Fund, String> {
        let fin = yahoo::financials(&self.agent, code)?;
        let m = fundamentals::compute(&fin);
        let shares = fin.get("shares");
        let retained = match (
            shares.first().copied().flatten(),
            shares.last().copied().flatten(),
        ) {
            (Some(s0), Some(s1)) if m.years >= 2 && !bars5y.is_empty() => {
                let start = bars5y.len().saturating_sub(250 * (m.years - 1));
                score::retained_earnings_test(
                    &m,
                    bars5y[start].close * s0,
                    bars5y[bars5y.len() - 1].close * s1,
                )
            }
            _ => None,
        };
        let r = self.cfg.discount_rate();
        let v = valuation::intrinsic_value(&m, is_bank, r);
        Ok(Fund {
            score: score::buffett_score(&m, is_bank, retained),
            iv: v.iv,
            models: v.models,
            growth: v.growth,
            discount: r,
            is_bank,
            metrics: m,
            updated: now_wib().format("%Y-%m-%d").to_string(),
        })
    }

    fn eval(&self, code: &str, bars: &[Bar]) -> (Eval, Tech, f64) {
        let tech = technical::triggers(bars);
        let price = bars.last().map(|b| b.close).unwrap_or(0.0);
        let hist = self
            .st
            .score_history
            .get(code)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let e = signals::evaluate(
            self.funds.get(code),
            &tech,
            price,
            &self.cfg,
            self.st.capital,
            self.st.positions.get(code),
            hist,
        );
        (e, tech, price)
    }

    fn prices(&self, codes: &[String], range: &str) -> BTreeMap<String, Vec<Bar>> {
        let mut out = BTreeMap::new();
        for c in codes {
            match yahoo::daily_bars(&self.agent, c, range) {
                Ok(b) if !b.is_empty() => {
                    out.insert(c.clone(), b);
                }
                Ok(_) => eprintln!("[{c}] harga kosong"),
                Err(e) => eprintln!("[{c}] {e}"),
            }
        }
        out
    }

    fn format_signal(&self, code: &str, e: &Eval, t: &Tech, price: f64) -> String {
        let mut l = vec![format!("<b>{}</b> · {}", link(code), escape(e.status))];
        l.push(format!(
            "Harga {} · Nilai intrinsik {} · MoS {} (syarat {})",
            rp(price),
            e.iv.map(rp).unwrap_or("-".into()),
            pct(e.mos_now),
            pct(e.mos_req)
        ));
        if let Some(f) = self.funds.get(code) {
            l.push(format!(
                "Skor Buffett {} ({}) · data {}",
                f.score.score,
                f.score.grade,
                pct(Some(f.score.coverage))
            ));
        }
        l.extend(e.reasons.iter().map(|r| format!("• {}", escape(r))));
        if [signals::BUY, signals::WAIT, signals::ADD].contains(&e.status) {
            for s in &e.plan {
                let lots = s.lots.map(|n| format!(" · {n} lot")).unwrap_or_default();
                l.push(format!("  {}: ≤ {}{lots}", s.label, rp(s.price)));
            }
        }
        if t.ok {
            l.push(format!(
                "RSI {:.0} · MA20 {} · MA50 {}",
                t.rsi,
                rp(t.ma20),
                rp(t.ma50)
            ));
        }
        l.join("\n")
    }

    fn format_analysis(&self, code: &str, e: &Eval, t: &Tech, price: f64) -> String {
        let mut l = vec![self.format_signal(code, e, t, price), String::new()];
        if let Some(f) = self.funds.get(code) {
            l.push("<b>Pilar</b>".into());
            l.extend(
                f.score
                    .pillars
                    .iter()
                    .map(|(p, g, m)| format!("• {}: {g}/{m}", escape(p))),
            );
            l.push("<b>Kriteria</b>".into());
            l.extend(f.score.details.iter().map(|(n, p, m)| {
                format!(
                    "• {}: {}/{m}",
                    escape(n),
                    p.map(|x| x.to_string()).unwrap_or("n/a".into())
                )
            }));
            l.push("<b>Model valuasi</b>".into());
            l.extend(
                f.models
                    .iter()
                    .map(|(n, v)| format!("• {}: {}", escape(n), rp(*v))),
            );
            l.push(format!(
                "Asumsi tumbuh {}, diskonto {}. Data per {}.",
                pct(Some(f.growth)),
                pct(Some(f.discount)),
                f.updated
            ));
        }
        l.push("Harga Yahoo tertunda kira-kira 10 menit.".into());
        l.push(DISCLAIMER.into());
        l.join("\n")
    }

    fn top_text(&self, res: &BTreeMap<String, (Eval, Tech, f64)>, title: &str) -> String {
        let mut good: Vec<_> = res
            .iter()
            .filter(|(c, (e, _, _))| {
                e.mos_now.is_some() && self.funds.get(*c).is_some_and(|f| f.score.grade != "C")
            })
            .collect();
        good.sort_by(|a, b| b.1.0.mos_now.unwrap().total_cmp(&a.1.0.mos_now.unwrap()));
        let mut l = vec![
            format!("<b>{title} · {}</b>", now_wib().format("%d-%m-%Y")),
            format!(
                "Dipindai {} saham, {} lolos skor Buffett (A/B). Urut dari margin of safety terbesar.",
                res.len(),
                good.len()
            ),
            String::new(),
        ];
        for (c, (e, t, p)) in good.iter().take(10) {
            l.push(self.format_signal(c, e, t, *p));
            l.push(String::new());
        }
        if good.is_empty() {
            l.push("Belum ada saham yang lolos.".into());
        }
        l.push(DISCLAIMER.into());
        l.join("\n")
    }

    // ---------- jadwal ----------

    /// Sabtu pagi: perbarui fundamental semua saham, kirim Top 10.
    fn weekly(&mut self) {
        let tracked = self.tracked();
        let mut res = BTreeMap::new();
        for (code, is_bank) in &tracked {
            let bars = match yahoo::daily_bars(&self.agent, code, "5y") {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("[{code}] {e}");
                    continue;
                }
            };
            match self.analyze_fund(code, *is_bank, &bars) {
                Ok(f) => {
                    let h = self.st.score_history.entry(code.clone()).or_default();
                    h.push(f.score.score);
                    let n = h.len();
                    h.drain(..n.saturating_sub(8));
                    self.funds.insert(code.clone(), f);
                }
                Err(e) => eprintln!("[{code}] fundamental gagal: {e}"),
            }
            res.insert(code.clone(), self.eval(code, &bars));
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        store::save_funds(&self.funds);
        self.st.save();
        self.send(&self.chat, &self.top_text(&res, "Ringkasan mingguan"));
    }

    /// Setiap hari bursa setelah tutup: kirim hanya sinyal yang statusnya berubah.
    fn daily(&mut self) {
        let codes: Vec<String> = self
            .tracked()
            .into_keys()
            .filter(|c| self.funds.contains_key(c))
            .collect();
        let prices = self.prices(&codes, "1y");
        let mut msgs = vec![];
        for (c, bars) in &prices {
            let (e, t, p) = self.eval(c, bars);
            if signals::ACTIONABLE.contains(&e.status)
                && self.st.alerted.get(c).map(String::as_str) != Some(e.status)
            {
                msgs.push(self.format_signal(c, &e, &t, p));
            }
            self.st.alerted.insert(c.clone(), e.status.to_string());
        }
        let head = format!(
            "<b>Sinyal harian · {}</b>\nDicek {} saham.",
            now_wib().format("%d-%m-%Y"),
            prices.len()
        );
        let body = if msgs.is_empty() {
            "Tidak ada sinyal baru hari ini.".to_string()
        } else {
            msgs.join("\n\n")
        };
        self.send(&self.chat, &format!("{head}\n\n{body}\n\n{DISCLAIMER}"));
        self.st.save();
    }

    /// Balas perintah Telegram yang masuk sejak pengecekan terakhir.
    fn poll(&mut self) {
        let Some(bot) = &self.bot else {
            eprintln!("TELEGRAM_BOT_TOKEN belum diset");
            return;
        };
        let ups = match bot.updates(self.st.tg_offset) {
            Ok(u) => u,
            Err(e) => {
                eprintln!("{e}");
                return;
            }
        };
        for u in ups {
            self.st.tg_offset = u["update_id"].as_i64().unwrap_or(0) + 1;
            let msg = &u["message"];
            let text = msg["text"].as_str().unwrap_or("").trim().to_string();
            let chat = msg["chat"]["id"]
                .as_i64()
                .map(|i| i.to_string())
                .unwrap_or_default();
            if !text.starts_with('/') || chat.is_empty() {
                continue;
            }
            let cmd = text
                .split_whitespace()
                .next()
                .unwrap()
                .split('@')
                .next()
                .unwrap()
                .to_lowercase();
            if cmd == "/chatid" {
                self.send(&chat, &format!("ID chat ini: <code>{chat}</code>"));
                continue;
            }
            if chat != self.chat {
                continue; // hanya melayani room chat milik Anda
            }
            let reply = self.handle(&cmd, &text);
            self.send(&chat, &reply);
        }
        self.st.save();
    }

    fn handle(&mut self, cmd: &str, text: &str) -> String {
        let args: Vec<String> = text
            .split_whitespace()
            .skip(1)
            .map(|a| a.to_uppercase())
            .collect();
        match (cmd, args.as_slice()) {
            ("/start" | "/bantuan" | "/help", _) => HELP.into(),
            ("/analisa", [code, ..]) => self.analyze(code),
            ("/top", _) => {
                let codes: Vec<String> = self
                    .tracked()
                    .into_keys()
                    .filter(|c| self.funds.contains_key(c))
                    .collect();
                let res: BTreeMap<_, _> = self
                    .prices(&codes, "1y")
                    .iter()
                    .map(|(c, b)| (c.clone(), self.eval(c, b)))
                    .collect();
                self.top_text(&res, "Top kandidat")
            }
            ("/watchlist", _) => format!(
                "Watchlist: {}\nUniverse tetap dipindai: data/universe.txt",
                if self.st.watchlist.is_empty() {
                    "kosong".into()
                } else {
                    self.st.watchlist.join(", ")
                }
            ),
            ("/tambah", codes) if !codes.is_empty() => {
                for c in codes {
                    if !self.st.watchlist.contains(c) {
                        self.st.watchlist.push(c.clone());
                    }
                }
                self.st.watchlist.sort();
                format!(
                    "Ditambahkan: {}. Fundamentalnya dihitung saat /analisa atau pemindaian Sabtu.",
                    codes.join(", ")
                )
            }
            ("/hapus", codes) if !codes.is_empty() => {
                self.st.watchlist.retain(|c| !codes.contains(c));
                format!("Dihapus: {}", codes.join(", "))
            }
            ("/modal", [n]) => match n.replace(['.', ','], "").parse::<f64>() {
                Ok(v) if v > 0.0 => {
                    self.st.capital = v;
                    format!(
                        "Modal diset Rp{}. Lot di rencana entry dihitung dari {}% modal per saham.",
                        rp(v),
                        self.cfg.max_per_stock * 100.0
                    )
                }
                _ => "Format: /modal 50000000".into(),
            },
            ("/beli" | "/jual", [code, price, lots]) => {
                match (price.replace(',', ".").parse::<f64>(), lots.parse::<u64>()) {
                    (Ok(p), Ok(l)) if p > 0.0 && l > 0 => self.trade(cmd == "/beli", code, p, l),
                    _ => "Format: /beli KODE HARGA LOT, mis. /beli BBCA 8500 10".into(),
                }
            }
            ("/posisi", _) => self.positions_text(),
            _ => "Perintah tidak dikenal atau formatnya kurang. Ketik /bantuan.".into(),
        }
    }

    fn analyze(&mut self, code: &str) -> String {
        let bars = match yahoo::daily_bars(&self.agent, code, "5y") {
            Ok(b) if b.len() > 1 => b,
            _ => {
                return format!(
                    "Kode {} tidak ditemukan di Yahoo Finance (.JK).",
                    escape(code)
                );
            }
        };
        if !self.funds.contains_key(code) {
            let is_bank = self.tracked().get(code).copied().unwrap_or(false);
            match self.analyze_fund(code, is_bank, &bars) {
                Ok(f) => {
                    self.funds.insert(code.to_string(), f);
                    store::save_funds(&self.funds);
                }
                Err(e) => eprintln!("[{code}] {e}"),
            }
        }
        let (e, t, p) = self.eval(code, &bars);
        self.format_analysis(code, &e, &t, p)
    }

    fn trade(&mut self, buy: bool, code: &str, price: f64, lots: u64) -> String {
        if buy && !self.funds.contains_key(code) {
            self.analyze(code); // simpan skor & nilai intrinsik saat beli untuk investigasi nanti
        }
        let date = now_wib().format("%Y-%m-%d %H:%M").to_string();
        self.st.journal.push(Trade {
            date: date.clone(),
            side: if buy { "beli" } else { "jual" }.into(),
            code: code.into(),
            price,
            lots,
        });
        let fund = self.funds.get(code);
        if buy {
            let had_trigger = matches!(
                self.st.alerted.get(code).map(String::as_str),
                Some(signals::BUY | signals::ADD)
            );
            let p = self.st.positions.entry(code.into()).or_insert(Position {
                lots: 0,
                avg: price,
                opened: date,
                score_at_entry: fund.map(|f| f.score.score),
                iv_at_entry: fund.and_then(|f| f.iv),
                had_trigger,
            });
            p.avg = (p.avg * p.lots as f64 + price * lots as f64) / (p.lots + lots) as f64;
            p.lots += lots;
            return format!(
                "Tercatat beli {code} {lots} lot @ {}. Rata-rata {} untuk {} lot.",
                rp(price),
                rp(p.avg),
                p.lots
            );
        }
        let Some(p) = self.st.positions.get(code).cloned() else {
            return format!("Tidak ada posisi {code}.");
        };
        let mut out = vec![format!(
            "Tercatat jual {code} {} lot @ {}.",
            lots.min(p.lots),
            rp(price)
        )];
        if price < p.avg {
            out.push("<b>Investigasi kerugian</b>".into());
            out.extend(
                signals::post_mortem(&p, price, fund)
                    .iter()
                    .map(|l| format!("• {}", escape(l))),
            );
        } else {
            out.push(format!(
                "Untung {:.1}% sebelum fee.",
                (price / p.avg - 1.0) * 100.0
            ));
        }
        if lots >= p.lots {
            self.st.positions.remove(code);
        } else {
            self.st.positions.get_mut(code).unwrap().lots -= lots;
        }
        out.join("\n")
    }

    fn positions_text(&self) -> String {
        if self.st.positions.is_empty() {
            return "Belum ada posisi. Catat dengan /beli KODE HARGA LOT.".into();
        }
        let codes: Vec<String> = self.st.positions.keys().cloned().collect();
        let prices = self.prices(&codes, "1y");
        let mut l = vec!["<b>Posisi</b>".to_string()];
        for (c, p) in &self.st.positions {
            match prices.get(c) {
                Some(b) => {
                    let (e, _, now) = self.eval(c, b);
                    l.push(format!(
                        "{} {} lot · avg {} · harga {} ({}) · {}",
                        link(c),
                        p.lots,
                        rp(p.avg),
                        rp(now),
                        pct(Some(now / p.avg - 1.0)),
                        escape(e.status)
                    ));
                }
                None => l.push(format!("{} {} lot · avg {}", link(c), p.lots, rp(p.avg))),
            }
        }
        l.join("\n")
    }

    /// Tampilkan semua chat yang pernah mengirim pesan ke bot (untuk mengisi TELEGRAM_CHAT_ID).
    fn chatid(&self) {
        let Some(bot) = &self.bot else {
            return eprintln!("TELEGRAM_BOT_TOKEN belum diset");
        };
        match bot.updates(0) {
            Ok(ups) if ups.is_empty() => {
                println!("Belum ada pesan. Kirim /chatid ke bot atau di grup, lalu jalankan lagi.")
            }
            Ok(ups) => {
                for u in ups {
                    let c = [&u["message"]["chat"], &u["my_chat_member"]["chat"]]
                        .into_iter()
                        .find(|c| !c.is_null())
                        .cloned()
                        .unwrap_or_default();
                    if !c.is_null() {
                        println!(
                            "{}  {}  {}",
                            c["id"],
                            c["type"].as_str().unwrap_or(""),
                            c["title"].as_str().or(c["username"].as_str()).unwrap_or("")
                        );
                    }
                }
            }
            Err(e) => eprintln!("{e}"),
        }
    }

    /// Daftarkan menu perintah & kirim pesan uji ke room chat.
    fn setup(&self) {
        let Some(bot) = &self.bot else {
            return eprintln!("TELEGRAM_BOT_TOKEN belum diset");
        };
        if let Err(e) = bot.set_commands() {
            eprintln!("{e}");
        }
        if self.chat.is_empty() {
            return eprintln!("TELEGRAM_CHAT_ID belum diset");
        }
        self.send(
            &self.chat,
            &format!("✅ Bot terhubung ke room chat ini.\n\n{HELP}"),
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut app = App::new();
    match args.get(1).map(String::as_str) {
        Some("weekly") => app.weekly(),
        Some("daily") => app.daily(),
        Some("poll") => app.poll(),
        Some("chatid") => app.chatid(),
        Some("setup") => app.setup(),
        // Jalankan perintah bot tanpa Telegram, mis.: bot-saham cmd "/beli BBRI 3000 10"
        Some("cmd") if args.len() > 2 => {
            let text = args[2..].join(" ");
            let cmd = text.split_whitespace().next().unwrap_or("").to_lowercase();
            let out = app.handle(&cmd, &text);
            println!("{out}");
            app.st.save();
        }
        Some("analyze") if args.len() > 2 => {
            let out = app.analyze(&args[2].to_uppercase());
            println!("{out}");
        }
        _ => eprintln!(
            "Pemakaian: bot-saham <weekly|daily|poll|analyze KODE|cmd \"/perintah\"|chatid|setup>"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_rupiah() {
        assert_eq!(rp(1234567.0), "1.234.567");
        assert_eq!(rp(950.0), "950");
        assert_eq!(rp(-1500.0), "-1.500");
        assert_eq!(pct(Some(0.256)), "25,6%");
    }
}
