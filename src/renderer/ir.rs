use crate::chart::layout::{ChartLayout, Rect};
use apex_chart::coordinates::ScreenPoint;

use apex_chart::scene::{ChartScene, RenderLayer};

#[derive(Debug, Clone)]
pub struct RenderFrame {
    pub rect: Rect,
    pub origin: ScreenPoint,
    pub layout: ChartLayout,
    pub layers: Vec<RenderLayer>,
    pub crosshair_pos: Option<ScreenPoint>,
}

impl RenderFrame {
    pub fn from_scene(
        scene: &ChartScene<'_>,
        width: f64,
        height: f64,
        origin: ScreenPoint,
        include_series: bool,
    ) -> Self {
        let layout = ChartLayout::compute(width, height);
        let layers = if include_series && layout.is_valid() {
            vec![scene.build_series_layer(&layout)]
        } else {
            Vec::new()
        };
        Self {
            rect: layout.full,
            origin,
            layout,
            layers,
            crosshair_pos: scene.crosshair_pos,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex_chart::histogram::HistogramPoint;
    use apex_chart::scene::InvalidationMask;
    use apex_chart::series::CandlestickPoint;
    use apex_chart::time_point::TimePoint;

    fn sample_scene<'a>(
        candlesticks: &'a [CandlestickPoint],
        histograms: &'a [HistogramPoint],
    ) -> ChartScene<'a> {
        ChartScene {
            candlestick_points: candlesticks,
            histogram_points: histograms,
            viewport: apex_chart::scene::ChartViewportSnapshot::new(
                apex_chart::horizontal_viewport::HorizontalViewport::new(),
                apex_chart::vertical_viewport::VerticalViewport::new(),
            ),
            price_range: 10.0,
            center_price: 102.0,
            price_tick_size: 0.01,
            max_volume: 1_000.0,
            candle_count: candlesticks.len(),
            screen_width: 500.0,
            screen_height: 400.0,
            crosshair_pos: None,
            invalidation_mask: InvalidationMask::none(),
            series_style: Default::default(),
        }
    }

    #[test]
    fn scene_keeps_typed_series_references() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candles = [CandlestickPoint::new(time, 100.0, 105.0, 99.0, 103.0).unwrap()];
        let volumes = [HistogramPoint::new(time, 1_000.0).unwrap()];
        let candle_ptr = candles.as_ptr();
        let scene = sample_scene(&candles, &volumes);
        assert_eq!(scene.candlestick_points.as_ptr(), candle_ptr);
        assert_eq!(scene.candlestick_points[0].close(), 103.0);
        assert_eq!(scene.histogram_points[0].value(), 1_000.0);
    }

    #[test]
    fn empty_scene_has_no_series() {
        let scene = ChartScene::empty();
        assert!(scene.candlestick_points.is_empty());
        assert!(scene.histogram_points.is_empty());
    }

    #[test]
    fn series_layer_uses_shared_indices_for_candles_and_volume() {
        let time_a = TimePoint::new(0, 60_000, 60_000).unwrap();
        let time_b = TimePoint::new(60_000, 120_000, 60_000).unwrap();
        let candles = [
            CandlestickPoint::new(time_a, 100.0, 105.0, 99.0, 103.0).unwrap(),
            CandlestickPoint::new(time_b, 103.0, 108.0, 102.0, 106.0).unwrap(),
        ];
        let volumes = [
            HistogramPoint::new(time_a, 500.0).unwrap(),
            HistogramPoint::new(time_b, 700.0).unwrap(),
        ];
        let scene = sample_scene(&candles, &volumes);
        let layout = ChartLayout::compute(500.0, 400.0);
        let layer = scene.build_series_layer(&layout);
        assert_eq!(layer.candles.len(), 2);
        assert_eq!(layer.volume_bars.len(), 2);
        assert_eq!(layer.candles[1].index, layer.volume_bars[1].index);
        assert_eq!(layer.candles[1].volume, 700.0);
    }

    #[test]
    fn mismatched_series_are_not_rendered() {
        let time = TimePoint::new(0, 60_000, 60_000).unwrap();
        let candles = [CandlestickPoint::new(time, 100.0, 105.0, 99.0, 103.0).unwrap()];
        let scene = sample_scene(&candles, &[]);
        let layout = ChartLayout::compute(500.0, 400.0);
        assert!(scene.build_series_layer(&layout).candles.is_empty());
    }
}
