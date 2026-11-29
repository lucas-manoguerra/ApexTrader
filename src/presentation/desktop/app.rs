use crate::application::chart_adapter::adapt_market_candle;
use crate::application::commands::load_candles::{LoadCandles, LoadCandlesResult};
#[cfg(test)]
use crate::application::commands::load_historical_data::LoadHistoricalData;
use crate::application::session_cancellation::SessionCancellationFactory;
use crate::application::workers::{LatestRequestWorker, RealtimeConnectionState, RealtimeWorker};
use crate::chart::layout::ChartLayout;
use crate::domain::chart_state::ChartState;
#[cfg(test)]
use crate::domain::price::Price;
#[cfg(test)]
use crate::domain::price_range::PriceRange;
use crate::domain::transforms::ScreenPoint;
use crate::domain::viewport::{PriceScaleMode, PriceScaleType, Viewport};
use crate::market::candle::MarketCandle;
use crate::market::errors::MarketError;
use crate::market::gap_recovery::{HistoricalGap, detect_gap};
use crate::market::provider::{MarketDataProvider, RealtimeMarketDataProvider};
use crate::market::symbol::Symbol;
use crate::presentation::input::egui::{self as input_egui, InputHandler};
use crate::renderer::{
    ChartRenderer, ChartScene, InvalidationMask, InvalidationReason, create_renderer,
};
use eframe::egui;
#[cfg(test)]
use rust_decimal::Decimal;
#[cfg(test)]
use rust_decimal::prelude::FromPrimitive;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing;

const DEFAULT_INTERVAL_MS: i64 = 60_000;
const DEFAULT_HISTORY_CANDLES: i64 = 200;
const REALTIME_POLL_INTERVAL: Duration = Duration::from_millis(250);

pub(crate) type RealtimeProviderFactory = Arc<
    dyn Fn(MarketCandle) -> Result<Box<dyn RealtimeMarketDataProvider>, MarketError> + Send + Sync,
>;

#[derive(Debug, Clone, PartialEq)]
enum LoadState {
    Loaded { count: usize },

    Loading,
    Error(String),
}

struct HistoricalRequest {
    generation_id: u64,
    symbol: Symbol,
    from_ms: i64,
    to_ms: i64,
}

struct HistoricalResponse {
    generation_id: u64,
    symbol: Symbol,
    result: Result<LoadCandlesResult, MarketError>,
}

pub(crate) struct ApexTraderApp {
    chart: ChartState,
    renderer: Box<dyn ChartRenderer>,
    input_handler: InputHandler,
    load_state: LoadState,
    symbol_input: String,
    active_symbol: Symbol,
    price_tick_size: f64,
    prev_viewport: Option<Viewport>,
    prev_crosshair_pos: Option<ScreenPoint>,
    prev_data_revision: u64,
    fit_content_pending: bool,
    historical_worker: LatestRequestWorker<HistoricalRequest, HistoricalResponse>,
    pending_gap: Option<HistoricalGap>,
    generation_id: u64,
    realtime_provider_factory: RealtimeProviderFactory,
    cancellation_factory: SessionCancellationFactory,
    realtime_provider: Option<RealtimeWorker>,
    realtime_connection_state: Option<RealtimeConnectionState>,
    realtime_error: Option<String>,
    follow_latest: bool,
    follow_latest_pending: bool,
    prev_rect: Option<egui::Rect>,
}

