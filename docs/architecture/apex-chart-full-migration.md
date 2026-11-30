# Apex Chart Full Native Migration

## Goal
Complete the extraction of `apex-chart` as a reusable, framework-independent Rust charting library. The application should become an adapter: it owns market/application workflows and the egui/wgpu integration, while chart semantics and interaction behavior live in `apex-chart`.

## Completion criteria
- [x] Move interaction controller and gesture state into `apex-chart`; preserve pan, anchored zoom, axis drag/reset, scroll, lock/auto-scale/inversion, and candle-bound clamping behavior.
- [x] Move chart state/configuration ownership into `ChartModel`; remove duplicated legacy `Viewport` state and synchronization bridges.
- [x] Move remaining chart-domain types and transformations needed by chart consumers into the core, without importing application/domain modules.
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
- Validation on the remote Windows checkout: `cargo test --workspace --locked` passed (232 core unit tests, 115 application unit tests, all integration tests and doc tests); `cargo clippy --workspace --all-targets --locked -- -D warnings`, formatting, docs, architecture checks, and changed-file comment policy passed.

### Migration notes

- The application `ChartState` is now under `application`; it owns paired candle/volume update policy and a data revision, while `ChartModel` remains the only chart-state owner.
- Removed duplicate application `domain::Candle` and `CandleError` types. Market data is validated at the market boundary and converted directly to native `CandlestickPoint` and `HistogramPoint` values.
- The only remaining `domain` price/quantity value objects serve application/market formatting and validation; chart price scales, ranges, autoscale, and coordinate transformations are implemented by `apex-chart` using numeric core values.
- Removed the remaining `src/chart`, `src/domain/chart`, `src/domain/viewport`, and `src/domain/transforms` compatibility facades. App, input, renderer, and tests import native APIs directly.
- The egui adapter consumes `ChartScene`, `ChartLayout`, and semantic render layers directly. It owns only UI painting, GPU callbacks, and GPU resources; no application render-frame IR remains.
- Criterion 0.8.2 scaffolding and native transform/autoscale benchmark targets compile. Benchmarks have deliberately not been executed while the migration is being finalized.
- The crate README is included as rustdoc and the `native_model_scene` example compiles; its API sample is also a passing doctest.
- Final completion is gated on the latest PR head receiving all required CI checks, including the security audit, successfully. The PR remains Draft until that happens.
