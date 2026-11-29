# apex-chart

A framework-independent Rust charting core used by ApexTrader.

## Viewport ownership

The crate owns numeric chart navigation primitives:

- `HorizontalViewport`: logical-time navigation, horizontal zoom/pan, visible ranges, fitting, and resize policy.
- `VerticalViewport`: price-axis zoom/pan, automatic range state, margins, inversion, scale conversion, and coordinate transforms.
- `PriceScale`: reusable price-scale configuration and coordinate mapping.

Application code is responsible for adapting domain values (for example, `rust_decimal::Decimal` prices), layout rectangles, and UI input into the crate's numeric API. The crate must not depend on the desktop application, `egui`, `eframe`, or GPU APIs.

## Vertical viewport

`VerticalViewport` accepts finite `f64` values in the configured scale domain. Call `update_auto_range(min, max)` to establish its automatic range, then use `value_to_coordinate` and `coordinate_to_value` with plot bounds. Percentage mode requires a positive percentage base. Invalid geometry and invalid values return `None` or a typed error without partially mutating state.

The application-facing `Viewport` remains a compatibility adapter during migration. Existing call sites should move to the crate-owned vertical API incrementally; do not duplicate scale calculations in new application code.

## Validation

Run the workspace checks from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Criterion benchmarks are intentionally deferred until the viewport migration and its behavioral parity checks are complete.