impl eframe::App for ApexTraderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.advance_historical();
        if matches!(self.load_state, LoadState::Loading) {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        self.advance_realtime(ui.ctx());

        egui::CentralPanel::default().show(ui, |ui| {
            ui.heading("ApexTrader — Chart de Velas");
            ui.separator();

            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Renderer: {}", self.renderer.name()));
                ui.checkbox(&mut self.follow_latest, "Seguir última vela");
                let mut lock_visible_range = self
                    .chart
                    .viewport()
                    .lock_visible_time_range_on_resize();
                if ui
                    .checkbox(
                        &mut lock_visible_range,
                        "Mantener rango temporal al redimensionar",
                    )
                    .changed()
                {
                    self.chart
                        .viewport_mut()
                        .set_lock_visible_time_range_on_resize(lock_visible_range);
                }
            });

            egui::CollapsingHeader::new("Escala de precios")
                .default_open(true)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let mut auto_scale = self.chart.viewport().price_scale_auto();
                        if ui.checkbox(&mut auto_scale, "Auto escala de precios").changed() {
                            self.chart.viewport_mut().set_price_scale_auto(auto_scale);
                        }

                        let mut locked = self.chart.viewport().price_scale_locked();
                        if ui.checkbox(&mut locked, "Bloquear escala vertical").changed() {
                            self.chart.viewport_mut().set_price_scale_locked(locked);
                        }

                        let mut inverted = self.chart.viewport().price_scale_inverted();
                        if ui.checkbox(&mut inverted, "Invertir escala de precios").changed() {
                            self.chart.viewport_mut().set_price_scale_inverted(inverted);
                        }

                        let current_mode = self.chart.viewport().price_scale_mode();
                        let mut selected_mode = current_mode;
                        egui::ComboBox::from_id_salt("price-scale-auto-mode")
                            .selected_text(selected_mode.label())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut selected_mode,
                                    PriceScaleMode::HighLow,
                                    "Máximo/Mínimo (OHLC)",
                                );
                                ui.selectable_value(
                                    &mut selected_mode,
                                    PriceScaleMode::Close,
                                    "Solo cierres",
                                );
                            });
                        if selected_mode != current_mode {
                            self.chart
                                .viewport_mut()
                                .set_price_scale_mode(selected_mode);
                        }

                        let current_scale_type = self.chart.viewport().price_scale_type();
                        let mut selected_scale_type = current_scale_type;
                        let (logarithmic_supported, initial_percentage_base, latest_percentage_base) = {
                            let points = self.chart.candlestick_points();
                            (
                                points.iter().all(|point| point.low() > 0.0),
                                points
                                    .first()
                                    .map(|point| point.close())
                                    .filter(|price| price.is_finite() && *price > 0.0),
                                points
                                    .last()
                                    .map(|point| point.close())
                                    .filter(|price| price.is_finite() && *price > 0.0),
                            )
                        };

                        egui::ComboBox::from_id_salt("price-scale-type")
                            .selected_text(match selected_scale_type {
                                PriceScaleType::Linear => "Lineal",
                                PriceScaleType::Logarithmic => "Logarítmica",
                                PriceScaleType::Percentage => "Porcentual (%)",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut selected_scale_type,
                                    PriceScaleType::Linear,
                                    "Lineal",
                                );
                                ui.add_enabled_ui(logarithmic_supported, |ui| {
                                    ui.selectable_value(
                                        &mut selected_scale_type,
                                        PriceScaleType::Logarithmic,
                                        "Logarítmica",
                                    );
                                });
                                ui.add_enabled_ui(initial_percentage_base.is_some(), |ui| {
                                    ui.selectable_value(
                                        &mut selected_scale_type,
                                        PriceScaleType::Percentage,
                                        "Porcentual (%)",
                                    );
                                });
                            });
                        if selected_scale_type != current_scale_type {
                            let viewport = self.chart.viewport_mut();
                            if selected_scale_type == PriceScaleType::Percentage
                                && let Some(base) = initial_percentage_base
                            {
                                let _ = viewport.set_price_scale_percentage_base(base);
                            }
                            let _ = viewport.set_price_scale_type(selected_scale_type);
                        }

                        if selected_scale_type == PriceScaleType::Percentage {
                            let current_base = self.chart.viewport().price_scale_percentage_base();
                            ui.horizontal_wrapped(|ui| {
                                if let Some(base) = current_base {
                                    ui.label(format!("Base porcentual: {base}"));
                                }
                                if let Some(base) = initial_percentage_base
                                    && ui
                                        .small_button("Inicio")
                                        .on_hover_text("Usar el cierre de la primera vela cargada como base porcentual")
                                        .clicked()
                                {
                                    let _ = self
                                        .chart
                                        .viewport_mut()
                                        .set_price_scale_percentage_base(base);
                                }
                                if let Some(base) = latest_percentage_base
                                    && ui
                                        .small_button("Último cierre")
                                        .on_hover_text("Usar el cierre de la última vela cargada como base porcentual")
                                        .clicked()
                                {
                                    let _ = self
                                        .chart
                                        .viewport_mut()
                                        .set_price_scale_percentage_base(base);
                                }
                            });
                        }
                    });

                    ui.horizontal_wrapped(|ui| {
                        let (top_margin, bottom_margin) = self.chart.viewport().price_scale_margins();
                        let mut top_percent = top_margin * 100.0;
                        let mut bottom_percent = bottom_margin * 100.0;

                        ui.label("Margen superior:");
                        let top_changed = ui
                            .add(
                                egui::DragValue::new(&mut top_percent)
                                    .range(0.0..=45.0)
                                    .suffix("%"),
                            )
                            .changed();

                        ui.label("Inferior:");
                        let bottom_changed = ui
                            .add(
                                egui::DragValue::new(&mut bottom_percent)
                                    .range(0.0..=45.0)
                                    .suffix("%"),
                            )
                            .changed();

                        if ui.small_button("Restablecer 5%").clicked() {
                            self.chart.viewport_mut().reset_price_scale_margins();
                        } else if top_changed || bottom_changed {
                            let _ = self
                                .chart
                                .viewport_mut()
                                .set_price_scale_margins(top_percent / 100.0, bottom_percent / 100.0);
                        }
                    });

            });

            egui::CollapsingHeader::new("Interacción")
                .default_open(false)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.label("Paso de zoom:");
                        let viewport = self.chart.viewport_mut();
                        let mut zoom_step = viewport.zoom_step();
                        let changed = ui
                            .add(
                                egui::Slider::new(&mut zoom_step, 0.01..=0.50)
                                    .step_by(0.01)
                                    .fixed_decimals(2)
                                    .show_value(true),
                            )
                            .changed();
                        if ui.small_button("Restablecer 0.08").clicked() {
                            zoom_step = 0.08;
                        }
                        if changed || zoom_step != viewport.zoom_step() {
                            let _ = viewport.set_zoom_step(zoom_step);
                        }
                    });
                    ui.small("0.08 es el valor predeterminado. Un valor mayor aumenta la intensidad del zoom.");
                });

            ui.separator();

            ui.horizontal_wrapped(|ui| {
                ui.label("Símbolo:");
                let response = ui.text_edit_singleline(&mut self.symbol_input);
                let recargar = response.lost_focus()
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                    || ui.button("Recargar").clicked();
                if recargar {
                    match Symbol::from_str(&self.symbol_input) {
                        Ok(symbol) => {
                            self.active_symbol = symbol.clone();
                            self.generation_id = self.generation_id.wrapping_add(1);
                            self.price_tick_size = price_tick_size_for_symbol(&symbol);
                            let to_ms = latest_closed_candle_open_time(DEFAULT_INTERVAL_MS);
                            let from_ms = to_ms.saturating_sub(
                                (DEFAULT_HISTORY_CANDLES - 1) * DEFAULT_INTERVAL_MS,
                            );
                            self.chart.clear();
                            self.load_state = LoadState::Loading;
                            self.realtime_provider = None;
                            self.realtime_connection_state = None;
                            self.realtime_error = None;
                            self.pending_gap = None;
                            self.historical_worker.request(HistoricalRequest {
                                generation_id: self.generation_id,
                                symbol,
                                from_ms,
                                to_ms,
                            });
                            self.fit_content_pending = true;
                        }
                        Err(e) => {
                            self.generation_id = self.generation_id.wrapping_add(1);
                            self.historical_worker.cancel();
                            self.realtime_provider = None;
                            self.realtime_connection_state = None;
                            self.realtime_error = None;
                            self.pending_gap = None;
                            self.load_state = reject_invalid_symbol(&mut self.chart, e);
                        }
                    }
                }
            });

            ui.separator();

            let available = ui.available_rect_before_wrap();
            let footer_height = 58.0_f32.min(available.height() * 0.24);
            let chart_height = (available.height() - footer_height).max(96.0);
            let chart_rect = egui::Rect::from_min_size(
                available.min,
                egui::vec2(available.width(), chart_height.min(available.height())),
            );
            let response = ui.allocate_rect(chart_rect, egui::Sense::click_and_drag());
            let painter = ui.painter_at(chart_rect);
            let chart_layout =
                ChartLayout::compute(chart_rect.width() as f64, chart_rect.height() as f64);

            if !self.fit_content_pending && let Some(previous_rect) = self.prev_rect {
                    let previous_layout = ChartLayout::compute(
                        previous_rect.width() as f64,
                        previous_rect.height() as f64,
                    );
                    let last_logical_index = self.chart.last_logical_index();
                    self.chart.viewport_mut().resize_horizontal(
                        previous_layout.plot_width(),
                        chart_layout.plot_width(),
                        last_logical_index,
                    );
            }

            if self.fit_content_pending {
                let logical_count = self.chart.len();
                if logical_count > 0 {
                    self.chart
                        .viewport_mut()
                        .fit_content(logical_count, chart_layout.plot_width());
                    self.fit_content_pending = false;
                }
            } else if self.follow_latest_pending && self.follow_latest {
                let point_count = self.chart.len();
                if point_count > 1 && chart_layout.plot_width() > 0.0 {
                    let (was_at_right_edge, current_offset) = {
                        let viewport = self.chart.viewport();
                        let previous_last = (point_count - 2) as f64;
                        let last_x = viewport
                            .logical_to_screen(previous_last, point_count.checked_sub(1), chart_layout.plot_width());
                        (
                            last_x >= chart_layout.plot_width() * 0.8
                                && last_x <= chart_layout.plot_width() * 1.05,
                            viewport.right_offset(),
                        )
                    };
                    if was_at_right_edge {
                        self.chart
                            .viewport_mut()
                            .set_right_offset(current_offset + 1.0);
                    }
                }
            }
            self.follow_latest_pending = false;

            let pre_input_scale_range = {
                let pre_input_count = self.chart.len();
                let pre_input_visible = self
                    .chart
                    .viewport()
                    .visible_range(pre_input_count.checked_sub(1), chart_layout.plot_width());
                if pre_input_visible.is_empty() {
                    None
                } else {
                    let points = self.chart.candlestick_points();
                    let visible_points =
                        &points[pre_input_visible.first..=pre_input_visible.last];
                    visible_price_range(
                        visible_points,
                        self.chart.viewport().price_scale_mode(),
                    )
                }
            };
            if let Some((min_price, max_price)) = pre_input_scale_range {
                self.chart
                    .viewport_mut()
                    .update_auto_price_scale(min_price, max_price);
            }

            let interaction_rect = chart_rect;

            let crosshair_pos = {
                let chart = &mut self.chart;
                input_egui::handle_input(
                    &mut self.input_handler,
                    ui,
                    &response,
                    interaction_rect,
                    chart,                );                self.input_handler.crosshair_pos()
            };

            let data_revision = self.chart.data_revision();
            let drawing_width = chart_layout.plot_width();
            let drawing_height = chart_layout.plot_height();
            let logical_count = self.chart.len();
            let visible_before_scale_update = self
                .chart
                .viewport()
                .visible_range(logical_count.checked_sub(1), drawing_width);

            let auto_scale_range = if self.chart.viewport().price_scale_auto()
                && !visible_before_scale_update.is_empty()
            {
                let points = self.chart.candlestick_points();
                let visible_points = &points[visible_before_scale_update.first
                    ..=visible_before_scale_update.last];
                visible_price_range(
                    visible_points,
                    self.chart.viewport().price_scale_mode(),
                )
            } else {
                None
            };
            if let Some((min_price, max_price)) = auto_scale_range {
                self.chart
                    .viewport_mut()
                    .update_auto_price_scale(min_price, max_price);
            }

            let viewport = self.chart.viewport();
            let points = self.chart.candlestick_points();
            let histogram_points = self.chart.histogram_points();
            let visible = viewport.visible_range(logical_count.checked_sub(1), drawing_width);

            let mask =
                self.calculate_invalidation_mask(viewport, crosshair_pos, data_revision, chart_rect);

            let max_volume = if visible.is_empty() {
                0.0
            } else {
                let visible_points = &histogram_points[visible.first..=visible.last];
                visible_points
                    .iter()
                    .map(|point| point.value())
                    .fold(0.0_f64, f64::max)
            };
            let (price_range, center_price) = if visible.is_empty() {
                (0.0, 0.0)
            } else {
                viewport.price_scale_reference()
            };

            let scene = ChartScene {
                candlestick_points: points,
                histogram_points,
                viewport: *viewport,
                price_range,
                center_price,
                price_tick_size: self.price_tick_size,
                max_volume,
                candle_count: logical_count,
                screen_width: drawing_width,
                screen_height: drawing_height,
                crosshair_pos,
                invalidation_mask: mask,
            };

            if let Err(e) = self.renderer.draw(&painter, chart_rect, &scene) {
                tracing::error!("Error renderizando chart: {}", e);
                ui.colored_label(egui::Color32::RED, format!("Error: {}", e));
            }

            self.prev_viewport = Some(*viewport);
            self.prev_crosshair_pos = crosshair_pos;
            self.prev_data_revision = data_revision;
            self.prev_rect = Some(chart_rect);

            ui.horizontal_wrapped(|ui| {
                ui.small(format!(
                    "Zoom X: {:.2}x | Zoom Y: {:.2}x | Offset: ({:.2}, {:.2})",
                    viewport.zoom_x(),
                    viewport.zoom_y(),
                    viewport.right_offset(),
                    viewport.offset_y()
                ));
                ui.separator();
                ui.small(format!(
                    "Carga: {:?} | Realtime: {} | Puntos: {}",
                    self.load_state,
                    self.realtime_connection_state
                        .map(RealtimeConnectionState::label)
                        .unwrap_or("inactivo"),
                    points.len()
                ));
                if let Some(error) = &self.realtime_error {
                    ui.colored_label(egui::Color32::RED, format!("Realtime: {error}"));
                }
            });
            ui.small(
                "Rueda vertical: zoom temporal | Rueda horizontal: desplazar tiempo | Arrastrar: mover | Arrastrar escala derecha/inferior: ajustar | Doble clic en escala: restablecer",
            );
        });
    }
}

