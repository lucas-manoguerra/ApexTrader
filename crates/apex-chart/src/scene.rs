use crate::coordinates::{ScreenPoint, VisibleRange};
use crate::histogram::HistogramPoint;
use crate::horizontal_viewport::HorizontalViewport;
use crate::layout::ChartLayout;
use crate::price_scale::PriceScaleType;
use crate::rendering::{CandleRender, VolumeBarRender};
use crate::series::CandlestickPoint;
use crate::series_rendering::{SeriesRenderContext, build_series_render_data};
use crate::vertical_viewport::VerticalViewport;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChartViewportSnapshot {
    horizontal: HorizontalViewport,
    vertical: VerticalViewport,
}

impl ChartViewportSnapshot {
    pub fn new(horizontal: HorizontalViewport, vertical: VerticalViewport) -> Self {
        Self {
            horizontal,
            vertical,
        }
    }

    pub fn visible_range(&self, last_logical_index: Option<usize>, width: f64) -> VisibleRange {
        let Some(last) = last_logical_index else {
            return VisibleRange::empty();
        };
        let Some(range) = self.horizontal.visible_range(Some(last), width) else {
            return VisibleRange::empty();
        };
        let Some(indices) = range.visible_indices(last.saturating_add(1)) else {
            return VisibleRange::empty();
        };
        VisibleRange::new(*indices.start(), *indices.end())
    }

    pub fn logical_to_screen(&self, logical: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .logical_to_coordinate(logical, last, width)
            .unwrap_or(width / 2.0)
    }

    pub fn candle_spacing(&self) -> f64 {
        self.horizontal.bar_spacing()
    }
    pub fn screen_to_logical(&self, x: f64, last: Option<usize>, width: f64) -> f64 {
        self.horizontal
            .coordinate_to_logical(x, last, width)
            .unwrap_or_default()
    }

    pub fn zoom_x(&self) -> f64 {
        self.horizontal.bar_spacing() / crate::horizontal_viewport::DEFAULT_BAR_SPACING
    }

    pub fn scale_value_to_price(&self, value: f64) -> Option<f64> {
        self.vertical
            .scale_type()
            .from_scale_value(value, self.vertical.percentage_base())
    }

    pub fn zoom_y(&self) -> f64 {
        self.vertical.zoom()
    }
    pub fn offset_y(&self) -> f64 {
        self.vertical.offset()
    }
    pub fn price_scale_type(&self) -> PriceScaleType {
        self.vertical.scale_type()
    }
    pub fn price_scale_percentage_base(&self) -> Option<f64> {
        self.vertical.percentage_base()
    }
    pub fn price_scale_inverted(&self) -> bool {
        self.vertical.is_inverted()
    }
}

use crate::rendering::RenderColor;

