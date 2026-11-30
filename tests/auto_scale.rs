use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::vertical_viewport::VerticalViewport;

fn auto_scaled_vertical(min: f64, max: f64) -> VerticalViewport {
    let mut viewport = VerticalViewport::new();
    assert!(viewport.update_auto_range(min, max));
    viewport
}

#[test]
fn auto_scale_zoom_within_native_limits() {
    let viewport = auto_scaled_vertical(100.0, 200.0);
    let (min, max) = viewport.zoom_limits();
    assert!(viewport.zoom() >= min);
    assert!(viewport.zoom() <= max);
}

#[test]
fn auto_scale_single_price_uses_finite_zoom() {
    let viewport = auto_scaled_vertical(500.0, 500.0);
    assert!(viewport.zoom().is_finite());
    assert!(viewport.zoom() > 0.0);
}

#[test]
fn auto_scale_prices_within_screen_bounds() {
    let viewport = auto_scaled_vertical(100.0, 200.0);
    let height = 1080.0;
    let y_min = viewport.value_to_coordinate(100.0, 0.0, height).unwrap();
    let y_max = viewport.value_to_coordinate(200.0, 0.0, height).unwrap();
    let margin = height * 0.05;
    assert!((margin..=height - margin).contains(&y_min));
    assert!((margin..=height - margin).contains(&y_max));
}

#[test]
fn auto_scale_reference_center_maps_to_usable_center() {
    let viewport = auto_scaled_vertical(100.0, 200.0);
    let center = viewport.center();
    let y = viewport.value_to_coordinate(center, 0.0, 1080.0).unwrap();
    assert!((y - 540.0).abs() < 1.0);
}

#[test]
fn auto_scale_only_affects_vertical_axis() {
    let mut horizontal = HorizontalViewport::new();
    let mut vertical = VerticalViewport::new();
    assert!(horizontal.set_bar_spacing(60.0));
    assert!(vertical.set_zoom(3.0));
    let spacing_before = horizontal.bar_spacing();
    let zoom_before = vertical.zoom();
    vertical.set_auto_scale(true);
    assert!(vertical.update_auto_range(100.0, 200.0));
    assert_eq!(horizontal.bar_spacing(), spacing_before);
    assert_ne!(vertical.zoom(), zoom_before);
}

#[test]
fn fit_content_keeps_candles_inside_horizontal_margins() {
    let mut viewport = HorizontalViewport::new();
    let count = 50usize;
    let width = 1920.0;
    assert!(viewport.fit_content(count, width));
    let first = viewport
        .logical_to_coordinate(0.0, Some(count - 1), width)
        .unwrap();
    let last = viewport
        .logical_to_coordinate((count - 1) as f64, Some(count - 1), width)
        .unwrap();
    let margin = width * 0.05;
    assert!((margin - 1e-8..=width - margin + 1e-8).contains(&first));
    assert!((margin - 1e-8..=width - margin + 1e-8).contains(&last));
}

#[test]
fn auto_scale_range_update_is_idempotent() {
    let mut viewport = VerticalViewport::new();
    assert!(viewport.update_auto_range(100.0, 200.0));
    let first = (viewport.zoom(), viewport.range(), viewport.center());
    assert!(!viewport.update_auto_range(100.0, 200.0));
    let second = (viewport.zoom(), viewport.range(), viewport.center());
    assert_eq!(first, second);
}
