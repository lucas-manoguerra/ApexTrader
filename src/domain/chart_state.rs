use crate::domain::viewport::Viewport;
use crate::errors::ChartError;
use apex_chart::autoscale::{
    AutoscaleResult, CandlestickAutoscaleMode,
    calculate_visible_candlestick_price_range as calculate_candlestick_price_range,
};
use apex_chart::chart_model::ChartModel;
use apex_chart::histogram::{HistogramPoint, HistogramSeries};
use apex_chart::logical_range::LogicalRange;
use apex_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};

const CANDLESTICK_SERIES_ID: SeriesId = SeriesId::new(1);
const HISTOGRAM_SERIES_ID: SeriesId = SeriesId::new(2);

pub struct ChartState {
    model: ChartModel,
    viewport: Viewport,
    data_revision: u64,
    zoom_step: f64,
}

impl ChartState {
    pub fn new() -> Self {
        let mut model = ChartModel::new();
        model
            .add_series(CandlestickSeries::new(CANDLESTICK_SERIES_ID))
            .expect("identidad de serie OHLC única");
        model
            .add_histogram_series(HistogramSeries::new(HISTOGRAM_SERIES_ID))
            .expect("identidad de serie de volumen única");
        Self {
            model,
            viewport: Viewport::new(),
            data_revision: 0,
            zoom_step: 0.08,
        }
    }

    pub fn sync_viewport_to_model(&mut self) {
        self.viewport.sync_to_chart_model(&mut self.model);
    }

    pub fn sync_viewport_from_model(&mut self) {
        self.viewport.sync_from_chart_model(&self.model);
    }

    pub fn model(&self) -> &ChartModel {
        &self.model
    }

    pub fn model_mut(&mut self) -> &mut ChartModel {
        &mut self.model
    }

    pub fn candlestick_autoscale_mode(&self) -> CandlestickAutoscaleMode {
        self.model.candlestick_autoscale_mode()
    }

    pub fn set_candlestick_autoscale_mode(&mut self, mode: CandlestickAutoscaleMode) {
        self.model.set_candlestick_autoscale_mode(mode);
    }

    pub fn zoom_step(&self) -> f64 {
        self.zoom_step
    }

    pub fn set_zoom_step(&mut self, value: f64) -> bool {
        if !value.is_finite() || !(0.01..=0.50).contains(&value) {
            return false;
        }
        self.zoom_step = value;
        true
    }

    pub fn apply_interaction<R>(&mut self, interaction: impl FnOnce(&mut Viewport) -> R) -> R {
        let mut viewport = self.viewport;
        viewport.sync_from_chart_model(&self.model);
        let _ = viewport.set_zoom_step(self.zoom_step);
        let result = interaction(&mut viewport);
        self.zoom_step = viewport.zoom_step();
        viewport.sync_to_chart_model(&mut self.model);
        self.viewport = viewport;
        result
    }

    pub fn candlestick_series_id(&self) -> SeriesId {
        CANDLESTICK_SERIES_ID
    }
    pub fn histogram_series_id(&self) -> SeriesId {
        HISTOGRAM_SERIES_ID
    }

    pub fn candlestick_points(&self) -> &[CandlestickPoint] {
        match self.model.series().series(CANDLESTICK_SERIES_ID) {
            Some(apex_chart::series_collection::ChartSeriesRef::Candlestick(series)) => {
                series.points()
            }
            _ => &[],
        }
    }

    pub fn histogram_points(&self) -> &[HistogramPoint] {
        match self.model.series().series(HISTOGRAM_SERIES_ID) {
            Some(apex_chart::series_collection::ChartSeriesRef::Histogram(series)) => {
                series.points()
            }
            _ => &[],
        }
    }

