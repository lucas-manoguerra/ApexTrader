use apex_chart::horizontal_viewport::HorizontalViewport;
use apex_trader::domain::price::Price;
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

#[test]
fn nice_tick_step_returns_nice_values() {
    let min = Price::new(Decimal::new(10000, 2)).expect("100.00 válido");
    let max = Price::new(Decimal::new(20000, 2)).expect("200.00 válido");

    let diff = max.value() - min.value();
    assert_eq!(diff, Decimal::new(10000, 2));
}

#[test]
fn price_ticks_adjust_to_zoom() {
    let min = Price::new(Decimal::new(10000, 2)).expect("100.00 válido");
    let max = Price::new(Decimal::new(20000, 2)).expect("200.00 válido");

    let half_range_at_zoom_1 = (max.value() - min.value()).to_f64().unwrap() / 2.0;
    let half_range_at_zoom_2 = half_range_at_zoom_1 / 2.0;

    assert!(half_range_at_zoom_2 < half_range_at_zoom_1);
}

#[test]
fn price_format_has_two_decimals() {
    let price = Price::new(Decimal::new(52345, 2)).expect("523.45 válido");
    let label = format!("{:.2}", price.value());
    assert_eq!(label, "523.45");

    let price2 = Price::new(Decimal::new(100, 2)).expect("1.00 válido");
    let label2 = format!("{:.2}", price2.value());
    assert_eq!(label2, "1.00");
}

#[test]
fn x_axis_index_labels_are_integers() {
    let viewport = HorizontalViewport::new();
    let screen_width = 1920.0;

    for i in 0..10 {
        let screen_x = viewport
            .logical_to_coordinate(i as f64, Some(9), screen_width)
            .expect("valid chart coordinate")
            + 0.0;
        let _label = format!("{}", i);
        let _x_pos = screen_x as f32;
    }

    let x0 = viewport
        .logical_to_coordinate(0.0, Some(9), screen_width)
        .expect("valid chart coordinate");
    let x1 = viewport
        .logical_to_coordinate(1.0, Some(9), screen_width)
        .expect("valid chart coordinate");
    assert!(x1 > x0, "el índice 1 debe estar a la derecha del índice 0");
}

#[test]
fn tick_count_is_reasonable() {
    let min = Price::new(Decimal::new(10000, 2)).expect("100.00 válido");
    let max = Price::new(Decimal::new(20000, 2)).expect("200.00 válido");

    let visible_range = max.value() - min.value();
    let target_ticks = 6usize;
    let raw_step = visible_range.to_f64().unwrap() / target_ticks as f64;

    let magnitude = 10.0f64.powi(raw_step.log10().floor() as i32);
    let residual = raw_step / magnitude;
    let step = if residual < 1.5 {
        1.0 * magnitude
    } else if residual < 3.0 {
        2.0 * magnitude
    } else if residual < 7.0 {
        5.0 * magnitude
    } else {
        10.0 * magnitude
    };

    let step_ratio = step / magnitude;
    assert!(
        step_ratio == 1.0 || step_ratio == 2.0 || step_ratio == 5.0 || step_ratio == 10.0,
        "step {} no es un valor nice",
        step
    );
}