fn is_current_historical_response(
    response_generation_id: u64,
    response_symbol: &Symbol,
    current_generation_id: u64,
    current_symbol: &Symbol,
) -> bool {
    response_generation_id == current_generation_id && response_symbol == current_symbol
}

fn is_current_realtime_session(response_session_id: u64, current_session_id: u64) -> bool {
    response_session_id == current_session_id
}

impl ApexTraderApp {
    fn advance_historical(&mut self) {
        for response in self.historical_worker.drain() {
            if !is_current_historical_response(
                response.generation_id,
                &response.symbol,
                self.generation_id,
                &self.active_symbol,
            ) {
                continue;
            }

            match response.result {
                Ok(result) => {
                    if !result.is_clean() {
                        tracing::warn!(
                            "Ingestión con {} rechazado(s) de {} punto(s) recibido(s) para {}",
                            result.rejected.len(),
                            result.total_received(),
                            result.symbol
                        );
                        for rejection in &result.rejected {
                            tracing::warn!(
                                "  índice {} ({} ms): {}",
                                rejection.index,
                                rejection.open_time_ms,
                                rejection.reason
                            );
                        }
                    }

                    let initial_load = self.chart.is_empty();
                    if initial_load {
                        self.chart.clear();
                    }
                    let add_result = self.chart.merge_paired_points(
                        result.candlesticks.clone(),
                        result.histograms.clone(),
                    );
                    self.pending_gap = None;
                    match add_result {
                        Ok(()) => {
                            refresh_price_scale_type_for_data(&mut self.chart);
                            self.load_state = LoadState::Loaded {
                                count: self.chart.len(),
                            };
                            if initial_load {
                                self.realtime_provider = create_realtime_worker(
                                    &self.chart,
                                    response.symbol,
                                    response.generation_id,
                                    &self.realtime_provider_factory,
                                    &self.cancellation_factory,
                                );
                                self.fit_content_pending = true;
                            }
                        }
                        Err(error) => {
                            if initial_load {
                                self.chart.clear();
                                self.realtime_provider = None;
                                self.load_state = LoadState::Error(error.to_string());
                            } else {
                                self.realtime_error =
                                    Some(format!("No se pudo reconciliar histórico: {error}"));
                            }
                        }
                    }
                }
                Err(error) => {
                    self.pending_gap = None;
                    if self.chart.is_empty() {
                        self.realtime_provider = None;
                        self.load_state = LoadState::Error(error.to_string());
                    } else {
                        self.realtime_error =
                            Some(format!("Falló la recuperación histórica: {error}"));
                    }
                    tracing::error!("No se pudieron cargar datos de mercado: {error}");
                }
            }
        }
    }

