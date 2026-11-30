use apex_chart::histogram::{HistogramPoint, HistogramPointError};
use apex_chart::series::{CandlestickPoint, CandlestickPointError};
use apex_chart::time_point::TimePoint;
use thiserror::Error;

use crate::market::candle::MarketCandle;
use crate::market::errors::MarketError;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarketCandleChartPoints {
    pub candlestick: CandlestickPoint,
    pub histogram: HistogramPoint,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MarketCandleChartAdapterError {
    #[error(transparent)]
    Market(#[from] MarketError),
    #[error("rango temporal inválido: open={open_time_ms}, close={close_time_ms}")]
    InvalidTimeRange {
        open_time_ms: i64,
        close_time_ms: i64,
    },
    #[error("punto OHLC incompatible con apex-chart: {0:?}")]
    Candlestick(CandlestickPointError),
    #[error("punto de volumen incompatible con apex-chart: {0:?}")]
    Histogram(HistogramPointError),
}

pub fn adapt_market_candle(
    market_candle: &MarketCandle,
) -> Result<MarketCandleChartPoints, MarketCandleChartAdapterError> {
    let interval_ms = market_candle
        .close_time_ms
        .checked_sub(market_candle.open_time_ms)
        .filter(|interval| *interval > 0)
        .ok_or(MarketCandleChartAdapterError::InvalidTimeRange {
            open_time_ms: market_candle.open_time_ms,
            close_time_ms: market_candle.close_time_ms,
        })?;
    let time = TimePoint::new(
        market_candle.open_time_ms,
        market_candle.close_time_ms,
        interval_ms,
    )
    .ok_or(MarketCandleChartAdapterError::InvalidTimeRange {
        open_time_ms: market_candle.open_time_ms,
        close_time_ms: market_candle.close_time_ms,
    })?;

    if !market_candle.is_valid() {
        return Err(MarketError::InvalidResponse("OHLCV values are invalid".to_owned()).into());
    }

    let candlestick = CandlestickPoint::new(
        time,
        market_candle.open,
        market_candle.high,
        market_candle.low,
        market_candle.close,
    )
    .map_err(MarketCandleChartAdapterError::Candlestick)?;
    let histogram = HistogramPoint::new(time, market_candle.volume)
        .map_err(MarketCandleChartAdapterError::Histogram)?;

    Ok(MarketCandleChartPoints {
        candlestick,
        histogram,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::market::symbol::Symbol;
    use std::str::FromStr;

    fn market_candle(
        open_time_ms: i64,
        close_time_ms: i64,
        open: f64,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
    ) -> MarketCandle {
        MarketCandle {
            symbol: Symbol::from_str("BTC/USDT").unwrap(),
            open_time_ms,
            open,
            high,
            low,
            close,
            volume,
            close_time_ms,
        }
    }

    #[test]
    fn conversion_preserves_ohlcv_values_without_rounding() {
        let source = market_candle(
            1_700_000_000_000,
            1_700_000_060_000,
            101.12345678901234,
            108.98765432109876,
            99.00000000000001,
            106.54321098765432,
            12.34567890123456,
        );

        let points = adapt_market_candle(&source).unwrap();

        assert_eq!(points.candlestick.open(), source.open);
        assert_eq!(points.candlestick.high(), source.high);
        assert_eq!(points.candlestick.low(), source.low);
        assert_eq!(points.candlestick.close(), source.close);
        assert_eq!(points.histogram.value(), source.volume);
    }

    #[test]
    fn both_chart_points_share_the_same_time_coordinates() {
        let source = market_candle(1_000, 61_000, 100.0, 105.0, 95.0, 102.0, 10.0);

        let points = adapt_market_candle(&source).unwrap();

        assert_eq!(points.candlestick.time(), points.histogram.time());
        assert_eq!(points.candlestick.timestamp_ms(), source.open_time_ms);
        assert_eq!(points.histogram.timestamp_ms(), source.open_time_ms);
        assert_eq!(
            points.candlestick.time().close_time_ms(),
            source.close_time_ms
        );
        assert_eq!(points.candlestick.time().interval_ms(), 60_000);
    }

    #[test]
    fn zero_volume_is_preserved() {
        let source = market_candle(0, 60_000, 100.0, 105.0, 95.0, 102.0, 0.0);

        let points = adapt_market_candle(&source).unwrap();

        assert_eq!(points.histogram.value(), 0.0);
    }

    #[test]
    fn invalid_ohlcv_values_are_rejected_before_returning_points() {
        let source = market_candle(0, 60_000, 100.0, 99.0, 95.0, 102.0, 10.0);

        assert!(matches!(
            adapt_market_candle(&source),
            Err(MarketCandleChartAdapterError::Market(_))
        ));
    }

    #[test]
    fn negative_volume_is_rejected() {
        let source = market_candle(0, 60_000, 100.0, 105.0, 95.0, 102.0, -1.0);

        assert!(matches!(
            adapt_market_candle(&source),
            Err(MarketCandleChartAdapterError::Market(_))
        ));
    }

    #[test]
    fn non_finite_values_are_rejected() {
        let source = market_candle(0, 60_000, 100.0, f64::INFINITY, 95.0, 102.0, 10.0);

        assert!(matches!(
            adapt_market_candle(&source),
            Err(MarketCandleChartAdapterError::Market(_))
        ));
    }

    #[test]
    fn invalid_and_overflowing_time_ranges_are_rejected() {
        let zero_duration = market_candle(1_000, 1_000, 100.0, 105.0, 95.0, 102.0, 10.0);
        let inverted = market_candle(2_000, 1_000, 100.0, 105.0, 95.0, 102.0, 10.0);
        let overflowing = market_candle(i64::MIN, i64::MAX, 100.0, 105.0, 95.0, 102.0, 10.0);

        for source in [zero_duration, inverted, overflowing] {
            assert!(matches!(
                adapt_market_candle(&source),
                Err(MarketCandleChartAdapterError::InvalidTimeRange { .. })
            ));
        }
    }
}
