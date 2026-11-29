use crate::domain::price::Price;
use crate::domain::price_range::PriceRange;
use crate::domain::transforms;
use apex_chart::horizontal_viewport::{DEFAULT_BAR_SPACING, HorizontalViewport};
use apex_chart::time_scale::TimeScale;
use apex_chart::logical_range::LogicalRange;
use rust_decimal::Decimal;
use rust_decimal::prelude::{FromPrimitive, ToPrimitive};

const HORIZONTAL_PAN_MARGIN_RATIO: f64 = 0.05;

const DEFAULT_PRICE_SCALE_MARGIN: f64 = 0.05;

const MAX_PRICE_SCALE_MARGIN: f64 = 0.45;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PriceScaleMode {
    #[default]
    HighLow,

    Close,
}

impl PriceScaleMode {
    pub const fn label(self) -> &'static str {
        match self {
            Self::HighLow => "Máximo/Mínimo (OHLC)",
            Self::Close => "Solo cierres",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PriceScaleType {
    #[default]
    Linear,

    Logarithmic,

    Percentage,
}

impl PriceScaleType {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Linear => "Lineal",
            Self::Logarithmic => "Logarítmica",
            Self::Percentage => "Porcentual (%)",
        }
    }

    pub fn to_scale_value(self, price: f64, percentage_base: Option<f64>) -> Option<f64> {
        if !price.is_finite() {
            return None;
        }

        let value = match self {
            Self::Linear => price,
            Self::Logarithmic if price > 0.0 => price.ln(),
            Self::Logarithmic => return None,
            Self::Percentage => {
                let base = percentage_base.filter(|base| base.is_finite() && *base > 0.0)?;
                (price / base - 1.0) * 100.0
            }
        };
        value.is_finite().then_some(value)
    }

    pub fn from_scale_value(self, value: f64, percentage_base: Option<f64>) -> Option<f64> {
        if !value.is_finite() {
            return None;
        }

        let price = match self {
            Self::Linear => value,
            Self::Logarithmic => value.exp(),
            Self::Percentage => {
                let base = percentage_base.filter(|base| base.is_finite() && *base > 0.0)?;
                base * (1.0 + value / 100.0)
            }
        };
        (price.is_finite() && (self != Self::Logarithmic || price > 0.0)).then_some(price)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    horizontal: HorizontalViewport,
    zoom_y: f64,
    offset_y: f64,
    zoom_step: f64,
    min_zoom: f64,
    max_zoom: f64,
    price_scale_range: f64,
    price_scale_center: f64,
    price_scale_auto: bool,
    price_scale_mode: PriceScaleMode,
    price_scale_type: PriceScaleType,
    price_scale_percentage_base: Option<f64>,
    price_scale_top_margin: f64,
    price_scale_bottom_margin: f64,
    price_scale_locked: bool,
    price_scale_inverted: bool,
}

impl Viewport {
    pub fn new() -> Self {
        Self {
            horizontal: HorizontalViewport::new(),
            zoom_y: 1.0,
            offset_y: 0.0,
            zoom_step: 0.08,
            min_zoom: 0.1,
            max_zoom: 10.0,
            price_scale_range: 1.0,
            price_scale_center: 0.0,
            price_scale_auto: true,
            price_scale_mode: PriceScaleMode::HighLow,
            price_scale_type: PriceScaleType::Linear,
            price_scale_percentage_base: None,
            price_scale_top_margin: DEFAULT_PRICE_SCALE_MARGIN,
            price_scale_bottom_margin: DEFAULT_PRICE_SCALE_MARGIN,
            price_scale_locked: false,
            price_scale_inverted: false,
        }
    }

    pub fn zoom_x(&self) -> f64 {
        self.horizontal.bar_spacing() / DEFAULT_BAR_SPACING
    }

    pub fn zoom_y(&self) -> f64 {
        self.zoom_y
    }

    pub fn price_scale_auto(&self) -> bool {
        self.price_scale_auto
    }

    pub fn price_scale_mode(&self) -> PriceScaleMode {
        self.price_scale_mode
    }

    pub fn set_price_scale_mode(&mut self, mode: PriceScaleMode) {
        self.price_scale_mode = mode;
    }

    pub fn price_scale_type(&self) -> PriceScaleType {
        self.price_scale_type
    }

    pub fn price_scale_percentage_base(&self) -> Option<f64> {
        self.price_scale_percentage_base
    }

