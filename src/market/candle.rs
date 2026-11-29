use crate::domain::candle::Candle;
use crate::market::errors::MarketError;
use crate::market::symbol::Symbol;

#[derive(Debug, Clone, PartialEq)]
pub struct MarketCandle {
    pub symbol: Symbol,
    pub open_time_ms: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
    pub close_time_ms: i64,
}

impl MarketCandle {
    pub fn to_domain_candle(&self) -> Result<Candle, MarketError> {
        Candle::new(self.open, self.high, self.low, self.close, self.volume)
            .map_err(|e| MarketError::InvalidResponse(format!("vela inválida: {e}")))
    }

    pub fn is_valid(&self) -> bool {
        self.open.is_finite()
            && self.high.is_finite()
            && self.low.is_finite()
            && self.close.is_finite()
            && self.volume.is_finite()
            && self.volume >= 0.0
            && self.low <= self.high
            && self.low <= self.open
            && self.open <= self.high
            && self.low <= self.close
            && self.close <= self.high
            && self
                .close_time_ms
                .checked_sub(self.open_time_ms)
                .is_some_and(|value| value > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn valid_market_candle(open_time_ms: i64, close_time_ms: i64) -> MarketCandle {
        MarketCandle {
            symbol: Symbol::from_str("BTC/USDT").expect("símbolo válido"),
            open_time_ms,
            open: 50_000.0,
            high: 51_000.0,
            low: 49_000.0,
            close: 50_500.0,
            volume: 10.5,
            close_time_ms,
        }
    }

    #[test]
    fn market_candle_to_domain_candle() {
        let candle = valid_market_candle(1_000, 2_000);
        let domain = candle.to_domain_candle().expect("vela válida");
        assert_eq!(domain.open(), 50_000.0);
        assert_eq!(domain.high(), 51_000.0);
        assert_eq!(domain.low(), 49_000.0);
        assert_eq!(domain.close(), 50_500.0);
    }

    #[test]
    fn market_candle_rejects_invalid_prices() {
        let mut candle = valid_market_candle(1_000, 2_000);
        candle.high = 49_000.0;
        assert!(!candle.is_valid());
        assert!(candle.to_domain_candle().is_err());
    }

    #[test]
    fn market_candle_rejects_zero_duration() {
        assert!(!valid_market_candle(1_000, 1_000).is_valid());
    }

    #[test]
    fn market_candle_rejects_inverted_time_range() {
        assert!(!valid_market_candle(2_000, 1_000).is_valid());
    }

    #[test]
    fn market_candle_rejects_timestamp_subtraction_overflow() {
        assert!(!valid_market_candle(i64::MIN, i64::MAX).is_valid());
    }

    #[test]
    fn market_candle_accepts_positive_duration() {
        assert!(valid_market_candle(1_000, 2_000).is_valid());
    }
}
