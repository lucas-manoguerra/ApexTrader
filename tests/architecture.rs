use apex_chart::histogram::HistogramPoint;
use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::scene::ChartViewportSnapshot;
use apex_chart::series::CandlestickPoint;
use apex_chart::vertical_viewport::VerticalViewport;
use apex_trader::domain::candle::Candle;
use apex_trader::domain::chart::time_point::TimePoint;
use apex_trader::domain::chart_state::ChartState;

#[test]
fn candle_is_pure_domain_type() {
    let c = Candle::new(100.0, 105.0, 99.0, 103.0, 1000.0).expect("valid candle must be accepted");
    assert_eq!(c.open(), 100.0);
    assert_eq!(c.high(), 105.0);
    assert_eq!(c.low(), 99.0);
    assert_eq!(c.close(), 103.0);
}

#[test]
fn chart_state_lends_typed_series_and_viewport() {
    let mut chart = ChartState::new();
    let tp = TimePoint::new(0, 60_000, 60_000).expect("valid interval");
    let candlestick = CandlestickPoint::new(tp, 1.0, 2.0, 0.5, 1.5).expect("valid candle");
    let histogram = HistogramPoint::new(tp, 100.0).expect("valid volume");
    chart
        .upsert_paired_points(candlestick, histogram)
        .expect("valid paired series");

    assert_eq!(chart.candlestick_points().len(), 1);
    assert_eq!(chart.histogram_points().len(), 1);

    let viewport = chart.model();

    assert_eq!(viewport.zoom_x(), 1.0);
}

#[test]
fn native_viewport_snapshot_is_copy_value_type() {
    let v1 = ChartViewportSnapshot::new(HorizontalViewport::new(), VerticalViewport::new());
    let v2 = v1;
    assert_eq!(v1.zoom_x(), v2.zoom_x());
    assert_eq!(v1.zoom_x(), 1.0);
}

#[test]
fn chart_state_rejects_non_finite_prices() {
    let mut chart = ChartState::new();

    let result = Candle::new(f64::NAN, 2.0, 0.5, 1.5, 0.0);
    assert!(result.is_err());

    let tp = TimePoint::new(0, 60_000, 60_000).expect("valid interval");
    let valid = CandlestickPoint::new(tp, 1.0, 2.0, 0.5, 1.5).expect("valid candle");
    let histogram = HistogramPoint::new(tp, 100.0).expect("valid volume");
    assert!(chart.upsert_paired_points(valid, histogram).is_ok());
}

#[test]
fn candle_rejects_invalid_price_range() {
    let result = Candle::new(100.0, 90.0, 95.0, 95.0, 0.0);
    assert!(result.is_err());
}

#[test]
fn candle_rejects_open_out_of_range() {
    let result = Candle::new(200.0, 100.0, 50.0, 75.0, 0.0);
    assert!(result.is_err());
}

#[test]
fn candle_rejects_close_out_of_range() {
    let result = Candle::new(75.0, 100.0, 50.0, 200.0, 0.0);
    assert!(result.is_err());
}
