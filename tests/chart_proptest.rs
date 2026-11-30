use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::vertical_viewport::VerticalViewport;
use proptest::prelude::*;

proptest! {
    #[test]
    fn prop_bar_spacing_remains_within_native_limits(zoom in 0.0f64..1e6f64) {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(20.0 * zoom.max(f64::MIN_POSITIVE));
        let normalized_zoom = viewport.bar_spacing() / 20.0;
        prop_assert!(normalized_zoom >= viewport.min_bar_spacing() / 20.0);
        prop_assert!(normalized_zoom <= viewport.max_bar_spacing() / 20.0);
        prop_assert!(normalized_zoom.is_finite());
    }
}

proptest! {
    #[test]
    fn prop_pan_offsets_stay_finite(dx in -1e6f64..1e6f64, dy in -1e6f64..1e6f64) {
        let mut horizontal = HorizontalViewport::new();
        let mut vertical = VerticalViewport::new();
        horizontal.pan_by_pixels(dx);
        vertical.pan_by_pixels(dy, 1080.0);
        prop_assert!(horizontal.right_offset().is_finite());
        prop_assert!(vertical.offset().is_finite());
    }
}

proptest! {
    #[test]
    fn prop_coordinate_to_logical_round_trip(idx in 0..100usize) {
        let viewport = HorizontalViewport::new();
        let width = 1920.0;
        let coordinate = viewport.logical_to_coordinate(idx as f64, Some(99), width).unwrap();
        let recovered = viewport.coordinate_to_logical(coordinate, Some(99), width).unwrap();
        prop_assert!((recovered - idx as f64).abs() < 1e-10);
    }
}

proptest! {
    #[test]
    fn prop_cursor_anchored_zoom_preserves_logical_position(
        spacing in 2.0f64..50.0f64,
        center_x in 0.0f64..1.0f64,
    ) {
        let mut viewport = HorizontalViewport::new();
        viewport.set_bar_spacing(spacing);
        let width = 1920.0;
        let anchor = center_x * width;
        let before = viewport.coordinate_to_logical(anchor, Some(99), width).unwrap();
        viewport.zoom_to_at(spacing * 1.08, anchor, Some(99), width);
        viewport.zoom_to_at(spacing, anchor, Some(99), width);
        let after = viewport.coordinate_to_logical(anchor, Some(99), width).unwrap();
        prop_assert!((after - before).abs() < 1e-8);
    }
}

proptest! {
    #[test]
    fn prop_vertical_auto_range_rejects_invalid_price_ranges(
        min in -1e6f64..1e6f64,
        delta in -1e6f64..0.0f64,
    ) {
        let mut viewport = VerticalViewport::new();
        let before = viewport.reference();
        prop_assert!(!viewport.update_auto_range(min, min + delta));
        prop_assert_eq!(viewport.reference(), before);
    }
}

proptest! {
    #[test]
    fn prop_visible_range_indices_are_bounded(candle_count in 1..1000usize, width in 1.0f64..2000.0f64) {
        let viewport = HorizontalViewport::new();
        let range = viewport.visible_range(Some(candle_count - 1), width).unwrap();
        if let Some(indices) = range.visible_indices(candle_count) {
            prop_assert!(*indices.start() <= *indices.end());
            prop_assert!(*indices.end() < candle_count);
        }
    }
}

proptest! {
    #[test]
    fn prop_visible_range_is_absent_without_candles(width in 1.0f64..2000.0f64) {
        let viewport = HorizontalViewport::new();
        prop_assert!(viewport.visible_range(None, width).is_none());
    }
}
