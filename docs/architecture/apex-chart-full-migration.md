# Apex Chart Full Native Migration

## Goal
Complete the extraction of `apex-chart` as a reusable, framework-independent Rust charting library. The application should become an adapter: it owns market/application workflows and the egui/wgpu integration, while chart semantics and interaction behavior live in `apex-chart`.

## Completion criteria
- [ ] Move interaction controller and gesture state into `apex-chart`; preserve pan, anchored zoom, axis drag/reset, scroll, lock/auto-scale/inversion, and candle-bound clamping behavior.
- [ ] Move chart state/configuration ownership into `ChartModel`; remove duplicated legacy `Viewport` state and synchronization bridges.
- [ ] Move remaining chart-domain types and transformations needed by chart consumers into the core, without importing application/domain modules.
- [ ] Move layout, visible-range, crosshair, hit-testing, and coordinate semantics into core APIs where they are chart behavior rather than UI policy.
- [ ] Make the egui/wgpu renderer a thin backend adapter consuming core scene/geometry; keep GPU resource management and egui primitives outside the core.
- [ ] Migrate every application and presentation callsite to the native model/controller APIs; remove obsolete compatibility modules and dead code.
- [ ] Publish a stable, documented public API and examples for constructing a model, feeding series data, handling events, building scenes, and rendering through an adapter.
- [ ] Enforce dependency boundaries in CI: core must not depend on egui, eframe, wgpu, application crates/modules, or application domain types.
- [ ] Preserve and expand behavioral/property tests for transforms, gestures, autoscale, hit testing, layout, and rendering geometry.
- [ ] Keep Criterion scaffolding and benchmark instructions ready; do not tune performance or claim benchmark wins until migration is complete.
- [ ] Run workspace tests, clippy with warnings denied, formatting, docs, architecture checks, comment policy, and security audit; all required CI checks must pass.

## Work strategy
All implementation commits stay on this branch and this single pull request. Prefer coherent internal commits, but do not split the migration into follow-up PRs. Do not remove behavior or weaken tests/CI/protections to make the migration pass.