    pub fn set_price_scale_percentage_base(&mut self, base: f64) -> bool {
        if !base.is_finite() || base <= 0.0 {
            return false;
        }
        if self.price_scale_percentage_base == Some(base) {
            return true;
        }

        self.price_scale_percentage_base = Some(base);
        if self.price_scale_type == PriceScaleType::Percentage {
            self.price_scale_auto = true;
            self.zoom_y = self.auto_price_scale_zoom();
            self.offset_y = 0.0;
        }
        true
    }

    pub fn set_price_scale_type(&mut self, scale_type: PriceScaleType) -> bool {
        if scale_type == self.price_scale_type {
            return true;
        }
        if scale_type == PriceScaleType::Percentage && self.price_scale_percentage_base.is_none() {
            return false;
        }

        self.price_scale_type = scale_type;
        self.price_scale_auto = true;
        self.zoom_y = self.auto_price_scale_zoom();
        self.offset_y = 0.0;
        true
    }

    pub fn price_to_scale_value(&self, price: f64) -> Option<f64> {
        self.price_scale_type
            .to_scale_value(price, self.price_scale_percentage_base)
    }

    pub fn scale_value_to_price(&self, value: f64) -> Option<f64> {
        self.price_scale_type
            .from_scale_value(value, self.price_scale_percentage_base)
    }

    pub fn screen_y_to_price_value(
        &self,
        screen_y: f64,
        screen_height: f64,
        price_range: f64,
        center_scale_value: f64,
    ) -> Option<f64> {
        if !screen_height.is_finite()
            || screen_height <= 0.0
            || !price_range.is_finite()
            || price_range <= 0.0
            || !center_scale_value.is_finite()
        {
            return None;
        }

        let scale_value = transforms::screen_y_to_price(
            if self.price_scale_inverted {
                screen_height - screen_y
            } else {
                screen_y
            },
            screen_height,
            price_range,
            self.zoom_y,
            self.offset_y,
            center_scale_value,
        );
        self.scale_value_to_price(scale_value)
    }

    pub fn price_scale_margins(&self) -> (f64, f64) {
        (self.price_scale_top_margin, self.price_scale_bottom_margin)
    }

    pub fn set_price_scale_margins(&mut self, top: f64, bottom: f64) -> bool {
        if !top.is_finite()
            || !bottom.is_finite()
            || !(0.0..=MAX_PRICE_SCALE_MARGIN).contains(&top)
            || !(0.0..=MAX_PRICE_SCALE_MARGIN).contains(&bottom)
            || top + bottom > 1.0 - 2.0 * DEFAULT_PRICE_SCALE_MARGIN
        {
            return false;
        }

        self.price_scale_top_margin = top;
        self.price_scale_bottom_margin = bottom;
        if self.price_scale_auto {
            self.zoom_y = self.auto_price_scale_zoom();
            self.offset_y = 0.0;
        }
        true
    }

    pub fn reset_price_scale_margins(&mut self) {
        let _ =
            self.set_price_scale_margins(DEFAULT_PRICE_SCALE_MARGIN, DEFAULT_PRICE_SCALE_MARGIN);
    }

    fn auto_price_scale_zoom(&self) -> f64 {
        (1.0 - self.price_scale_top_margin - self.price_scale_bottom_margin)
            .clamp(self.min_zoom, self.max_zoom)
    }

    fn auto_price_scale_center(&self, midpoint: f64, range: f64, zoom: f64) -> f64 {
        let (top_margin, bottom_margin) = if self.price_scale_inverted {
            (self.price_scale_bottom_margin, self.price_scale_top_margin)
        } else {
            (self.price_scale_top_margin, self.price_scale_bottom_margin)
        };
        midpoint + (top_margin - bottom_margin) * range / (2.0 * zoom)
    }

    pub fn set_price_scale_auto(&mut self, enabled: bool) {
        self.price_scale_auto = enabled;
        if enabled {
            self.zoom_y = self.auto_price_scale_zoom();
            self.offset_y = 0.0;
        }
    }

    pub fn price_scale_locked(&self) -> bool {
        self.price_scale_locked
    }

    pub fn set_price_scale_locked(&mut self, locked: bool) {
        self.price_scale_locked = locked;
    }

    pub fn price_scale_inverted(&self) -> bool {
        self.price_scale_inverted
    }

