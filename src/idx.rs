//! Aturan pasar BEI: fraksi harga, lot, biaya.

pub const LOT: f64 = 100.0;
pub const FEE_BUY: f64 = 0.0015;

/// Fraksi harga BEI untuk saham reguler.
pub fn tick(price: f64) -> f64 {
    match price {
        p if p < 200.0 => 1.0,
        p if p < 500.0 => 2.0,
        p if p < 2000.0 => 5.0,
        p if p < 5000.0 => 10.0,
        _ => 25.0,
    }
}

/// Bulatkan ke bawah ke fraksi harga (untuk harga beli).
pub fn round_down(price: f64) -> f64 {
    let t = tick(price);
    (price / t).floor() * t
}

/// Jumlah lot yang terbeli dengan dana `amount`, termasuk fee beli.
pub fn lots_for(amount: f64, price: f64) -> u64 {
    if price <= 0.0 || amount <= 0.0 {
        return 0;
    }
    (amount / (price * LOT * (1.0 + FEE_BUY))).floor() as u64
}

pub fn stockbit_url(code: &str) -> String {
    format!("https://stockbit.com/symbol/{}", code.to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fraksi_harga() {
        assert_eq!(round_down(199.0), 199.0);
        assert_eq!(round_down(499.0), 498.0);
        assert_eq!(round_down(1999.0), 1995.0);
        assert_eq!(round_down(4999.0), 4990.0);
        assert_eq!(round_down(9999.0), 9975.0);
    }

    #[test]
    fn lot() {
        // Rp10 juta di harga 1.000: 100 lot tanpa fee, 99 lot dengan fee 0,15%.
        assert_eq!(lots_for(10_000_000.0, 1000.0), 99);
        assert_eq!(lots_for(0.0, 1000.0), 0);
    }
}
