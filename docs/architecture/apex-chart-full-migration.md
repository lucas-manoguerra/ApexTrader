# ApexChart Native Extraction Milestone

## What PR #159 completed

PR [#159](https://github.com/lucas-manoguerra/ApexTrader/pull/159) established and merged the first complete extraction milestone:
- apex-chart is an internal Rust workspace crate.
- ChartModel is the authoritative owner of chart state.
- Interaction controller, coordinate transforms, hit testing, layout/scene contracts and chart semantics moved behind the crate boundary.
- Application and presentation callsites consume native chart APIs.
- egui/wgpu remain adapters rather than owners of chart semantics.
- Criterion benchmark targets and documentation scaffolding exist, but measurements and tuning are deferred.

Merged commit: 7de595b3252ae1eef7d4fe59921d026319285e8e.

## Important: extraction is not feature parity

This milestone does not mean ApexChart has reimplemented Lightweight Charts. It means the architecture is ready for the full reimplementation.

The normative target is the complete feature set and public behavioral contracts of TradingView Lightweight Charts v5.3.0, pinned to upstream commit 0bad38a070220e6315aa779bb80483fe97cf6d1b.

The authoritative scope, feature inventory, architecture boundaries, phases and completion gates live in [lightweight-charts-parity.md](lightweight-charts-parity.md). That document supersedes historical partial roadmaps and is the source of truth for parity status.

## Current milestone status

- [x] Internal Rust crate extraction and application boundary.
- [x] Single chart-state owner and removal of legacy synchronization.
- [x] Native interaction and hit-testing foundation.
- [x] Backend-neutral scene/layout foundation.
- [ ] Full v5.3.0 data layer and time-scale behavior.
- [ ] Full v5.3.0 price-scale behavior and price lines.
- [ ] All six built-in series and custom-series contract.
- [ ] Full multi-pane model and public pane APIs.
- [ ] Full crosshair, gesture, event and hit-test parity.
- [ ] Full formatting, localization and options behavior.
- [ ] All v5.3.0 built-in plugins and primitive contracts.
- [ ] Complete native wgpu rendering for every built-in feature and plugin.
- [ ] Reference fixtures and full parity report.

## Work sequencing

Do not start benchmark measurement or performance optimization until every parity phase and verification gate in lightweight-charts-parity.md has been accepted. Existing benchmark targets may be compile-checked only.

The library must remain independent of ApexTrader application/domain/provider modules. ApexTrader-specific functionality belongs in adapters or external plugins.
