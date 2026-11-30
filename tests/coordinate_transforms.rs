use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_chart::vertical_viewport::VerticalViewport;

#[test]
fn logical_coordinate_uses_native_bar_center_formula() {
    let viewport = HorizontalViewport::new();
    let width = 1920.0;
    let x = viewport.logical_to_coordinate(0.0, Some(0), width).unwrap();
    assert!((x - (width - 10.0)).abs() < f64::EPSILON);
}

#[test]
fn logical_coordinate_respects_spacing_and_right_offset() {
    let mut viewport = HorizontalViewport::new();
    viewport.set_bar_spacing(40.0);
    viewport.set_right_offset(5.0);
    let x0 = viewport
        .logical_to_coordinate(0.0, Some(1), 1920.0)
        .unwrap();
    let x1 = viewport
        .logical_to_coordinate(1.0, Some(1), 1920.0)
        .unwrap();
    assert!((x1 - x0 - 40.0).abs() < f64::EPSILON);
}

#[test]
fn coordinate_to_logical_is_inverse_of_logical_to_coordinate() {
    let viewport = HorizontalViewport::new();
    for index in 0..100 {
        let x = viewport
            .logical_to_coordinate(index as f64, Some(99), 1920.0)
            .unwrap();
        let restored = viewport.coordinate_to_logical(x, Some(99), 1920.0).unwrap();
        assert!((restored - index as f64).abs() < 1e-10);
    }
}

fn vertical_reference() -> VerticalViewport {
    let mut viewport = VerticalViewport::new();
    assert!(viewport.set_reference(200.0, 500.0));
    viewport
}

#[test]
fn value_to_coordinate_maps_reference_center_to_chart_center() {
    let viewport = vertical_reference();
    assert!((viewport.value_to_coordinate(500.0, 0.0, 1080.0).unwrap() - 540.0).abs() < 1e-10);
}

#[test]
fn value_to_coordinate_inverts_price_axis() {
    let viewport = vertical_reference();
    let low = viewport.value_to_coordinate(400.0, 0.0, 1080.0).unwrap();
    let high = viewport.value_to_coordinate(600.0, 0.0, 1080.0).unwrap();
    assert!(low > high);
}

#[test]
fn coordinate_to_value_is_inverse_of_value_to_coordinate() {
    let viewport = vertical_reference();
    for value in [410.0, 450.0, 500.0, 550.0, 590.0] {
        let y = viewport.value_to_coordinate(value, 0.0, 1080.0).unwrap();
        let restored = viewport.coordinate_to_value(y, 0.0, 1080.0).unwrap();
        assert!((restored - value).abs() < 1e-10);
    }
}

#[test]
fn vertical_zoom_in_and_out_preserves_cursor_value() {
    let mut viewport = vertical_reference();
    let y = 1080.0 * 0.3;
    let before = viewport.coordinate_to_value(y, 0.0, 1080.0).unwrap();
    assert!(viewport.zoom_to_at(2.0, y / 1080.0));
    assert!(viewport.zoom_to_at(1.0, y / 1080.0));
    let after = viewport.coordinate_to_value(y, 0.0, 1080.0).unwrap();
    assert!((before - after).abs() < 1e-10);
}

#[test]
fn vertical_pan_changes_value_at_fixed_coordinate() {
    let mut viewport = vertical_reference();
    let center_y = 540.0;
    let before = viewport.coordinate_to_value(center_y, 0.0, 1080.0).unwrap();
    assert!(viewport.pan_by_pixels(-100.0, 1080.0));
    let after = viewport.coordinate_to_value(center_y, 0.0, 1080.0).unwrap();
    assert!(after > before);
}

#[test]
fn vertical_transform_rejects_invalid_geometry() {
    let viewport = vertical_reference();
    assert_eq!(viewport.value_to_coordinate(500.0, 10.0, 10.0), None);
    assert_eq!(viewport.coordinate_to_value(10.0, 10.0, 10.0), None);
}