#[derive(Debug, Clone)]
pub struct PriceAxisLabel {
    pub text: String,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct TimeAxisLabel {
    pub text: String,
    pub x: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct CrosshairRender {
    pub x: f32,
    pub y: f32,
    pub price: f64,
    pub index: usize,
    pub color: RenderColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InvalidationReason {
    #[default]
    None,
    CursorOnly,
    Overlay,
    SeriesData,
    ScaleLayout,
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InvalidationMask {
    pub level: InvalidationReason,
}

impl InvalidationMask {
    pub fn none() -> Self {
        Self {
            level: InvalidationReason::None,
        }
    }

    pub fn is_none(&self) -> bool {
        self.level == InvalidationReason::None
    }

    pub fn merge(self, other: Self) -> Self {
        let level = if self.level as u8 > other.level as u8 {
            self.level
        } else {
            other.level
        };
        Self { level }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewport_snapshot_preserves_core_axis_state_for_rendering() {
        let mut horizontal = HorizontalViewport::new();
        assert!(horizontal.set_bar_spacing(12.0));
        assert!(horizontal.set_right_offset(2.0));
        let mut vertical = VerticalViewport::new();
        assert!(vertical.set_zoom_preserving_auto_scale(1.5));
        assert!(vertical.set_offset_preserving_auto_scale(0.25));
        vertical.set_inverted(true);
        let snapshot = ChartViewportSnapshot::new(horizontal, vertical);

        assert_eq!(snapshot.candle_spacing(), 12.0);
        assert_eq!(snapshot.zoom_x(), 0.6);
        assert_eq!(snapshot.zoom_y(), 1.5);
        assert_eq!(snapshot.offset_y(), 0.25);
        assert!(snapshot.price_scale_inverted());
        let x = snapshot.logical_to_screen(10.0, Some(20), 400.0);
        assert!((snapshot.screen_to_logical(x, Some(20), 400.0) - 10.0).abs() < 1e-10);
        assert!(!snapshot.visible_range(Some(20), 400.0).is_empty());
    }

    #[test]
    fn invalidation_mask_merges_by_severity() {
        let cursor = InvalidationMask {
            level: InvalidationReason::CursorOnly,
        };
        let data = InvalidationMask {
            level: InvalidationReason::SeriesData,
        };

        assert_eq!(cursor.merge(data), data);
        assert_eq!(data.merge(cursor), data);
    }

    #[test]
    fn invalidation_mask_none_is_identity() {
        let mask = InvalidationMask {
            level: InvalidationReason::Overlay,
        };

        assert_eq!(mask.merge(InvalidationMask::none()), mask);
        assert_eq!(InvalidationMask::none().merge(mask), mask);
        assert!(InvalidationMask::none().is_none());
        assert!(!mask.is_none());
    }
}

#[derive(Debug, Clone, Default)]
pub struct RenderLayer {
    pub candles: Vec<CandleRender>,
    pub volume_bars: Vec<VolumeBarRender>,
    pub price_axis_labels: Vec<PriceAxisLabel>,
    pub time_axis_labels: Vec<TimeAxisLabel>,
    pub crosshair: Option<CrosshairRender>,
}

#[derive(Debug, Clone)]
pub struct ChartScene<'a> {
    pub candlestick_points: &'a [CandlestickPoint],
    pub histogram_points: &'a [HistogramPoint],
    pub viewport: ChartViewportSnapshot,
    pub price_range: f64,
    pub center_price: f64,
    pub price_tick_size: f64,
    pub max_volume: f64,
    pub candle_count: usize,
    pub screen_width: f64,
    pub screen_height: f64,
    pub crosshair_pos: Option<ScreenPoint>,
    pub invalidation_mask: InvalidationMask,
}

impl<'a> ChartScene<'a> {
    pub fn empty() -> Self {
        Self {
            candlestick_points: &[],
            histogram_points: &[],
            viewport: ChartViewportSnapshot::new(
                HorizontalViewport::new(),
                VerticalViewport::new(),
            ),
            price_range: 0.0,
            center_price: 0.0,
            price_tick_size: 0.01,
            max_volume: 0.0,
            candle_count: 0,
            screen_width: 0.0,
            screen_height: 0.0,
            crosshair_pos: None,
            invalidation_mask: InvalidationMask::none(),
        }
    }
}

impl<'a> Default for ChartScene<'a> {
    fn default() -> Self {
        Self::empty()
    }
}

impl ChartScene<'_> {
    pub fn build_series_layer(&self, layout: &ChartLayout) -> RenderLayer {
        if self.candlestick_points.is_empty()
            || self.histogram_points.len() != self.candlestick_points.len()
            || !self.price_range.is_finite()
            || self.price_range <= 0.0
            || !self.center_price.is_finite()
        {
            return RenderLayer::default();
        }

        let plot_width = layout.plot_width();
        let visible = self
            .viewport
            .visible_range(self.candle_count.checked_sub(1), plot_width);
        if visible.is_empty() {
            return RenderLayer::default();
        }

        let first_center_x = self.viewport.logical_to_screen(
            visible.first as f64,
            self.candle_count.checked_sub(1),
            plot_width,
        ) + layout.plot.left;
        let (candles, volume_bars) = build_series_render_data(
            self.candlestick_points,
            self.histogram_points,
            SeriesRenderContext {
                visible_range: visible,
                first_center_x,
                bar_spacing: self.viewport.candle_spacing(),
                plot_top: layout.plot.top,
                plot_height: layout.plot_height(),
                volume_panel_height: layout.volume_panel.height(),
                volume_panel_bottom: layout.volume_panel.bottom,
                price_range: self.price_range,
                center_scale_value: self.center_price,
                zoom_y: self.viewport.zoom_y(),
                offset_y: self.viewport.offset_y(),
                price_scale_type: self.viewport.price_scale_type(),
                percentage_base: self.viewport.price_scale_percentage_base(),
                inverted: self.viewport.price_scale_inverted(),
                max_volume: self.max_volume,
            },
        );

        RenderLayer {
            candles,
            volume_bars,
            ..RenderLayer::default()
        }
    }
}