    pub fn calculate_visible_price_range(
        &self,
        first_index: usize,
        last_index: usize,
        mode: CandlestickAutoscaleMode,
    ) -> Option<(f64, f64)> {
        let visible_range = LogicalRange::new(first_index as f64, last_index as f64)?;
        match calculate_candlestick_price_range(self.model.series(), visible_range, mode).ok()? {
            AutoscaleResult::Range(range) => Some((range.min(), range.max())),
            AutoscaleResult::Empty => None,
        }
    }

    pub fn replace_paired_points(
        &mut self,
        candlesticks: Vec<CandlestickPoint>,
        histograms: Vec<HistogramPoint>,
    ) -> Result<(), ChartError> {
        if candlesticks.is_empty() && histograms.is_empty() && self.is_empty() {
            return Ok(());
        }
        self.model.replace_paired_points(
            CANDLESTICK_SERIES_ID,
            candlesticks,
            HISTOGRAM_SERIES_ID,
            histograms,
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn merge_paired_points(
        &mut self,
        candlesticks: Vec<CandlestickPoint>,
        histograms: Vec<HistogramPoint>,
    ) -> Result<(), ChartError> {
        if candlesticks.len() != histograms.len() {
            return Err(ChartError::MismatchedSeriesLengths {
                candlesticks: candlesticks.len(),
                histograms: histograms.len(),
            });
        }
        if candlesticks.is_empty() && self.is_empty() {
            return Ok(());
        }
        use std::collections::BTreeMap;

        if self.candlestick_points().len() != self.histogram_points().len() {
            return Err(ChartError::MismatchedSeriesLengths {
                candlesticks: self.candlestick_points().len(),
                histograms: self.histogram_points().len(),
            });
        }
        let mut merged = BTreeMap::new();
        for (candlestick, histogram) in self
            .candlestick_points()
            .iter()
            .copied()
            .zip(self.histogram_points().iter().copied())
        {
            merged.insert(candlestick.timestamp_ms(), (candlestick, histogram));
        }
        for (candlestick, histogram) in candlesticks.into_iter().zip(histograms) {
            merged.insert(candlestick.timestamp_ms(), (candlestick, histogram));
        }
        let (candlesticks, histograms): (Vec<_>, Vec<_>) = merged.into_values().unzip();
        self.replace_paired_points(candlesticks, histograms)
    }

    pub fn upsert_paired_points(
        &mut self,
        candlestick: CandlestickPoint,
        histogram: HistogramPoint,
    ) -> Result<(), ChartError> {
        self.model.upsert_paired_points(
            CANDLESTICK_SERIES_ID,
            candlestick,
            HISTOGRAM_SERIES_ID,
            histogram,
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn update_last_paired_points(
        &mut self,
        candlestick: CandlestickPoint,
        histogram: HistogramPoint,
    ) -> Result<(), ChartError> {
        self.model.update_last_paired_points(
            CANDLESTICK_SERIES_ID,
            candlestick,
            HISTOGRAM_SERIES_ID,
            histogram,
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn clear(&mut self) {
        if self.is_empty() {
            return;
        }
        self.model
            .replace_paired_points(
                CANDLESTICK_SERIES_ID,
                std::iter::empty(),
                HISTOGRAM_SERIES_ID,
                std::iter::empty(),
            )
            .expect("las series emparejadas deben permanecer válidas");
        self.data_revision = self.data_revision.wrapping_add(1);
    }

    pub fn center_on_time(&mut self, timestamp_ms: i64, screen_width: f64) -> bool {
        let Some(logical_index) = self
            .model
            .series()
            .time_scale()
            .time_to_logical(timestamp_ms)
        else {
            return false;
        };
        let last_logical_index = self.last_logical_index();
        self.model
            .center_on_logical(logical_index, last_logical_index, screen_width)
    }

    pub fn fit_time_range(
        &mut self,
        start_time_ms: i64,
        end_time_ms: i64,
        screen_width: f64,
    ) -> bool {
        let Some((first, last)) = self
            .model
            .series()
            .time_scale()
            .time_range_to_logical_range(start_time_ms, end_time_ms)
        else {
            return false;
        };
        let last_logical_index = self.last_logical_index();
        let Some(range) = LogicalRange::new(first, last) else {
            return false;
        };
        self.model
            .fit_logical_range(range, last_logical_index, screen_width)
    }

    pub fn visible_indices(&self, screen_width: f64) -> Option<std::ops::RangeInclusive<usize>> {
        self.model
            .horizontal_viewport()
            .visible_range(self.last_logical_index(), screen_width)?
            .visible_indices(self.len())
    }

    pub fn visible_time_range(&self, screen_width: f64) -> Option<(i64, i64)> {
        self.model
            .horizontal_viewport()
            .visible_range(self.last_logical_index(), screen_width)?
            .to_strict_time_range(self.model.series().time_scale())
    }

    pub fn viewport(&self) -> &Viewport {
        &self.viewport
    }
    pub fn viewport_mut(&mut self) -> &mut Viewport {
        &mut self.viewport
    }
    pub fn data_revision(&self) -> u64 {
        self.data_revision
    }
    pub fn last_logical_index(&self) -> Option<usize> {
        self.len().checked_sub(1)
    }
    pub fn len(&self) -> usize {
        self.candlestick_points().len()
    }
    pub fn is_empty(&self) -> bool {
        self.candlestick_points().is_empty()
    }
}

impl Default for ChartState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use apex_chart::histogram::HistogramPoint;
    use apex_chart::series::CandlestickPoint;
    use apex_chart::time_point::TimePoint;

    fn pair(timestamp_ms: i64, close: f64, volume: f64) -> (CandlestickPoint, HistogramPoint) {
        let time = TimePoint::new(timestamp_ms, timestamp_ms + 60_000, 60_000).unwrap();
        (
            CandlestickPoint::new(time, close, close + 2.0, close - 2.0, close + 1.0).unwrap(),
            HistogramPoint::new(time, volume).unwrap(),
        )
    }

    #[test]
    fn native_autoscale_mode_and_visible_indices_are_exposed_by_chart_state() {
        let mut chart = ChartState::new();
        assert_eq!(
            chart.candlestick_autoscale_mode(),
            CandlestickAutoscaleMode::HighLow
        );
        chart.set_candlestick_autoscale_mode(CandlestickAutoscaleMode::Close);
        assert_eq!(
            chart.model().candlestick_autoscale_mode(),
            CandlestickAutoscaleMode::Close
        );
        let (candles, volumes) = (0..10)
            .map(|index| pair(index * 60_000, 100.0 + index as f64, 20.0))
            .unzip();
        chart.replace_paired_points(candles, volumes).unwrap();
        assert_eq!(chart.visible_indices(800.0), Some(0..=9));
    }

    #[test]
    fn chart_state_owns_two_stable_typed_series() {
        let mut chart = ChartState::new();
        let candle_id = chart.candlestick_series_id();
        let histogram_id = chart.histogram_series_id();
        let (candle, volume) = pair(0, 100.0, 25.0);
        chart.upsert_paired_points(candle, volume).unwrap();
        chart.clear();
        assert_eq!(chart.candlestick_series_id(), candle_id);
        assert_eq!(chart.histogram_series_id(), histogram_id);
        assert!(chart.is_empty());
        assert!(chart.is_empty());
    }

    #[test]
    fn time_navigation_mutates_the_native_model_viewport() {
        let mut chart = ChartState::new();
        let (first, last) = (0..10)
            .map(|index| pair(index * 60_000, 100.0 + index as f64, 20.0))
            .unzip();
        chart.replace_paired_points(first, last).unwrap();

        assert!(chart.center_on_time(5 * 60_000, 800.0));
        let centered = chart
            .model()
            .horizontal_viewport()
            .coordinate_to_logical(400.0, chart.last_logical_index(), 800.0)
            .unwrap();
        assert!((centered - 5.0).abs() < 1e-10);

        assert!(chart.fit_time_range(2 * 60_000, 7 * 60_000, 800.0));
        let visible = chart.visible_time_range(800.0).unwrap();
        assert!(visible.0 <= 2 * 60_000);
        assert!(visible.1 >= 7 * 60_000);
    }

    #[test]
    fn mutable_model_access_changes_authoritative_viewport() {
        let mut chart = ChartState::new();
        assert!(
            chart
                .model_mut()
                .horizontal_viewport_mut()
                .set_bar_spacing(12.0)
        );
        assert_eq!(chart.model().horizontal_viewport().bar_spacing(), 12.0);
    }

    #[test]
    fn compatibility_interactions_start_from_and_commit_to_the_native_viewport() {
        let mut chart = ChartState::new();
        let (candles, volumes) = (0..20)
            .map(|index| pair(index * 60_000, 100.0 + index as f64, 20.0))
            .unzip();
        chart.replace_paired_points(candles, volumes).unwrap();

        assert!(chart.center_on_time(10 * 60_000, 800.0));
        let native_offset = chart.model().horizontal_viewport().right_offset();
        assert_ne!(native_offset, chart.viewport().right_offset());

        chart.apply_interaction(|viewport| {
            assert_eq!(viewport.right_offset(), native_offset);
            viewport.set_right_offset(native_offset + 2.0);
        });

        assert_eq!(
            chart.model().horizontal_viewport().right_offset(),
            native_offset + 2.0
        );
        assert_eq!(chart.viewport().right_offset(), native_offset + 2.0);
    }

    #[test]
    fn zoom_step_is_owned_by_chart_state_and_shared_with_compatibility_interactions() {
        let mut chart = ChartState::new();
        assert_eq!(chart.zoom_step(), 0.08);
        assert!(!chart.set_zoom_step(0.0));
        assert_eq!(chart.zoom_step(), 0.08);
        assert!(chart.set_zoom_step(0.16));
        chart.apply_interaction(|viewport| assert_eq!(viewport.zoom_step(), 0.16));
        chart.apply_interaction(|viewport| {
            assert!(viewport.set_zoom_step(0.12));
        });
        assert_eq!(chart.zoom_step(), 0.12);
    }

    #[test]
    fn compatibility_viewport_syncs_into_the_native_chart_model() {
        let mut chart = ChartState::new();
        chart.viewport_mut().set_zoom_x(0.75);
        chart.viewport_mut().set_zoom_y(1.5);
        chart.viewport_mut().set_offset_x(2.25);
        chart.viewport_mut().set_offset_y(0.2);
        chart.sync_viewport_to_model();

        assert_eq!(chart.model().horizontal_viewport().bar_spacing(), 15.0);
        assert_eq!(chart.model().horizontal_viewport().right_offset(), 2.25);
        assert_eq!(chart.model().vertical_viewport().zoom(), 1.5);
        assert_eq!(chart.model().vertical_viewport().offset(), 0.2);
    }

    #[test]
    fn visible_price_range_uses_the_crate_autoscale_contract() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let second = pair(60_000, 105.0, 30.0);
        chart
            .replace_paired_points(vec![first.0, second.0], vec![first.1, second.1])
            .unwrap();

        assert_eq!(
            chart.calculate_visible_price_range(0, 1, CandlestickAutoscaleMode::HighLow),
            Some((98.0, 107.0))
        );
        assert_eq!(
            chart.calculate_visible_price_range(0, 1, CandlestickAutoscaleMode::Close),
            Some((101.0, 106.0))
        );
        assert_eq!(
            chart.calculate_visible_price_range(2, 3, CandlestickAutoscaleMode::HighLow),
            None
        );
    }

    #[test]
    fn paired_realtime_updates_keep_series_and_shared_time_scale_aligned() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let second = pair(60_000, 101.0, 30.0);
        chart.upsert_paired_points(first.0, first.1).unwrap();
        chart.update_last_paired_points(second.0, second.1).unwrap();
        assert_eq!(chart.candlestick_points().len(), 2);
        assert_eq!(chart.histogram_points().len(), 2);
        assert_eq!(
            chart
                .candlestick_points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            vec![0, 60_000]
        );
        assert_eq!(
            chart.candlestick_points()[1].timestamp_ms(),
            chart.histogram_points()[1].timestamp_ms()
        );
    }

    #[test]
    fn historical_merge_sorts_and_replaces_both_series_at_matching_timestamps() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let latest = pair(120_000, 102.0, 40.0);
        let replacement = pair(120_000, 103.0, 45.0);
        chart.upsert_paired_points(first.0, first.1).unwrap();
        chart.upsert_paired_points(latest.0, latest.1).unwrap();
        let middle = pair(60_000, 101.0, 30.0);
        chart
            .merge_paired_points(vec![middle.0, replacement.0], vec![middle.1, replacement.1])
            .unwrap();
        assert_eq!(
            chart
                .candlestick_points()
                .iter()
                .map(|point| point.timestamp_ms())
                .collect::<Vec<_>>(),
            vec![0, 60_000, 120_000]
        );
        assert_eq!(chart.candlestick_points()[2].close(), 104.0);
        assert_eq!(chart.histogram_points()[2].value(), 45.0);
    }

    #[test]
    fn mismatched_historical_batches_are_rejected_without_mutating_chart() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        chart.upsert_paired_points(first.0, first.1).unwrap();
        let revision = chart.data_revision();
        let second = pair(60_000, 101.0, 30.0);
        assert!(matches!(
            chart.merge_paired_points(vec![second.0], Vec::new()),
            Err(ChartError::MismatchedSeriesLengths { .. })
        ));
        assert_eq!(chart.data_revision(), revision);
        assert_eq!(chart.len(), 1);
    }

    #[test]
    fn shared_time_scale_preserves_time_navigation_and_visible_ranges() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let middle = pair(60_000, 101.0, 30.0);
        let last = pair(3_600_000, 102.0, 40.0);
        chart
            .replace_paired_points(
                vec![first.0, middle.0, last.0],
                vec![first.1, middle.1, last.1],
            )
            .unwrap();

        assert!(chart.center_on_time(3_600_000, 500.0));
        assert!(
            (chart
                .model()
                .horizontal_viewport()
                .coordinate_to_logical(250.0, chart.last_logical_index(), 500.0)
                .unwrap()
                - 2.0)
                .abs()
                < 1e-10
        );
        assert!(chart.fit_time_range(0, 3_600_000, 500.0));
        assert_eq!(chart.visible_time_range(500.0), Some((0, 3_600_000)));
        assert_eq!(chart.visible_time_range(f64::NAN), None);
        assert!(!chart.center_on_time(-1, 500.0));
        assert!(!chart.fit_time_range(3_600_001, 4_000_000, 500.0));
    }

    #[test]
    fn visible_time_range_uses_strict_bar_bounds_for_fractional_viewport_edges() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let middle = pair(60_000, 101.0, 30.0);
        let last = pair(3_600_000, 102.0, 40.0);
        chart
            .replace_paired_points(
                vec![first.0, middle.0, last.0],
                vec![first.1, middle.1, last.1],
            )
            .unwrap();

        chart.viewport_mut().set_zoom_x(10.0);
        chart.viewport_mut().set_offset_x(-0.25);

        assert_eq!(chart.visible_time_range(500.0), Some((0, 3_600_000)));
        assert_eq!(chart.visible_time_range(f64::NAN), None);
    }

    #[test]
    fn mismatched_point_timestamps_do_not_partially_update_series() {
        let mut chart = ChartState::new();
        let first = pair(0, 100.0, 25.0);
        let second = pair(60_000, 101.0, 30.0);
        let revision = chart.data_revision();
        assert!(chart.upsert_paired_points(first.0, second.1).is_err());
        assert_eq!(chart.data_revision(), revision);
        assert!(chart.is_empty());
    }
}
