//! Klien Telegram Bot API minimal (gratis).
use serde_json::{Value, json};

const LIMIT: usize = 4000;

pub struct Bot {
    agent: ureq::Agent,
    token: String,
}

impl Bot {
    pub fn from_env(agent: ureq::Agent) -> Option<Self> {
        std::env::var("TELEGRAM_BOT_TOKEN")
            .ok()
            .filter(|t| !t.is_empty())
            .map(|token| Self { agent, token })
    }

    fn call(&self, method: &str, body: Value) -> Result<Value, String> {
        let url = format!("https://api.telegram.org/bot{}/{method}", self.token);
        let v: Value = match self.agent.post(&url).send_json(body) {
            Ok(r) => r.into_json().map_err(|e| e.to_string())?,
            Err(ureq::Error::Status(_, r)) => r.into_json().map_err(|e| e.to_string())?,
            // Jangan cetak URL: berisi token.
            Err(_) => return Err(format!("Telegram {method}: koneksi gagal")),
        };
        if v["ok"].as_bool() == Some(true) {
            Ok(v["result"].clone())
        } else {
            Err(format!("Telegram {method}: {}", v["description"]))
        }
    }

    /// Kirim HTML, dipotong per baris agar di bawah batas 4096 karakter.
    pub fn send(&self, chat: &str, text: &str) -> Result<(), String> {
        let mut chunk = String::new();
        for line in text.lines() {
            if chunk.len() + line.len() + 1 > LIMIT {
                self.send_one(chat, &chunk)?;
                chunk.clear();
            }
            chunk.push_str(line);
            chunk.push('\n');
        }
        if !chunk.trim().is_empty() {
            self.send_one(chat, &chunk)?;
        }
        Ok(())
    }

    fn send_one(&self, chat: &str, text: &str) -> Result<(), String> {
        self.call("sendMessage", json!({"chat_id": chat, "text": text, "parse_mode": "HTML", "disable_web_page_preview": true})).map(|_| ())
    }

    pub fn updates(&self, offset: i64) -> Result<Vec<Value>, String> {
        let r = self.call("getUpdates", json!({"offset": offset, "timeout": 0}))?;
        Ok(r.as_array().cloned().unwrap_or_default())
    }

    pub fn set_commands(&self) -> Result<(), String> {
        let cmds = [
            ("analisa", "Analisa Buffett satu saham, mis. /analisa BBCA"),
            ("top", "10 kandidat terbaik"),
            ("posisi", "Posisi & sinyal jual"),
            ("watchlist", "Daftar pantauan"),
            ("tambah", "Tambah ke watchlist"),
            ("hapus", "Hapus dari watchlist"),
            ("beli", "Catat beli: /beli KODE HARGA LOT"),
            ("jual", "Catat jual: /jual KODE HARGA LOT"),
            ("modal", "Set modal: /modal 50000000"),
            ("chatid", "Tampilkan ID chat ini"),
            ("bantuan", "Daftar perintah"),
        ];
        let list: Vec<Value> = cmds
            .iter()
            .map(|(c, d)| json!({"command": c, "description": d}))
            .collect();
        self.call("setMyCommands", json!({"commands": list}))
            .map(|_| ())
    }
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