    pub fn set_price_scale_inverted(&mut self, inverted: bool) {
        if self.price_scale_inverted == inverted {
            return;
        }

        let midpoint = self.price_scale_center
            - if self.price_scale_inverted {
                (self.price_scale_bottom_margin - self.price_scale_top_margin)
                    * self.price_scale_range
                    / (2.0 * self.zoom_y)
            } else {
                (self.price_scale_top_margin - self.price_scale_bottom_margin)
                    * self.price_scale_range
                    / (2.0 * self.zoom_y)
            };
        self.price_scale_inverted = inverted;
        if self.price_scale_auto {
            self.price_scale_center =
                self.auto_price_scale_center(midpoint, self.price_scale_range, self.zoom_y);
        }
    }

    pub fn price_scale_reference(&self) -> (f64, f64) {
        (self.price_scale_range, self.price_scale_center)
    }

    pub fn update_auto_price_scale(&mut self, min_price: f64, max_price: f64) -> bool {
        if !self.price_scale_auto
            || !min_price.is_finite()
            || !max_price.is_finite()
            || max_price < min_price
        {
            return false;
        }

        let Some(min_scale_value) = self.price_to_scale_value(min_price) else {
            return false;
        };
        let Some(max_scale_value) = self.price_to_scale_value(max_price) else {
            return false;
        };
        let midpoint = min_scale_value + (max_scale_value - min_scale_value) / 2.0;
        let raw_range = max_scale_value - min_scale_value;
        if !midpoint.is_finite() || !raw_range.is_finite() {
            return false;
        }

        let range = if raw_range > f64::EPSILON {
            raw_range
        } else {
            (midpoint.abs() * 0.002).max(1e-6)
        };
        let zoom_y = self.auto_price_scale_zoom();
        let center = self.auto_price_scale_center(midpoint, range, zoom_y);

        let changed = self.price_scale_range != range
            || self.price_scale_center != center
            || self.zoom_y != zoom_y
            || self.offset_y != 0.0;
        if changed {
            self.price_scale_range = range;
            self.price_scale_center = center;
            self.zoom_y = zoom_y;
            self.offset_y = 0.0;
        }
        changed
    }

    pub fn offset_x(&self) -> f64 {
        self.horizontal.right_offset()
    }

    pub fn offset_y(&self) -> f64 {
        self.offset_y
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

    pub fn min_zoom(&self) -> f64 {
        self.min_zoom
    }

    pub fn max_zoom(&self) -> f64 {
        self.max_zoom
    }

    pub fn candle_spacing(&self) -> f64 {
        self.horizontal.bar_spacing()
    }

    pub fn set_min_zoom(&mut self, value: f64) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        self.min_zoom = value;
        if self.min_zoom > self.max_zoom {
            self.max_zoom = self.min_zoom;
        }

        self.horizontal.set_bar_spacing_limits(
            DEFAULT_BAR_SPACING * self.min_zoom,
            DEFAULT_BAR_SPACING * self.max_zoom.min(2.5),
        );
        self.zoom_y = self.zoom_y.clamp(self.min_zoom, self.max_zoom);
    }

    pub fn set_max_zoom(&mut self, value: f64) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        self.max_zoom = value;
        if self.max_zoom < self.min_zoom {
            self.min_zoom = self.max_zoom;
        }

        self.horizontal.set_bar_spacing_limits(
            DEFAULT_BAR_SPACING * self.min_zoom,
            DEFAULT_BAR_SPACING * self.max_zoom.min(2.5),
        );
        self.zoom_y = self.zoom_y.clamp(self.min_zoom, self.max_zoom);
    }

    pub fn set_zoom(&mut self, x: f64, y: f64) {
        self.set_zoom_x(x);
        self.set_zoom_y(y);
    }