    fn advance_realtime(&mut self, ctx: &egui::Context) {
        if let Some(provider) = self.realtime_provider.as_ref() {
            let batch = provider.drain();
            if !is_current_realtime_session(batch.session_id, self.generation_id) {
                return;
            }
            if let Some(status) = batch.statuses.last().copied() {
                self.realtime_connection_state = Some(status);
            }
            if let Some(error) = batch.latest_error {
                self.realtime_error = Some(error.to_string());
                tracing::error!("Error en proveedor realtime: {error}");
            }
            if !batch.updates.is_empty() {
                self.realtime_error = None;
            }
            for update in batch.updates {
                if let Err(error) = update.validate_symbol(&self.active_symbol) {
                    tracing::error!("Se descartó una actualización realtime: {error}");
                    continue;
                }
                if self.pending_gap.is_none()
                    && let Some(last_point) = self.chart.candlestick_points().last()
                    && let Some(gap) = detect_gap(
                        last_point.timestamp_ms(),
                        update.candle.open_time_ms,
                        DEFAULT_INTERVAL_MS,
                    )
                    && self.historical_worker.request(HistoricalRequest {
                        generation_id: self.generation_id,
                        symbol: self.active_symbol.clone(),
                        from_ms: gap.from_ms,
                        to_ms: gap.to_ms,
                    })
                {
                    tracing::warn!(
                        "Detectado gap histórico para {}: {}..={} ms",
                        self.active_symbol,
                        gap.from_ms,
                        gap.to_ms
                    );
                    self.pending_gap = Some(gap);
                }
                let candle_closed = update.is_closed;
                match adapt_market_candle(&update.candle) {
                    Ok(points) => {
                        let previous_count = self.chart.len();
                        if let Err(error) = self
                            .chart
                            .update_last_paired_points(points.candlestick, points.histogram)
                        {
                            tracing::error!(
                                "No se pudo aplicar la actualización realtime: {error}"
                            );
                        } else {
                            self.follow_latest_pending |= self.chart.len() > previous_count;
                            if candle_closed {
                                tracing::debug!(
                                    "Realtime cerró vela {} en {} ms",
                                    update.candle.symbol,
                                    update.candle.open_time_ms
                                );
                            }
                        }
                    }
                    Err(error) => tracing::error!("Actualización realtime inválida: {error}"),
                }
            }
            ctx.request_repaint_after(REALTIME_POLL_INTERVAL);
        }
    }

