use apex_chart::histogram::HistogramPoint;
use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::scene::ChartViewportSnapshot;
use apex_chart::series::CandlestickPoint;
use apex_chart::time_point::TimePoint;
use apex_chart::vertical_viewport::VerticalViewport;
use apex_trader::application::chart_state::ChartState;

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
fn chart_state_accepts_native_typed_series_points() {
    let mut chart = ChartState::new();
    let tp = TimePoint::new(0, 60_000, 60_000).expect("valid interval");
    let valid = CandlestickPoint::new(tp, 1.0, 2.0, 0.5, 1.5).expect("valid candle");
    let histogram = HistogramPoint::new(tp, 100.0).expect("valid volume");
    assert!(chart.upsert_paired_points(valid, histogram).is_ok());
    assert!(CandlestickPoint::new(tp, f64::NAN, 2.0, 0.5, 1.5).is_err());
}
