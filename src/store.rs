//! Konfigurasi, state bot, dan cache fundamental dalam file JSON di folder data/.
use crate::{fundamentals::Metrics, score::Score};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    std::env::var("BOT_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data"))
}

fn load<T: DeserializeOwned + Default>(name: &str) -> T {
    match std::fs::read_to_string(data_dir().join(name)) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_else(|e| panic!("{name} rusak: {e}")),
        Err(_) => T::default(),
    }
}

fn save<T: Serialize>(name: &str, v: &T) {
    let dir = data_dir();
    std::fs::create_dir_all(&dir).expect("tidak bisa membuat folder data");
    std::fs::write(dir.join(name), serde_json::to_string_pretty(v).unwrap())
        .expect("gagal menulis data");
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Yield SBN 10 tahun; perbarui berkala dari situs DJPPR / Bank Indonesia.
    pub sbn_yield: f64,
    pub equity_premium: f64,
    pub mos_a: f64,
    pub mos_b: f64,
    pub sell_partial: f64,
    pub sell_all: f64,
    pub review_drawdown: f64,
    pub max_per_stock: f64,
    pub score_min: u32,
    pub min_coverage: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            sbn_yield: 0.065,
            equity_premium: 0.04,
            mos_a: 0.25,
            mos_b: 0.35,
            sell_partial: 1.3,
            sell_all: 1.5,
            review_drawdown: 0.20,
            max_per_stock: 0.15,
            score_min: 65,
            min_coverage: 0.6,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        load("config.json")
    }
    pub fn discount_rate(&self) -> f64 {
        self.sbn_yield + self.equity_premium
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Position {
    pub lots: u64,
    pub avg: f64,
    pub opened: String,
    pub score_at_entry: Option<u32>,
    pub iv_at_entry: Option<f64>,
    pub had_trigger: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trade {
    pub date: String,
    pub side: String,
    pub code: String,
    pub price: f64,
    pub lots: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub capital: f64,
    pub watchlist: Vec<String>,
    pub positions: BTreeMap<String, Position>,
    pub journal: Vec<Trade>,
    pub tg_offset: i64,
    pub score_history: BTreeMap<String, Vec<u32>>,
    pub alerted: BTreeMap<String, String>,
}

impl State {
    pub fn load() -> Self {
        load("state.json")
    }
    pub fn save(&self) {
        save("state.json", self)
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Fund {
    #[serde(flatten)]
    pub score: Score,
    pub iv: Option<f64>,
    pub models: Vec<(String, f64)>,
    pub growth: f64,
    pub discount: f64,
    pub is_bank: bool,
    pub metrics: Metrics,
    pub updated: String,
}

pub type FundCache = BTreeMap<String, Fund>;

pub fn load_funds() -> FundCache {
    load("fundamentals.json")
}

pub fn save_funds(c: &FundCache) {
    save("fundamentals.json", c)
}

/// Universe: satu kode per baris, tambahkan kata `bank` untuk emiten bank. `#` = komentar.
pub fn universe() -> Vec<(String, bool)> {
    let s = std::fs::read_to_string(data_dir().join("universe.txt")).unwrap_or_default();
    s.lines()
        .filter_map(|l| {
            let l = l.split('#').next().unwrap().trim();
            let mut it = l.split_whitespace();
            let code = it.next()?.to_uppercase();
            Some((code, it.any(|w| w.eq_ignore_ascii_case("bank"))))
        })
        .collect()
}