    fn calculate_invalidation_mask(
        &self,
        viewport: &Viewport,
        crosshair_pos: Option<ScreenPoint>,
        data_revision: u64,
        rect: egui::Rect,
    ) -> InvalidationMask {
        if self.prev_viewport.is_none() {
            return InvalidationMask {
                level: InvalidationReason::Full,
            };
        }

        let mut mask = InvalidationMask::none();

        if let Some(prev_rect) = self.prev_rect
            && prev_rect != rect
        {
            mask = mask.merge(InvalidationMask {
                level: InvalidationReason::ScaleLayout,
            });
        }

        if let Some(prev_vp) = self.prev_viewport
            && *viewport != prev_vp
        {
            mask = mask.merge(InvalidationMask {
                level: InvalidationReason::ScaleLayout,
            });
        }

        if data_revision != self.prev_data_revision {
            mask = mask.merge(InvalidationMask {
                level: InvalidationReason::SeriesData,
            });
        }

        if crosshair_pos != self.prev_crosshair_pos && mask.level == InvalidationReason::None {
            mask = InvalidationMask {
                level: InvalidationReason::CursorOnly,
            };
        }

        mask
    }
}

impl ApexTraderApp {
    pub(crate) fn new(
        cc: &eframe::CreationContext<'_>,
        market_data_provider: Box<dyn MarketDataProvider>,
        realtime_provider_factory: RealtimeProviderFactory,
        cancellation_factory: SessionCancellationFactory,
    ) -> Self {
        super::fonts::configure(&cc.egui_ctx);

        let chart = ChartState::new();

        let symbol = Symbol::from_str("BTC/USDT").expect("símbolo válido");
        let price_tick_size = price_tick_size_for_symbol(&symbol);
        let to_ms = latest_closed_candle_open_time(DEFAULT_INTERVAL_MS);
        let from_ms = to_ms.saturating_sub((DEFAULT_HISTORY_CANDLES - 1) * DEFAULT_INTERVAL_MS);

        let market_data_provider: Arc<dyn MarketDataProvider> = Arc::from(market_data_provider);
        let worker_provider = Arc::clone(&market_data_provider);
        let historical_worker = LatestRequestWorker::spawn_with_cancellation_factory(
            Arc::clone(&cancellation_factory),
            move |request: HistoricalRequest, cancellation| {
                let result = LoadCandles::execute_cancellable(
                    worker_provider.as_ref(),
                    request.symbol.clone(),
                    request.from_ms,
                    request.to_ms,
                    &cancellation,
                );
                HistoricalResponse {
                    generation_id: request.generation_id,
                    symbol: request.symbol,
                    result,
                }
            },
        );
        let active_symbol = symbol.clone();
        let generation_id = 1;
        historical_worker.request(HistoricalRequest {
            generation_id,
            symbol,
            from_ms,
            to_ms,
        });
        let load_state = LoadState::Loading;
        let realtime_provider: Option<RealtimeWorker> = None;

        let renderer = create_renderer(
            cc.wgpu_render_state
                .as_ref()
                .map(|state| state.target_format),
        );
        let data_revision = chart.data_revision();

        Self {
            chart,
            renderer,
            input_handler: InputHandler::new(),
            load_state,
            symbol_input: "BTC/USDT".to_string(),
            active_symbol,
            price_tick_size,
            prev_viewport: None,
            prev_crosshair_pos: None,
            prev_data_revision: data_revision,
            fit_content_pending: true,
            historical_worker,
            pending_gap: None,
            generation_id,
            realtime_provider_factory,
            cancellation_factory,
            realtime_provider,
            realtime_connection_state: None,
            realtime_error: None,
            follow_latest: true,
            follow_latest_pending: false,
            prev_rect: None,
        }
    }
}

