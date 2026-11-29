use crate::domain::candle::Candle;
use apex_chart::chart_model::ChartModelError;
use apex_chart::series_collection::SeriesCollectionError;

#[derive(Debug, thiserror::Error)]
pub enum ChartError {
    #[error("El rango de precios es inválido: mínimo {min} > máximo {max}")]
    InvalidPriceRange { min: f64, max: f64 },

    #[error("La vela tiene precios no finitos: {candle:?}")]
    NonFiniteCandle { candle: Candle },

    #[error("No hay velas disponibles para renderizar")]
    NoCandlesAvailable,

    #[error("Índice de vela fuera de rango: {index} >= {len}")]
    CandleIndexOutOfRange { index: usize, len: usize },

    #[error("Las series OHLC y volumen tienen longitudes distintas: {candlesticks} y {histograms}")]
    MismatchedSeriesLengths {
        candlesticks: usize,
        histograms: usize,
    },

    #[error("Error de colección de series: {0:?}")]
    SeriesCollection(SeriesCollectionError),

    #[error("Error del modelo del gráfico: {0:?}")]
    ChartModel(ChartModelError),
}

impl From<SeriesCollectionError> for ChartError {
    fn from(error: SeriesCollectionError) -> Self {
        Self::SeriesCollection(error)
    }
}

impl From<ChartModelError> for ChartError {
    fn from(error: ChartModelError) -> Self {
        Self::ChartModel(error)
    }
}
