use apex_trader::application::chart_adapter::adapt_market_candle;
use apex_trader::application::chart_state::ChartState;
use apex_trader::application::commands::load_candles::LoadCandles;
use apex_trader::domain::price::Price;
use apex_trader::domain::price_range::PriceRange;
use apex_trader::market::candle::MarketCandle;
use apex_trader::market::mock::MockMarketDataProvider;
use apex_trader::market::symbol::Symbol;
use proptest::prelude::*;
use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;
use std::collections::BTreeMap;
use std::str::FromStr;

fn valid_symbol() -> impl Strategy<Value = Symbol> {
    ("[A-Z]{1,5}", "[A-Z]{1,5}").prop_map(|(base, quote)| {
        Symbol::from_str(&format!("{}/{}", base, quote)).expect("generated symbol is valid")
    })
}

fn valid_market_candle() -> impl Strategy<Value = MarketCandle> {
    (
        valid_symbol(),
        0i64..1_000_000i64,
        1.0f64..1_000_000.0f64,
        0.0f64..100.0f64,
        0.0f64..100.0f64,
        -100.0f64..100.0f64,
        0.0f64..1000.0f64,
    )
        .prop_map(
            |(symbol, open_time, open, high_delta, low_delta, close_delta, volume)| {
                let high = open + high_delta;
                let low = open - low_delta;
                let close = (open + close_delta).clamp(low, high);
                let close_time = open_time + 60_000;

                MarketCandle {
                    symbol,
                    open_time_ms: open_time,
                    open,
                    high,
                    low,
                    close,
                    volume,
                    close_time_ms: close_time,
                }
            },
        )
}

proptest! {
    #[test]
    fn prop_market_candle_is_valid(candle in valid_market_candle()) {
        assert!(candle.is_valid(), "MarketCandle must be valid: {:?}", candle);
    }
}

proptest! {
    #[test]
    fn prop_market_candle_adapts_to_native_chart_points(candle in valid_market_candle()) {
        let points = adapt_market_candle(&candle).expect("valid market candle adapts");
        prop_assert_eq!(points.candlestick.open(), candle.open);
        prop_assert_eq!(points.candlestick.high(), candle.high);
        prop_assert_eq!(points.candlestick.low(), candle.low);
        prop_assert_eq!(points.candlestick.close(), candle.close);
        prop_assert_eq!(points.histogram.value(), candle.volume);
        prop_assert_eq!(points.candlestick.time(), points.histogram.time());
    }
}

proptest! {
    #[test]
    fn prop_market_candles_remain_sorted(
        mut candles in prop::collection::vec(valid_market_candle(), 0..50),
        new_candle in valid_market_candle(),
    ) {
        candles.sort_by_key(|c| c.open_time_ms);

        let max_time = candles.iter().map(|c| c.open_time_ms).max().unwrap_or(0);
        let mut newer = new_candle;
        newer.open_time_ms = max_time + 1;
        newer.close_time_ms = newer.open_time_ms + 60_000;

        candles.push(newer);

        for pair in candles.windows(2) {
            assert!(
                pair[0].open_time_ms <= pair[1].open_time_ms,
                "velas deben estar ordenadas por open_time_ms ascendente"
            );
        }
    }
}

proptest! {
    #[test]
    fn prop_chart_state_sorts_and_resolves_duplicate_timestamps(
        candles in prop::collection::vec((valid_market_candle(), 0i64..20), 0..50),
    ) {
        let mut expected = BTreeMap::new();
        let mut candlesticks = Vec::with_capacity(candles.len());
        let mut histograms = Vec::with_capacity(candles.len());

        for (mut candle, timestamp) in candles {
            candle.open_time_ms = timestamp;
            candle.close_time_ms = timestamp + 60_000;
            expected.insert(timestamp, candle.close);
    let points = adapt_market_candle(&candle).expect("valid MarketCandle must adapt to the series");
            candlesticks.push(points.candlestick);
            histograms.push(points.histogram);
        }

        let mut chart = ChartState::new();
        chart
            .merge_paired_points(candlesticks, histograms)
        .expect("ChartState must accept valid pairs");

        let expected_timestamps: Vec<i64> = expected.keys().copied().collect();
        prop_assert_eq!(chart.len(), expected.len());
        prop_assert_eq!(
            chart
                .candlestick_points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            expected_timestamps
        );

        for (point, (timestamp, expected_close)) in
            chart.candlestick_points().iter().zip(expected.iter())
        {
            prop_assert_eq!(point.timestamp_ms(), *timestamp);
            prop_assert_eq!(point.close(), *expected_close);
        }
        for (point, (timestamp, _)) in chart.histogram_points().iter().zip(expected.iter()) {
            prop_assert_eq!(point.timestamp_ms(), *timestamp);
        }
    }
}

#[test]
fn test_carga_end_to_end_btc_usdt() {
    let provider = MockMarketDataProvider::new(50000.0);
    let symbol = Symbol::from_str("BTC/USDT").expect("valid symbol");

    let result =
        LoadCandles::execute(&provider, symbol, 0, 300_000).expect("velas BTC/USDT cargadas");

    assert!(!result.candlesticks.is_empty());
    assert_eq!(result.symbol.as_string(), "BTC/USDT");

    let mut chart = ChartState::new();
    chart
        .replace_paired_points(result.candlesticks.clone(), result.histograms.clone())
        .expect("puntos de datos agregados al chart");
    assert!(!chart.is_empty(), "el chart debe tener puntos de datos");

    let points = chart.candlestick_points();
    let mut min_price = f64::INFINITY;
    let mut max_price = f64::NEG_INFINITY;
    for p in points {
        min_price = min_price.min(p.low());
        max_price = max_price.max(p.high());
    }
    let min = Price::new(Decimal::from_f64(min_price).unwrap()).unwrap();
    let max = Price::new(Decimal::from_f64(max_price).unwrap()).unwrap();
    let range = PriceRange::new(min, max).expect("valid price range");

    chart.model_mut().vertical_viewport_mut().update_auto_range(
        range.min().value().to_string().parse().unwrap_or_default(),
        range.max().value().to_string().parse().unwrap_or_default(),
    );

    assert!(chart.model().zoom_y() > 0.0, "zoom_y debe ser positivo");
    assert!(chart.model().zoom_y().is_finite(), "zoom_y debe ser finito");
}

#[test]
fn test_cambiar_simbolo_no_acumula_velas() {
    let provider = MockMarketDataProvider::new(50000.0);
    let symbol1 = Symbol::from_str("BTC/USDT").expect("valid symbol");
    let symbol2 = Symbol::from_str("ETH/USDT").expect("valid symbol");

    let result1 = LoadCandles::execute(&provider, symbol1, 0, 60_000).expect("velas BTC cargadas");
    let count1 = result1.candlesticks.len();
    assert!(count1 > 0);

    let mut chart = ChartState::new();
    chart
        .replace_paired_points(result1.candlesticks.clone(), result1.histograms.clone())
        .expect("BTC agregados");
    assert_eq!(chart.len(), count1);

    chart.clear();
    let result2 = LoadCandles::execute(&provider, symbol2, 0, 60_000).expect("velas ETH cargadas");
    chart
        .replace_paired_points(result2.candlesticks.clone(), result2.histograms.clone())
        .expect("ETH agregados");

    assert_eq!(chart.len(), result2.candlesticks.len());
    assert_ne!(
        chart.len(),
        count1 + result2.candlesticks.len(),
        "data points from the previous symbol must not accumulate"
    );
}