fn price_tick_size_for_symbol(symbol: &Symbol) -> f64 {
    let base = symbol.base().to_ascii_uppercase();
    let quote = symbol.quote().to_ascii_uppercase();

    if matches!(base.as_str(), "ES" | "MES" | "NQ" | "MNQ") {
        return 0.25;
    }

    const FX_CURRENCIES: [&str; 8] = ["USD", "EUR", "GBP", "JPY", "CHF", "CAD", "AUD", "NZD"];
    if FX_CURRENCIES.contains(&base.as_str()) && FX_CURRENCIES.contains(&quote.as_str()) {
        return if quote == "JPY" { 0.001 } else { 0.00001 };
    }

    0.01
}

fn latest_closed_candle_open_time(interval_ms: i64) -> i64 {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64;
    let current_open = now_ms.div_euclid(interval_ms) * interval_ms;
    current_open.saturating_sub(interval_ms)
}

fn create_realtime_worker(
    chart: &ChartState,
    symbol: Symbol,
    session_id: u64,
    factory: &RealtimeProviderFactory,
    cancellation_factory: &SessionCancellationFactory,
) -> Option<RealtimeWorker> {
    let last_point = chart.candlestick_points().last()?;
    let last_volume = chart.histogram_points().last()?.value();
    let close_time_ms = last_point
        .timestamp_ms()
        .checked_add(last_point.time().interval_ms())?;
    let last_candle = MarketCandle {
        symbol,
        open_time_ms: last_point.timestamp_ms(),
        open: last_point.open(),
        high: last_point.high(),
        low: last_point.low(),
        close: last_point.close(),
        volume: last_volume,
        close_time_ms,
    };
    let factory = Arc::clone(factory);
    Some(RealtimeWorker::spawn_with_session_cancellation_factory(
        session_id,
        move || factory(last_candle.clone()),
        REALTIME_POLL_INTERVAL,
        64,
        Arc::clone(cancellation_factory),
    ))
}
#[cfg(test)]
fn load_symbol_into_chart(
    chart: &mut ChartState,
    provider: &dyn MarketDataProvider,
    symbol: Symbol,
    from_ms: i64,
    to_ms: i64,
) -> LoadState {
    match LoadHistoricalData::execute(chart, provider, symbol.clone(), from_ms, to_ms) {
        Ok(result) => {
            if !result.is_clean() {
                tracing::warn!(
                    "Ingestión con {} rechazado(s) de {} punto(s) recibido(s) para {}",
                    result.rejected.len(),
                    result.total_received(),
                    result.symbol
                );
                for r in &result.rejected {
                    tracing::warn!("  índice {} ({} ms): {}", r.index, r.open_time_ms, r.reason);
                }
            }

            refresh_price_scale_type_for_data(chart);
            tracing::info!(
                "ChartState inicializado con {} puntos de datos del mercado ({})",
                chart.len(),
                result.symbol
            );

            if let Some(range) = price_range_from_data_points(chart) {
                let point_count = chart.len();
                let screen_width = 1920.0;
                let screen_height = 1080.0;
                chart
                    .viewport_mut()
                    .auto_scale(range, point_count, screen_width, screen_height);
            }

            LoadState::Loaded { count: chart.len() }
        }
        Err(e) => {
            tracing::error!("No se pudieron cargar datos de mercado: {e}");
            tracing::warn!(
                "ChartState vaciado: no se publicarán datos sintéticos tras un fallo de carga"
            );
            LoadState::Error(e.to_string())
        }
    }
}