    pub fn set_zoom_x(&mut self, value: f64) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        self.horizontal.set_bar_spacing(DEFAULT_BAR_SPACING * value);
    }

    pub fn set_zoom_y(&mut self, value: f64) {
        if !value.is_finite() || value <= 0.0 {
            return;
        }
        self.zoom_y = value.clamp(self.min_zoom, self.max_zoom);
    }

    pub fn set_offset_x(&mut self, value: f64) {
        if value.is_finite() {
            self.horizontal.set_right_offset(value);
        }
    }

    pub fn set_offset_y(&mut self, value: f64) {
        if value.is_finite() {
            self.offset_y = value;
        }
    }

    pub fn clamp_pan_to_candles(&mut self, candle_count: usize, screen_width: f64) {
        if candle_count == 0 || !screen_width.is_finite() || screen_width <= 0.0 {
            return;
        }

        let spacing = self.horizontal.bar_spacing();
        let last = candle_count.saturating_sub(1) as f64;
        let min_offset = -last - HORIZONTAL_PAN_MARGIN_RATIO * screen_width / spacing - 0.5;
        let max_offset = (1.0 + HORIZONTAL_PAN_MARGIN_RATIO) * screen_width / spacing - 0.5;
        let offset = self.horizontal.right_offset().clamp(min_offset, max_offset);
        self.horizontal.set_right_offset(offset);
    }

    pub fn clamp_zoom_to_candles(&mut self, candle_count: usize, screen_width: f64) {
        if candle_count == 0 || !screen_width.is_finite() || screen_width <= 0.0 {
            return;
        }

        let max_zoom_by_candle = 5.0;
        let max_allowed = self.max_zoom.min(max_zoom_by_candle).min(2.5);
        if self.min_zoom <= max_allowed {
            self.horizontal.set_bar_spacing(
                self.horizontal.bar_spacing().min(DEFAULT_BAR_SPACING * max_allowed),
            );
        }
    }

    pub fn zoom_at(
        &mut self,
        delta_x: f64,
        delta_y: f64,
        center_x: f64,
        center_y: f64,
        screen_width: f64,
        screen_height: f64,
        last_logical_index: Option<usize>,
    ) {
        if !delta_x.is_finite()
            || !delta_y.is_finite()
            || (delta_x == 0.0 && delta_y == 0.0)
            || !screen_width.is_finite()
            || !screen_height.is_finite()
            || screen_width <= 0.0
            || screen_height <= 0.0
            || !center_x.is_finite()
            || !center_y.is_finite()
        {
            return;
        }

        let factor_x = if delta_x > 0.0 {
            1.0 + self.zoom_step
        } else if delta_x < 0.0 {
            1.0 - self.zoom_step
        } else {
            1.0
        };
        let factor_y = if delta_y > 0.0 {
            1.0 + self.zoom_step
        } else if delta_y < 0.0 {
            1.0 - self.zoom_step
        } else {
            1.0
        };

        self.zoom_to_at(
            self.zoom_x() * factor_x,
            self.zoom_y * factor_y,
            center_x,
            center_y,
            screen_width,
            screen_height,
            last_logical_index,
        );
    }

    pub fn zoom_to_at(
        &mut self,
        zoom_x: f64,
        zoom_y: f64,
        center_x: f64,
        center_y: f64,
        screen_width: f64,
        screen_height: f64,
        last_logical_index: Option<usize>,
    ) -> bool {
        if !zoom_x.is_finite()
            || !zoom_y.is_finite()
            || zoom_x <= 0.0
            || zoom_y <= 0.0
            || !center_x.is_finite()
            || !center_y.is_finite()
            || !screen_width.is_finite()
            || !screen_height.is_finite()
            || screen_width <= 0.0
            || screen_height <= 0.0
        {
            return false;
        }

        let new_zoom_x = zoom_x.clamp(self.min_zoom, self.max_zoom.min(2.5));
        let new_zoom_y = zoom_y.clamp(self.min_zoom, self.max_zoom);
        let previous_zoom_y = self.zoom_y;
        if new_zoom_x == self.zoom_x() && new_zoom_y == previous_zoom_y {
            return false;
        }

        let changed_x = self.horizontal.zoom_to_at(
            DEFAULT_BAR_SPACING * new_zoom_x,
            center_x.clamp(0.0, 1.0) * screen_width,
            last_logical_index,
            screen_width,
        );
        let center_y_px = center_y.clamp(0.0, 1.0) * screen_height;
        let cursor_from_center_y = center_y_px - screen_height / 2.0;
        self.offset_y += (if self.price_scale_inverted { -1.0 } else { 1.0 })
            * (cursor_from_center_y / screen_height)
            * (1.0 / new_zoom_y - 1.0 / self.zoom_y);
        self.zoom_y = new_zoom_y;

        tracing::debug!(
            "Zoom: x={:.2}, y={:.2}, offset=({:.2}, {:.2})",
            self.zoom_x(),
            self.zoom_y,
            self.horizontal.right_offset(),
            self.offset_y
        );
        changed_x || new_zoom_y != previous_zoom_y
    }

    pub fn pan(&mut self, dx: f64, dy: f64, screen_height: f64) {
        if !dx.is_finite() || !dy.is_finite() || !screen_height.is_finite() || screen_height <= 0.0
        {
            return;
        }

        self.horizontal.pan_by_pixels(dx);
        let vertical_direction = if self.price_scale_inverted { 1.0 } else { -1.0 };
        self.offset_y += vertical_direction * dy / (screen_height * self.zoom_y);

        tracing::trace!(
            "Pan: offset=({:.2}, {:.2}), zoom=({:.2}, {:.2})",
            self.horizontal.right_offset(),
            self.offset_y,
            self.zoom_x(),
            self.zoom_y
        );
    }

    pub fn auto_scale(
        &mut self,
        price_range: PriceRange,
        candle_count: usize,
        screen_width: f64,
        screen_height: f64,
    ) {
        if candle_count == 0
            || !screen_width.is_finite()
            || !screen_height.is_finite()
            || screen_width <= 0.0
            || screen_height <= 0.0
        {
            return;
        }

        let min_price_f64 = price_range
            .min()
            .value()
            .to_f64()
            .expect("precio mínimo convertible");
        let max_price_f64 = price_range
            .max()
            .value()
            .to_f64()
            .expect("precio máximo convertible");

        let (Some(min_scale_value), Some(max_scale_value)) = (
            self.price_to_scale_value(min_price_f64),
            self.price_to_scale_value(max_price_f64),
        ) else {
            return;
        };
        let Some(price_range_value) =
            transforms::validate_price_range(min_scale_value, max_scale_value)
        else {
            return;
        };

        let new_zoom_y = self.auto_price_scale_zoom();
        let midpoint = min_scale_value + price_range_value / 2.0;

        self.price_scale_range = price_range_value;
        self.price_scale_center =
            self.auto_price_scale_center(midpoint, price_range_value, new_zoom_y);
        self.price_scale_auto = true;
        self.offset_y = 0.0;
        self.zoom_y = new_zoom_y;

        tracing::debug!(
            "Autoescala (solo eje Y/precio): zoom_y={:.4}, offset_y={:.4}, \
             rango_precio={:.2}..{:.2}, centro_precio={:.2}, \
             pantalla={:.0}x{:.0}, rango_valor={:.2}",
            self.zoom_y,
            self.offset_y,
            min_price_f64,
            max_price_f64,
            price_range.midpoint().value(),
            screen_width,
            screen_height,
            price_range_value
        );
    }

    pub fn reset(&mut self) {
        self.horizontal.reset();
        self.price_scale_top_margin = DEFAULT_PRICE_SCALE_MARGIN;
        self.price_scale_bottom_margin = DEFAULT_PRICE_SCALE_MARGIN;
        self.zoom_y = self.auto_price_scale_zoom();
        self.horizontal.set_right_offset(0.0);
        self.offset_y = 0.0;
        self.price_scale_range = 1.0;
        self.price_scale_center = 0.0;
        self.price_scale_auto = true;
        self.price_scale_mode = PriceScaleMode::HighLow;
        self.price_scale_type = PriceScaleType::Linear;
        self.price_scale_percentage_base = None;
        self.price_scale_locked = false;
        self.price_scale_inverted = false;
        tracing::debug!("Viewport restablecido a valores por defecto");
    }

    pub fn data_x_to_screen(
        &self,
        index: usize,
        screen_width: f64,
        logical_count: usize,
    ) -> f64 {
        self.logical_to_screen(index as f64, logical_count.checked_sub(1), screen_width)
    }

    pub fn logical_to_screen(
        &self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> f64 {
        self.horizontal
            .logical_to_coordinate(logical_index, last_logical_index, screen_width)
            .unwrap_or(screen_width / 2.0)
    }

    pub fn screen_to_logical(
        &self,
        screen_x: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> f64 {
        self.horizontal
            .coordinate_to_logical(screen_x, last_logical_index, screen_width)
            .unwrap_or_default()
    }

    pub fn fit_content(&mut self, logical_count: usize, screen_width: f64) -> bool {
        self.horizontal.fit_content(logical_count, screen_width)
    }

    pub fn center_on_logical(
        &mut self,
        logical_index: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        self.horizontal
            .center_on_logical(logical_index, last_logical_index, screen_width)
    }

    pub fn fit_logical_range(
        &mut self,
        first_logical: f64,
        last_logical: f64,
        last_logical_index: Option<usize>,
        screen_width: f64,
    ) -> bool {
        let Some(range) = LogicalRange::new(first_logical, last_logical) else {
            return false;
        };
        self.horizontal
            .fit_logical_range(range, last_logical_index, screen_width)
    }

    pub fn screen_x_to_data(&self, screen_x: f64, screen_width: f64, candle_count: usize) -> usize {
        if candle_count == 0 {
            return 0;
        }
        self.screen_to_logical(screen_x, Some(candle_count - 1), screen_width)
            .round()
            .clamp(0.0, candle_count.saturating_sub(1) as f64) as usize
    }

    pub fn price_to_screen(
        &self,
        price: Price,
        screen_height: f64,
        price_range: PriceRange,
        center_price: Price,
    ) -> f64 {
        if !screen_height.is_finite() || screen_height <= 0.0 {
            return screen_height / 2.0;
        }

        let center_y = screen_height / 2.0;

        let min_price = price_range
            .min()
            .value()
            .to_f64()
            .expect("precio mínimo convertible");
        let max_price = price_range
            .max()
            .value()
            .to_f64()
            .expect("precio máximo convertible");
        let (Some(min_value), Some(max_value)) = (
            self.price_to_scale_value(min_price),
            self.price_to_scale_value(max_price),
        ) else {
            return center_y;
        };
        let Some(range_value) = transforms::validate_price_range(min_value, max_value) else {
            return center_y;
        };
        let price_value = price.value().to_f64().expect("precio convertible");
        let center_value = center_price
            .value()
            .to_f64()
            .expect("precio central convertible");
        let (Some(price_scale_value), Some(center_scale_value)) = (
            self.price_to_scale_value(price_value),
            self.price_to_scale_value(center_value),
        ) else {
            return center_y;
        };

        let pixels_per_unit = screen_height / range_value * self.zoom_y;
        let relative_price = price_scale_value - center_scale_value - self.offset_y * range_value;
        let direction = if self.price_scale_inverted { -1.0 } else { 1.0 };
        center_y - relative_price * pixels_per_unit * direction
    }

    pub fn screen_y_to_price(
        &self,
        screen_y: f64,
        screen_height: f64,
        price_range: PriceRange,
        center_price: Price,
    ) -> Price {
        let center_y = screen_height / 2.0;
        let min_price = price_range
            .min()
            .value()
            .to_f64()
            .expect("precio mínimo convertible");
        let max_price = price_range
            .max()
            .value()
            .to_f64()
            .expect("precio máximo convertible");
        let (Some(min_value), Some(max_value)) = (
            self.price_to_scale_value(min_price),
            self.price_to_scale_value(max_price),
        ) else {
            return center_price;
        };
        let Some(range_value) = transforms::validate_price_range(min_value, max_value) else {
            return center_price;
        };
        let center_price_value = center_price
            .value()
            .to_f64()
            .expect("precio central convertible");
        let Some(center_scale_value) = self.price_to_scale_value(center_price_value) else {
            return center_price;
        };
        let pixels_per_unit = screen_height / range_value * self.zoom_y;
        let direction = if self.price_scale_inverted { -1.0 } else { 1.0 };
        let relative_price = (center_y - screen_y) / (pixels_per_unit * direction);
        let scale_value = center_scale_value + self.offset_y * range_value + relative_price;
        let Some(price_value) = self.scale_value_to_price(scale_value) else {
            return center_price;
        };

        let decimal = Decimal::from_f64(price_value);
        match decimal {
            Some(d) => Price::new(d).unwrap_or(center_price),
            None => center_price,
        }
    }

    pub fn visible_time_range(
        &self,
        last_logical_index: Option<usize>,
        screen_width: f64,
        time_scale: &TimeScale,
    ) -> Option<(i64, i64)> {
        self.horizontal
            .visible_range(last_logical_index, screen_width)?
            .to_strict_time_range(time_scale)
    }

    pub fn visible_range(
        &self,
        candle_count: usize,
        screen_width: f64,
    ) -> transforms::VisibleRange {
        let Some(last) = candle_count.checked_sub(1) else {
            return transforms::VisibleRange::empty();
        };
        let Some(range) = self.horizontal.visible_range(Some(last), screen_width) else {
            return transforms::VisibleRange::empty();
        };
        let first = range.from().ceil().max(0.0) as usize;
        let last = range.to().floor().min(last as f64) as usize;
        if first > last {
            return transforms::VisibleRange::empty();
        }
        transforms::VisibleRange {
            first: first.min(candle_count.saturating_sub(1)),
            last,
        }
    }
