# Apex Chart Full Native Migration

## Goal
Complete the extraction of `apex-chart` as a reusable, framework-independent Rust charting library. The application should become an adapter: it owns market/application workflows and the egui/wgpu integration, while chart semantics and interaction behavior live in `apex-chart`.

## Completion criteria
- [x] Move interaction controller and gesture state into `apex-chart`; preserve pan, anchored zoom, axis drag/reset, scroll, lock/auto-scale/inversion, and candle-bound clamping behavior.
- [x] Move chart state/configuration ownership into `ChartModel`; remove duplicated legacy `Viewport` state and synchronization bridges.
- [ ] Move remaining chart-domain types and transformations needed by chart consumers into the core, without importing application/domain modules.
- [x] Move layout, visible-range, crosshair, hit-testing, and coordinate semantics into core APIs where they are chart behavior rather than UI policy.
- [x] Make the egui/wgpu renderer a thin backend adapter consuming core scene/geometry; keep GPU resource management and egui primitives outside the core.
- [x] Migrate every application and presentation callsite to the native model/controller APIs; remove obsolete compatibility modules and dead code.
- [x] Publish a stable, documented public API and examples for constructing a model, feeding series data, handling events, building scenes, and rendering through an adapter.
- [x] Enforce dependency boundaries in CI: core must not depend on egui, eframe, wgpu, application crates/modules, or application domain types.
- [x] Preserve and expand behavioral/property tests for transforms, gestures, autoscale, hit testing, layout, and rendering geometry.
- [x] Keep Criterion scaffolding and benchmark instructions ready; do not tune performance or claim benchmark wins until migration is complete.
- [ ] Run workspace tests, clippy with warnings denied, formatting, docs, architecture checks, comment policy, and security audit; all required CI checks must pass.

## Work strategy
All implementation commits stay on this branch and this single pull request. Prefer coherent internal commits, but do not split the migration into follow-up PRs. Do not remove behavior or weaken tests/CI/protections to make the migration pass.

## Progress (2026-11-30)

- The native `InteractionController` now operates directly on `ChartModel`; the intermediate generic target trait and adapter were removed.
- `ChartState` no longer stores a second `Viewport`, and its model synchronization/interaction bridges were removed.
- All ten egui input callsites dispatch events against `chart.model_mut()`.
- Desktop invalidation snapshots and visible-range exports consume native core types. Crosshair rendering, hit-test context, hit-test trait, candle hit objects, and generic hit-test algorithms now live in `apex-chart`; the application hit-testing module and unused crosshair state were removed.
- Validation on the remote Windows checkout: `cargo test --workspace --locked` passed (232 core unit tests, 121 application unit tests, all integration tests and doc tests); `cargo clippy --workspace --all-targets --locked -- -D warnings`, formatting, docs, architecture checks, and changed-file comment policy passed.

### Remaining migration work

- Finish the renderer adapter boundary, public API documentation/examples, and Criterion benchmark scaffolding review before declaring migration complete.
- Audit remaining application/domain types and imports to ensure only application policy and adapter concerns remain outside `apex-chart`.
- The application no longer has a `chart::hit_testing` or `domain::viewport` implementation layer; hit testing and viewport state are exported/owned by the native crate.
- Removed the application `domain::transforms` compatibility module. Desktop, egui input, renderer, and tests import coordinate primitives and transforms directly from `apex-chart`.
- Migrated the complete 28-test legacy interaction-controller suite into `apex-chart`, exercising the native controller against `ChartModel`. Removed the application legacy controller.
- Restored auto-scale reset semantics in `ChartModel::set_price_scale_auto`; native controller parity tests cover price-axis double-click reset without changing time navigation.
- Migrated viewport integration coverage to `HorizontalViewport`, `VerticalViewport`, and `ChartModel`; removed `src/domain/viewport.rs` and its module export. Existing native unit suites cover viewport limits, transforms, price-scale modes, margins, inversion, pan/zoom, and auto-scale behavior. The chart transform benchmark now measures the native viewport APIs directly.
- Integration tests now exercise native coordinate conversion, viewport auto-scale, cursor-anchored zoom, panning, visible ranges, and candle bounds without importing application-domain viewport types.
- Moved the application-specific paired-series `ChartState` wrapper out of `domain` and into `application`; the wrapper now owns only app-level data revision and paired candle/volume update policy while `ChartModel` remains authoritative.
- Removed the remaining `src/chart` and `src/domain/chart` re-export facades; app, input, and renderer consumers now import layout, interaction, time-scale, and time-point APIs directly from `apex-chart`.
- Removed the application-only `RenderFrame` intermediate representation. The egui adapter now computes the core `ChartLayout` and consumes `ChartScene` overlay/series layers directly; egui primitives and WGPU callback/resource ownership remain in the adapter.
- Replaced the stale crate README with current ownership/module/API guidance, included it as crate-level rustdoc, and added the compiling `native_model_scene` example for feeding typed series into `ChartModel` and building native scene layers.
- Added Criterion 0.8.2 and migrated the chart transform benchmark to native viewport APIs; `cargo check --bench chart_transform_benchmark` compiles it. Benchmarks have deliberately not been executed.