fn reject_invalid_symbol(chart: &mut ChartState, error: MarketError) -> LoadState {
    chart.clear();
    LoadState::Error(format!("Símbolo inválido: {error}"))
}

fn refresh_price_scale_type_for_data(chart: &mut ChartState) {
    let points = chart.candlestick_points();
    let first_close = points.first().map(|point| point.close());
    let logarithmic_supported = points.iter().all(|point| point.low() > 0.0);
    let scale_type = chart.viewport().price_scale_type();

    if scale_type == PriceScaleType::Percentage {
        if let Some(base) = first_close.filter(|price| price.is_finite() && *price > 0.0) {
            let _ = chart.viewport_mut().set_price_scale_percentage_base(base);
        } else {
            let _ = chart
                .viewport_mut()
                .set_price_scale_type(PriceScaleType::Linear);
        }
    } else if scale_type == PriceScaleType::Logarithmic && !logarithmic_supported {
        let _ = chart
            .viewport_mut()
            .set_price_scale_type(PriceScaleType::Linear);
    }
}

fn visible_price_range(
    points: &[apex_chart::series::CandlestickPoint],
    mode: PriceScaleMode,
) -> Option<(f64, f64)> {
    let mut range: Option<(f64, f64)> = None;

    for point in points {
        let (point_min, point_max) = match mode {
            PriceScaleMode::HighLow => (point.low(), point.high()),
            PriceScaleMode::Close => (point.close(), point.close()),
        };
        if !point_min.is_finite() || !point_max.is_finite() {
            continue;
        }

        range = Some(match range {
            Some((min_price, max_price)) => (min_price.min(point_min), max_price.max(point_max)),
            None => (point_min, point_max),
        });
    }

    range
}

#[cfg(test)]
fn price_range_from_data_points(chart: &ChartState) -> Option<PriceRange> {
    let points = chart.candlestick_points();
    if points.is_empty() {
        return None;
    }

    let mut min_price = f64::INFINITY;
    let mut max_price = f64::NEG_INFINITY;

    for p in points {
        min_price = min_price.min(p.low());
        max_price = max_price.max(p.high());
    }

    let min = Price::new(Decimal::from_f64(min_price).expect("precio mínimo convertible"))
        .expect("precio mínimo válido");
    let max = Price::new(Decimal::from_f64(max_price).expect("precio máximo convertible"))
        .expect("precio máximo válido");

    PriceRange::new(min, max).ok()
}

#[cfg(test)]
mod price_tick_tests {
    use super::*;

