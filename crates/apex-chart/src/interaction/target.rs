use crate::chart_model::ChartModel;

pub trait InteractionTarget: Clone + PartialEq {
    fn zoom_x(&self) -> f64;
    fn zoom_y(&self) -> f64;
    fn right_offset(&self) -> f64;
    fn offset_y(&self) -> f64;
    fn candle_spacing(&self) -> f64;
    fn price_scale_locked(&self) -> bool;
    fn price_scale_inverted(&self) -> bool;
    fn set_price_scale_auto(&mut self, enabled: bool);
    fn set_price_scale_locked(&mut self, locked: bool);
    fn set_zoom(&mut self, x: f64, y: f64);
    fn set_right_offset(&mut self, value: f64);
    fn set_offset_y(&mut self, value: f64);
    fn clamp_pan_to_candles(&mut self, last_logical_index: Option<usize>, screen_width: f64);
    fn clamp_zoom_to_candles(&mut self, candle_count: usize, screen_width: f64);
    #[expect(clippy::too_many_arguments)]
    fn zoom_to_at_normalized(
        &mut self,
        zoom_x: f64,
        zoom_y: f64,
        center_x: f64,
        center_y: f64,
        screen_width: f64,
        screen_height: f64,
        last_logical_index: Option<usize>,
    );
    fn fit_content(&mut self, logical_count: usize, screen_width: f64);
    fn zoom_step(&self) -> f64;
    fn pan_by_interaction_pixels(&mut self, dx: f64, dy: f64, screen_height: f64);
}

impl InteractionTarget for ChartModel {
    fn zoom_x(&self) -> f64 {
        ChartModel::zoom_x(self)
    }
    fn zoom_y(&self) -> f64 {
        ChartModel::zoom_y(self)
    }
    fn right_offset(&self) -> f64 {
        ChartModel::right_offset(self)
    }
    fn offset_y(&self) -> f64 {
        ChartModel::offset_y(self)
    }
    fn candle_spacing(&self) -> f64 {
        ChartModel::candle_spacing(self)
    }
    fn price_scale_locked(&self) -> bool {
        ChartModel::price_scale_locked(self)
    }
    fn price_scale_inverted(&self) -> bool {
        ChartModel::price_scale_inverted(self)
    }
    fn set_price_scale_auto(&mut self, enabled: bool) {
        ChartModel::set_price_scale_auto(self, enabled);
    }
    fn set_price_scale_locked(&mut self, locked: bool) {
        ChartModel::set_price_scale_locked(self, locked);
    }
    fn set_zoom(&mut self, x: f64, y: f64) {
        ChartModel::set_zoom(self, x, y);
    }
    fn set_right_offset(&mut self, value: f64) {
        ChartModel::set_right_offset(self, value);
    }
    fn set_offset_y(&mut self, value: f64) {
        ChartModel::set_offset_y(self, value);
    }
    fn clamp_pan_to_candles(&mut self, last_logical_index: Option<usize>, screen_width: f64) {
        ChartModel::clamp_pan_to_candles(self, last_logical_index, screen_width);
    }
    fn clamp_zoom_to_candles(&mut self, candle_count: usize, screen_width: f64) {
        ChartModel::clamp_zoom_to_candles(self, candle_count, screen_width);
    }
    fn zoom_to_at_normalized(
        &mut self,
        zoom_x: f64,
        zoom_y: f64,
        center_x: f64,
        center_y: f64,
        screen_width: f64,
        screen_height: f64,
        last_logical_index: Option<usize>,
    ) {
        ChartModel::zoom_to_at_normalized(
            self,
            zoom_x,
            zoom_y,
            center_x,
            center_y,
            screen_width,
            screen_height,
            last_logical_index,
        );
    }
    fn fit_content(&mut self, logical_count: usize, screen_width: f64) {
        ChartModel::fit_content(self, logical_count, screen_width);
    }
    fn zoom_step(&self) -> f64 {
        ChartModel::zoom_step(self)
    }
    fn pan_by_interaction_pixels(&mut self, dx: f64, dy: f64, screen_height: f64) {
        self.pan_by_chart_pixels(dx, dy, screen_height);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_model_satisfies_native_interaction_target_contract() {
        let mut model = ChartModel::new();
        assert_eq!(InteractionTarget::zoom_x(&model), 1.0);
        assert_eq!(InteractionTarget::zoom_y(&model), 1.0);
        assert_eq!(
            InteractionTarget::candle_spacing(&model),
            crate::horizontal_viewport::DEFAULT_BAR_SPACING
        );
        assert!(!InteractionTarget::price_scale_locked(&model));
        InteractionTarget::set_right_offset(&mut model, -4.0);
        InteractionTarget::set_offset_y(&mut model, 0.2);
        assert_eq!(InteractionTarget::right_offset(&model), -4.0);
        assert_eq!(InteractionTarget::offset_y(&model), 0.2);
        let snapshot = model.clone();
        InteractionTarget::fit_content(&mut model, 20, 800.0);
        assert_ne!(model, snapshot);
    }
}
