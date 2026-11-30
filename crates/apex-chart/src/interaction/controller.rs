use super::options::InteractionOptions;
use super::target::InteractionTarget;
use super::{
    AxisDoubleClickEvent, AxisPointerDownEvent, InteractionEvent, InteractionResult, PointerButton,
    PointerDownEvent, PointerDragEvent, PointerMoveEvent, PointerUpEvent, ScaleAxis, ScrollEvent,
};

#[derive(Debug, Clone, Copy)]
enum GestureState {
    Idle,
    Pan {
        button: PointerButton,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_zoom_y: f64,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
    Zoom {
        button: PointerButton,
        anchor_zoom_x: f64,
        anchor_zoom_y: f64,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
    AxisScale {
        button: PointerButton,
        axis: ScaleAxis,
        anchor_zoom_x: f64,
        anchor_zoom_y: f64,
        anchor_offset_x: f64,
        anchor_offset_y: f64,
        anchor_pointer_x: f64,
        anchor_pointer_y: f64,
    },
}

pub struct InteractionController {
    state: GestureState,
    screen_width: f64,
    screen_height: f64,
    options: InteractionOptions,
}

impl InteractionController {
    pub fn new(screen_width: f64, screen_height: f64) -> Self {
        Self::with_options(screen_width, screen_height, InteractionOptions::default())
    }

    pub fn with_options(
        screen_width: f64,
        screen_height: f64,
        options: InteractionOptions,
    ) -> Self {
        Self {
            state: GestureState::Idle,
            screen_width: valid_dimension(screen_width),
            screen_height: valid_dimension(screen_height),
            options,
        }
    }

    pub fn options(&self) -> InteractionOptions {
        self.options
    }

    pub fn set_options(&mut self, options: InteractionOptions) {
        if self.options != options {
            self.options = options;
            self.state = GestureState::Idle;
        }
    }

    pub fn set_screen_size(&mut self, width: f64, height: f64) {
        let width = valid_dimension(width);
        let height = valid_dimension(height);
        if width != self.screen_width || height != self.screen_height {
            self.state = GestureState::Idle;
        }
        self.screen_width = width;
        self.screen_height = height;
    }

    pub fn is_gesture_active(&self) -> bool {
        !matches!(self.state, GestureState::Idle)
    }

    pub fn on_event(
        &mut self,
        viewport: &mut impl InteractionTarget,
        candle_count: usize,
        event: &InteractionEvent,
    ) -> InteractionResult {
        match event {
            InteractionEvent::PointerMove(ev) => self.on_pointer_move(ev),
            InteractionEvent::PointerDown(ev) => self.on_pointer_down(viewport, ev),
            InteractionEvent::AxisPointerDown(ev) => self.on_axis_pointer_down(viewport, ev),
            InteractionEvent::AxisDoubleClick(ev) => {
                self.on_axis_double_click(viewport, candle_count, ev)
            }
            InteractionEvent::PointerUp(ev) => self.on_pointer_up(ev),
            InteractionEvent::PointerDrag(ev) => self.on_pointer_drag(viewport, candle_count, ev),
            InteractionEvent::Scroll(ev) => self.on_scroll(viewport, candle_count, ev),
        }
    }

    fn on_pointer_move(&self, ev: &PointerMoveEvent) -> InteractionResult {
        InteractionResult {
            viewport_changed: false,
            crosshair_changed: true,
            crosshair_pos: Some((ev.x, ev.y)),
        }
    }

    fn on_pointer_down(
        &mut self,
        viewport: &impl InteractionTarget,
        ev: &PointerDownEvent,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        match ev.button {
            PointerButton::Primary if self.options.scroll.primary_mouse_drag => {
                self.state = GestureState::Pan {
                    button: ev.button,
                    anchor_offset_x: viewport.right_offset(),
                    anchor_offset_y: viewport.offset_y(),
                    anchor_zoom_y: viewport.zoom_y(),
                    anchor_pointer_x: ev.x,
                    anchor_pointer_y: ev.y,
                };
            }
            PointerButton::Secondary if self.options.scale.secondary_mouse_drag => {
                self.state = GestureState::Zoom {
                    button: ev.button,
                    anchor_zoom_x: viewport.zoom_x(),
                    anchor_zoom_y: viewport.zoom_y(),
                    anchor_offset_x: viewport.right_offset(),
                    anchor_offset_y: viewport.offset_y(),
                    anchor_pointer_x: ev.x,
                    anchor_pointer_y: ev.y,
                };
            }
            PointerButton::Primary
            | PointerButton::Secondary
            | PointerButton::Middle
            | PointerButton::Other(_) => {
                return InteractionResult::default();
            }
        }

        InteractionResult::default()
    }

    fn on_axis_pointer_down(
        &mut self,
        viewport: &impl InteractionTarget,
        ev: &AxisPointerDownEvent,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        let enabled = match ev.axis {
            ScaleAxis::Time => self.options.scale.axis_pressed_mouse_move.time,
            ScaleAxis::Price => {
                self.options.scale.axis_pressed_mouse_move.price && !viewport.price_scale_locked()
            }
        };
        if !enabled {
            return InteractionResult::default();
        }

        self.state = GestureState::AxisScale {
            button: PointerButton::Primary,
            axis: ev.axis,
            anchor_zoom_x: viewport.zoom_x(),
            anchor_zoom_y: viewport.zoom_y(),
            anchor_offset_x: viewport.right_offset(),
            anchor_offset_y: viewport.offset_y(),
            anchor_pointer_x: ev.x,
            anchor_pointer_y: ev.y,
        };
        InteractionResult::default()
    }

    fn on_axis_double_click(
        &self,
        viewport: &mut impl InteractionTarget,
        candle_count: usize,
        ev: &AxisDoubleClickEvent,
    ) -> InteractionResult {
        let enabled = match ev.axis {
            ScaleAxis::Time => self.options.scale.axis_double_click_reset.time,
            ScaleAxis::Price => self.options.scale.axis_double_click_reset.price,
        };
        if !enabled
            || self.screen_width <= 0.0
            || self.screen_height <= 0.0
            || (matches!(ev.axis, ScaleAxis::Price) && viewport.price_scale_locked())
        {
            return InteractionResult::default();
        }

        let mut next = viewport.clone();
        match ev.axis {
            ScaleAxis::Time => {
                next.fit_content(candle_count, self.screen_width);
            }
            ScaleAxis::Price => {
                next.set_price_scale_auto(true);
            }
        }

        let changed = next != *viewport;
        if changed {
            *viewport = next;
        }
        InteractionResult {
            viewport_changed: changed,
            crosshair_changed: false,
            crosshair_pos: None,
        }
    }

    fn on_pointer_up(&mut self, ev: &PointerUpEvent) -> InteractionResult {
        let active_button = match self.state {
            GestureState::Idle => None,
            GestureState::Pan { button, .. }
            | GestureState::Zoom { button, .. }
            | GestureState::AxisScale { button, .. } => Some(button),
        };

        if active_button == Some(ev.button) {
            self.state = GestureState::Idle;
        }
        InteractionResult::default()
    }

    fn on_pointer_drag(
        &mut self,
        viewport: &mut impl InteractionTarget,
        candle_count: usize,
        ev: &PointerDragEvent,
    ) -> InteractionResult {
        if !ev.x.is_finite() || !ev.y.is_finite() {
            return InteractionResult::default();
        }

        match self.state {
            GestureState::Idle => InteractionResult::default(),
            GestureState::Pan {
                anchor_offset_x,
                anchor_offset_y,
                anchor_zoom_y,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0 || self.screen_height <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                let spacing = next.candle_spacing();
                if spacing <= 0.0 || !spacing.is_finite() || anchor_zoom_y <= 0.0 {
                    return InteractionResult::default();
                }

                let delta_x = ev.x - anchor_pointer_x;
                let delta_y = ev.y - anchor_pointer_y;
                let vertical_direction = if self.options.scroll.invert_vertical_pan {
                    1.0
                } else {
                    -1.0
                };
                let scale_direction = if viewport.price_scale_inverted() {
                    -1.0
                } else {
                    1.0
                };
                next.set_right_offset(anchor_offset_x - delta_x / spacing);
                if !next.price_scale_locked() && delta_y != 0.0 {
                    next.set_price_scale_auto(false);
                    next.set_offset_y(
                        anchor_offset_y
                            + vertical_direction * scale_direction * delta_y
                                / (self.screen_height * anchor_zoom_y),
                    );
                }
                next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);

                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }

                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
            GestureState::Zoom {
                anchor_zoom_x,
                anchor_zoom_y,
                anchor_offset_x,
                anchor_offset_y,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0
                    || self.screen_height <= 0.0
                    || anchor_zoom_x <= 0.0
                    || anchor_zoom_y <= 0.0
                {
                    return InteractionResult::default();
                }

                let step = viewport.zoom_step();
                let base = 1.0 + step;
                if !base.is_finite() || base <= 0.0 {
                    return InteractionResult::default();
                }

                let delta_y = ev.y - anchor_pointer_y;
                let factor = base.powf(-delta_y / 40.0);
                if !factor.is_finite() || factor <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                next.set_zoom(anchor_zoom_x, anchor_zoom_y);
                next.set_right_offset(anchor_offset_x);
                next.set_offset_y(anchor_offset_y);

                let adjust_price_scale = !next.price_scale_locked();
                if adjust_price_scale && delta_y != 0.0 {
                    next.set_price_scale_auto(false);
                }
                next.zoom_to_at_normalized(
                    anchor_zoom_x * factor,
                    if adjust_price_scale {
                        anchor_zoom_y * factor
                    } else {
                        anchor_zoom_y
                    },
                    anchor_pointer_x / self.screen_width,
                    if adjust_price_scale {
                        anchor_pointer_y / self.screen_height
                    } else {
                        0.5
                    },
                    self.screen_width,
                    self.screen_height,
                    candle_count.checked_sub(1),
                );

                next.clamp_zoom_to_candles(candle_count, self.screen_width);
                next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }

                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
            GestureState::AxisScale {
                axis,
                anchor_zoom_x,
                anchor_zoom_y,
                anchor_offset_x,
                anchor_offset_y,
                anchor_pointer_x,
                anchor_pointer_y,
                ..
            } => {
                if self.screen_width <= 0.0
                    || self.screen_height <= 0.0
                    || anchor_zoom_x <= 0.0
                    || anchor_zoom_y <= 0.0
                {
                    return InteractionResult::default();
                }

                let (delta, center_x, center_y) = match axis {
                    ScaleAxis::Time => (
                        ev.y - anchor_pointer_y,
                        anchor_pointer_x / self.screen_width,
                        0.5,
                    ),
                    ScaleAxis::Price => {
                        let direction = if anchor_pointer_x < 0.0 { -1.0 } else { 1.0 };
                        (
                            (ev.x - anchor_pointer_x) * direction,
                            0.5,
                            anchor_pointer_y / self.screen_height,
                        )
                    }
                };
                let base = 1.0 + viewport.zoom_step();
                let factor = base.powf(-delta / 40.0);
                if !base.is_finite() || base <= 0.0 || !factor.is_finite() || factor <= 0.0 {
                    return InteractionResult::default();
                }

                let mut next = viewport.clone();
                if matches!(axis, ScaleAxis::Price) {
                    if next.price_scale_locked() {
                        return InteractionResult::default();
                    }
                    next.set_price_scale_auto(false);
                }

                let (zoom_x, zoom_y) = match axis {
                    ScaleAxis::Time => (anchor_zoom_x * factor, anchor_zoom_y),
                    ScaleAxis::Price => (anchor_zoom_x, anchor_zoom_y * factor),
                };

                next.set_zoom(anchor_zoom_x, anchor_zoom_y);
                next.set_right_offset(anchor_offset_x);
                next.set_offset_y(anchor_offset_y);
                next.zoom_to_at_normalized(
                    zoom_x,
                    zoom_y,
                    center_x,
                    center_y,
                    self.screen_width,
                    self.screen_height,
                    candle_count.checked_sub(1),
                );

                if matches!(axis, ScaleAxis::Time) {
                    next.clamp_zoom_to_candles(candle_count, self.screen_width);
                    next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                }

                let changed = next != *viewport;
                if changed {
                    *viewport = next;
                }
                InteractionResult {
                    viewport_changed: changed,
                    crosshair_changed: true,
                    crosshair_pos: Some((ev.x, ev.y)),
                }
            }
        }
    }

    fn on_scroll(
        &mut self,
        viewport: &mut impl InteractionTarget,
        candle_count: usize,
        ev: &ScrollEvent,
    ) -> InteractionResult {
        if !ev.delta_x.is_finite()
            || !ev.delta_y.is_finite()
            || !ev.x.is_finite()
            || !ev.y.is_finite()
            || self.screen_width <= 0.0
            || self.screen_height <= 0.0
        {
            return InteractionResult::default();
        }

        if let Some(axis) = ev.axis {
            if !self.options.scale.vertical_mouse_wheel || ev.delta_y == 0.0 {
                return InteractionResult::default();
            }
            let base = 1.0 + viewport.zoom_step();
            let factor = base.powf(ev.delta_y / 40.0);
            if !base.is_finite() || base <= 0.0 || !factor.is_finite() || factor <= 0.0 {
                return InteractionResult::default();
            }

            let mut next = viewport.clone();
            match axis {
                ScaleAxis::Time => {
                    next.zoom_to_at_normalized(
                        next.zoom_x() * factor,
                        next.zoom_y(),
                        ev.x / self.screen_width,
                        0.5,
                        self.screen_width,
                        self.screen_height,
                        candle_count.checked_sub(1),
                    );
                    next.clamp_zoom_to_candles(candle_count, self.screen_width);
                    next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);
                }
                ScaleAxis::Price => {
                    if next.price_scale_locked() {
                        next.set_price_scale_locked(false);
                    }
                    next.set_price_scale_auto(false);
                    next.zoom_to_at_normalized(
                        next.zoom_x(),
                        next.zoom_y() * factor,
                        0.5,
                        ev.y / self.screen_height,
                        self.screen_width,
                        self.screen_height,
                        candle_count.checked_sub(1),
                    );
                }
            }

            let changed = next != *viewport;
            if changed {
                *viewport = next;
            }
            return InteractionResult {
                viewport_changed: changed,
                crosshair_changed: true,
                crosshair_pos: Some((ev.x, ev.y)),
            };
        }

        let horizontal_delta = if self.options.scroll.horizontal_mouse_wheel {
            ev.delta_x
        } else {
            0.0
        };
        let vertical_delta = if self.options.scale.vertical_mouse_wheel {
            ev.delta_y
        } else {
            0.0
        };
        if horizontal_delta == 0.0 && vertical_delta == 0.0 {
            return InteractionResult::default();
        }

        let mut next = viewport.clone();

        if vertical_delta != 0.0 {
            let base = 1.0 + viewport.zoom_step();
            if base.is_finite() && base > 0.0 {
                let factor = base.powf(vertical_delta / 100.0);
                if factor.is_finite() && factor > 0.0 {
                    let adjust_price_scale = !next.price_scale_locked();
                    if adjust_price_scale {
                        next.set_price_scale_auto(false);
                    }
                    next.zoom_to_at_normalized(
                        next.zoom_x() * factor,
                        if adjust_price_scale {
                            next.zoom_y() * factor
                        } else {
                            next.zoom_y()
                        },
                        ev.x / self.screen_width,
                        if adjust_price_scale {
                            ev.y / self.screen_height
                        } else {
                            0.5
                        },
                        self.screen_width,
                        self.screen_height,
                        candle_count.checked_sub(1),
                    );
                }
            }
        }

        if horizontal_delta != 0.0 {
            next.pan_by_interaction_pixels(-horizontal_delta, 0.0, self.screen_height);
        }

        next.clamp_zoom_to_candles(candle_count, self.screen_width);
        next.clamp_pan_to_candles(candle_count.checked_sub(1), self.screen_width);

        let changed = next != *viewport;
        if changed {
            *viewport = next;
        }

        InteractionResult {
            viewport_changed: changed,
            crosshair_changed: true,
            crosshair_pos: Some((ev.x, ev.y)),
        }
    }
}

fn valid_dimension(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_model::ChartModel;

    #[test]
    fn native_controller_pans_chart_model_from_pointer_gestures() {
        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDown(PointerDownEvent {
                button: PointerButton::Primary,
                x: 100.0,
                y: 200.0,
                modifiers: Default::default(),
            }),
        );
        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::PointerDrag(PointerDragEvent { x: 150.0, y: 200.0 }),
        );
        assert!(result.viewport_changed);
        assert!(model.right_offset() < 0.0);
    }

    #[test]
    fn native_controller_scroll_zoom_uses_independent_model_axis_limits() {
        let mut model = ChartModel::new();
        let mut controller = InteractionController::new(1_000.0, 600.0);
        let result = controller.on_event(
            &mut model,
            100,
            &InteractionEvent::Scroll(ScrollEvent {
                delta_x: 0.0,
                delta_y: 100.0,
                axis: Some(ScaleAxis::Time),
                x: 500.0,
                y: 300.0,
                modifiers: Default::default(),
            }),
        );
        assert!(result.viewport_changed);
        assert!(model.zoom_x() > 1.0);
        assert_eq!(model.zoom_y(), 1.0);
    }
}