    #[test]
    fn price_tick_size_uses_known_mock_instrument_conventions() {
        assert_eq!(
            price_tick_size_for_symbol(&Symbol::from_str("BTC/USDT").unwrap()),
            0.01
        );
        assert_eq!(
            price_tick_size_for_symbol(&Symbol::from_str("MNQ/USD").unwrap()),
            0.25
        );
        assert_eq!(
            price_tick_size_for_symbol(&Symbol::from_str("EUR/USD").unwrap()),
            0.00001
        );
        assert_eq!(
            price_tick_size_for_symbol(&Symbol::from_str("USD/JPY").unwrap()),
            0.001
        );
    }
}

#[cfg(test)]
mod price_scale_mode_tests {
    use super::*;
    use crate::domain::chart::time_point::TimePoint;
    use apex_chart::series::CandlestickPoint;

    fn sample_points() -> Vec<CandlestickPoint> {
        let first_time = TimePoint::new(0, 60_000, 60_000).expect("intervalo válido");
        let second_time = TimePoint::new(60_000, 120_000, 60_000).expect("intervalo válido");
        vec![
            CandlestickPoint::new(first_time, 100.0, 120.0, 80.0, 110.0).unwrap(),
            CandlestickPoint::new(second_time, 112.0, 130.0, 90.0, 105.0).unwrap(),
        ]
    }

    #[test]
    fn high_low_auto_scale_includes_visible_wicks() {
        let points = sample_points();

        assert_eq!(
            visible_price_range(&points, PriceScaleMode::HighLow),
            Some((80.0, 130.0))
        );
    }

    #[test]
    fn close_auto_scale_ignores_wicks_outside_visible_closes() {
        let points = sample_points();

        assert_eq!(
            visible_price_range(&points, PriceScaleMode::Close),
            Some((105.0, 110.0))
        );
    }

    #[test]
    fn auto_scale_range_is_empty_without_valid_points() {
        assert_eq!(visible_price_range(&[], PriceScaleMode::HighLow), None);
    }
}

#[cfg(test)]
mod load_failure_tests {
    use super::*;
    use crate::market::errors::MarketError;

    struct FailingMarketDataProvider;

    impl MarketDataProvider for FailingMarketDataProvider {
        fn name(&self) -> &str {
            "failing-provider"
        }

        fn fetch_candles(
            &self,
            _symbol: Symbol,
            _from_ms: i64,
            _to_ms: i64,
        ) -> Result<Vec<MarketCandle>, MarketError> {
            Err(MarketError::Network("provider unavailable".to_string()))
        }
    }

    #[test]
    fn invalid_symbol_clears_the_previous_market_series() {
        let mut chart = ChartState::new();
        let candle = MarketCandle {
            symbol: Symbol::from_str("BTC/USDT").unwrap(),
            open_time_ms: 0,
            close_time_ms: 60_000,
            open: 100.0,
            high: 105.0,
            low: 99.0,
            close: 103.0,
            volume: 1_000.0,
        };
        let points = adapt_market_candle(&candle).unwrap();
        chart
            .upsert_paired_points(points.candlestick, points.histogram)
            .unwrap();

        let error = Symbol::from_str("BTCUSDT").expect_err("símbolo inválido");
        let state = reject_invalid_symbol(&mut chart, error);

        assert!(
            matches!(state, LoadState::Error(message) if message.starts_with("Símbolo inválido:"))
        );
        assert!(chart.is_empty());
    }

    #[test]
    fn failed_market_load_does_not_publish_synthetic_data() {
        let mut chart = ChartState::new();
        let symbol = Symbol::from_str("BTC/USDT").expect("símbolo válido");

        let state =
            load_symbol_into_chart(&mut chart, &FailingMarketDataProvider, symbol, 0, 60_000);

        assert!(matches!(state, LoadState::Error(_)));
        assert!(chart.is_empty());
    }
}

#[cfg(test)]
mod historical_response_tests {
    use super::*;

    #[test]
    fn historical_response_is_accepted_only_for_current_generation_and_symbol() {
        let btc = Symbol::from_str("BTC/USDT").expect("valid symbol");
        let eth = Symbol::from_str("ETH/USDT").expect("valid symbol");

        assert!(is_current_historical_response(7, &btc, 7, &btc));
        assert!(!is_current_historical_response(6, &btc, 7, &btc));
        assert!(!is_current_historical_response(7, &btc, 7, &eth));
    }

    #[test]
    fn realtime_session_identity_rejects_events_from_previous_session_even_for_same_symbol() {
        let btc = Symbol::from_str("BTC/USDT").expect("valid symbol");
        assert_eq!(btc, Symbol::from_str("BTC/USDT").expect("valid symbol"));
        assert!(is_current_realtime_session(12, 12));
        assert!(!is_current_realtime_session(11, 12));
    }
}
