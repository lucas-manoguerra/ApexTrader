use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::vertical_viewport::VerticalViewport;

#[test]
fn crosshair_price_at_chart_center_matches_reference() {
    let mut viewport = VerticalViewport::new();
    assert!(viewport.set_reference(200.0, 500.0));
    let price = viewport.coordinate_to_value(540.0, 0.0, 1080.0).unwrap();
    assert!((price - 500.0).abs() < 1e-10);
}

#[test]
fn crosshair_price_tracks_vertical_position() {
    let mut viewport = VerticalViewport::new();
    assert!(viewport.set_reference(200.0, 500.0));
    let top = viewport.coordinate_to_value(0.0, 0.0, 1080.0).unwrap();
    let bottom = viewport.coordinate_to_value(1080.0, 0.0, 1080.0).unwrap();
    assert!(top > bottom);
}

#[test]
fn crosshair_logical_index_uses_horizontal_coordinate_conversion() {
    let viewport = HorizontalViewport::new();
    let x = viewport
        .logical_to_coordinate(500.0, Some(999), 1920.0)
        .unwrap();
    let index = viewport
        .coordinate_to_logical(x, Some(999), 1920.0)
        .unwrap();
    assert!((index - 500.0).abs() < 1e-10);
}

#[test]
fn crosshair_spacing_tracks_horizontal_viewport() {
    let mut viewport = HorizontalViewport::new();
    assert!(viewport.set_bar_spacing(10.0));
    assert_eq!(viewport.bar_spacing(), 10.0);
    let x0 = viewport
        .logical_to_coordinate(0.0, Some(999), 1920.0)
        .unwrap();
    let x1 = viewport
        .logical_to_coordinate(1.0, Some(999), 1920.0)
        .unwrap();
    assert!((x1 - x0 - viewport.bar_spacing()).abs() < f64::EPSILON);
}

#[test]
fn crosshair_price_and_index_are_available_at_chart_center() {
    let mut vertical = VerticalViewport::new();
    assert!(vertical.set_reference(200.0, 500.0));
    let horizontal = HorizontalViewport::new();
    let price = vertical.coordinate_to_value(540.0, 0.0, 1080.0).unwrap();
    let x = horizontal
        .logical_to_coordinate(999.0, Some(999), 1920.0)
        .unwrap();
    let index = horizontal
        .coordinate_to_logical(x, Some(999), 1920.0)
        .unwrap();
    assert!((price - 500.0).abs() < 1e-10);
    assert!((index - 999.0).abs() < 1e-10);
}
