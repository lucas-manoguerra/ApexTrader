use apex_chart::histogram::{HistogramPoint, HistogramSeries};
use apex_chart::series::{CandlestickPoint, CandlestickSeries, SeriesId};
use apex_chart::series_collection::SeriesCollection;
use apex_chart::time_scale::TimeScale;
use crate::domain::viewport::Viewport;
use crate::errors::ChartError;

const CANDLESTICK_SERIES_ID: SeriesId = SeriesId::new(1);
const HISTOGRAM_SERIES_ID: SeriesId = SeriesId::new(2);

pub struct ChartState {
    series: SeriesCollection,
    viewport: Viewport,
    data_revision: u64,
}

impl ChartState {
    pub fn new() -> Self {
        let mut series = SeriesCollection::new();
        series.add_series(CandlestickSeries::new(CANDLESTICK_SERIES_ID)).expect("identidad de serie OHLC única");
        series.add_histogram_series(HistogramSeries::new(HISTOGRAM_SERIES_ID)).expect("identidad de serie de volumen única");
        Self { series, viewport: Viewport::new(), data_revision: 0 }
    }

    fn register_series(&mut self) -> Result<(), ChartError> {
        self.series.add_series(CandlestickSeries::new(CANDLESTICK_SERIES_ID))?;
        self.series.add_histogram_series(HistogramSeries::new(HISTOGRAM_SERIES_ID))?;
        Ok(())
    }

    pub fn candlestick_series_id(&self) -> SeriesId { CANDLESTICK_SERIES_ID }
    pub fn histogram_series_id(&self) -> SeriesId { HISTOGRAM_SERIES_ID }

    pub fn candlestick_points(&self) -> &[CandlestickPoint] {
        match self.series.series(CANDLESTICK_SERIES_ID) {
            Some(apex_chart::series_collection::ChartSeriesRef::Candlestick(series)) => series.points(),
            _ => &[],
        }
    }

    pub fn histogram_points(&self) -> &[HistogramPoint] {
        match self.series.series(HISTOGRAM_SERIES_ID) {
            Some(apex_chart::series_collection::ChartSeriesRef::Histogram(series)) => series.points(),
            _ => &[],
        }
    }

    pub fn replace_paired_points(
        &mut self,
        candlesticks: Vec<CandlestickPoint>,
        histograms: Vec<HistogramPoint>,
    ) -> Result<(), ChartError> {
        self.series.replace_paired_points(
            CANDLESTICK_SERIES_ID, candlesticks, HISTOGRAM_SERIES_ID, histograms
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn merge_paired_points(
        &mut self,
        candlesticks: Vec<CandlestickPoint>,
        histograms: Vec<HistogramPoint>,
    ) -> Result<(), ChartError> {
        use std::collections::BTreeMap;

        let mut merged = BTreeMap::new();
        for (candlestick, histogram) in self.candlestick_points().iter().copied().zip(self.histogram_points().iter().copied()) {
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
        self.series.upsert_paired_points(
            CANDLESTICK_SERIES_ID, candlestick, HISTOGRAM_SERIES_ID, histogram
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn update_last_paired_points(
        &mut self,
        candlestick: CandlestickPoint,
        histogram: HistogramPoint,
    ) -> Result<(), ChartError> {
        self.series.update_last_paired_points(
            CANDLESTICK_SERIES_ID, candlestick, HISTOGRAM_SERIES_ID, histogram
        )?;
        self.data_revision = self.data_revision.wrapping_add(1);
        Ok(())
    }

    pub fn clear(&mut self) {
        if self.is_empty() { return; }
        self.series.clear();
        self.register_series().expect("las identidades estables de series deben permanecer únicas");
        self.data_revision = self.data_revision.wrapping_add(1);
    }

    pub fn series_collection(&self) -> &SeriesCollection { &self.series }
    pub fn time_scale(&self) -> &TimeScale { self.series.time_scale() }

    pub fn center_on_time(&mut self, timestamp_ms: i64) -> bool {
        let Some(logical_index) = self.time_scale().time_to_logical(timestamp_ms) else { return false; };
        self.viewport.center_on_logical(logical_index)
    }

    pub fn fit_time_range(&mut self, start_time_ms: i64, end_time_ms: i64, screen_width: f64) -> bool {
        let Some((first, last)) = self.time_scale().time_range_to_logical_range(start_time_ms, end_time_ms) else { return false; };
        self.viewport.fit_logical_range(first, last, screen_width)
    }

    pub fn visible_time_range(&self, screen_width: f64) -> Option<(i64, i64)> {
        if !screen_width.is_finite() || screen_width <= 0.0 { return None; }
        let visible = self.viewport.visible_range(self.time_scale().len(), screen_width);
        if visible.is_empty() { return None; }
        self.time_scale().logical_range_to_time_range(visible.first as f64, visible.last as f64)
    }

    pub fn viewport(&self) -> &Viewport { &self.viewport }
    pub fn viewport_mut(&mut self) -> &mut Viewport { &mut self.viewport }
    pub fn data_revision(&self) -> u64 { self.data_revision }
    pub fn len(&self) -> usize { self.candlestick_points().len() }
    pub fn is_empty(&self) -> bool { self.candlestick_points().is_empty() }
}

impl Default for ChartState {
    fn default() -> Self { Self::new() }
}
