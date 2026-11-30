# ApexChart  -  complete reimplementation parity plan (TradingView Lightweight Charts 5.3.0)

> **Normative target:** TradingView Lightweight Charts **v5.3.0**, immutable source baseline commit
> `0bad38a070220e6315aa779bb80483fe97cf6d1b` (tag `v5.3.0`).
> Reference repository: https://github.com/tradingview/lightweight-charts/tree/v5.3.0
>
> **Project status (2026-11-30):** PR #159 established the first native Rust extraction boundary and was merged to `main`.
> This is an architectural milestone, **not feature parity and not completion of the reimplementation**.
> No benchmark campaign or performance optimization phase may start until the complete parity gates in this document are satisfied.

## 1. Mission and definition of complete

Build `crates/apex-chart` as an internal, reusable, idiomatic Rust charting library owned by the ApexTrader repository. It is a native reimplementation of the complete charting-library feature set and public behavioral contracts shipped by TradingView Lightweight Charts 5.3.0.

The target is not merely the subset currently used by ApexTrader, nor only a candle chart. The target includes all built-in chart/series types, data semantics, scales, panes, interactions, formatting/localization, rendering behaviors, public APIs, and extension/plugin contracts supplied by the pinned 5.3.0 release.

The implementation must:
- Be Rust-native. No JavaScript/TypeScript runtime, browser DOM, Canvas2D, or upstream Lightweight Charts runtime dependency.
- Be independent of ApexTrader application, market providers, exchange/domain models, persistence, and desktop UI.
- Provide a stable internal public Rust API with explicit ownership, lifecycle, errors, and extension points.
- Support a replaceable rendering backend. The core model, data processing, layout, scale math, hit testing, and scene generation must be testable without a GPU or window.
- Preserve the observable semantics of v5.3.0, while exposing idiomatic Rust APIs rather than mechanically cloning TypeScript syntax.
- Include all built-in plugins/features shipped in v5.3.0 as first-party ApexChart extensions.
- Track every reference capability in a parity matrix with implementation evidence and regression tests.

Complete means every in-scope row below is implemented and verified, or has a documented, explicit compatibility decision approved by the project maintainer. An item is not complete merely because a similarly named Rust type exists.

## 2. Reference baseline and scope boundary

### 2.1 Frozen upstream baseline

- Repository: `tradingview/lightweight-charts`
- Release/tag: `v5.3.0`
- Resolved source commit: `0bad38a070220e6315aa779bb80483fe97cf6d1b`
- License: Apache-2.0; preserve applicable notices and attribution obligations if upstream-derived material is ever incorporated.
- Do not silently track `master`, v5.4+, or later behavior. Any future upgrade is a separate parity review and migration.

### 2.1.1 Initial source-surface audit

A checkout of the frozen tag was inspected locally. Snapshot from 2026-11-30:
- Upstream src/index.ts contains 25 export declarations covering chart factories, six built-in series definitions, enums/helpers, custom-series types, and four first-party plugin factories.
- Upstream src/ contains 253 source files across API, model, GUI, helpers, formatters, plugins, renderers, typings and views.
- The current ApexChart crate contains 26 Rust source files.
- These counts are inventory indicators only, not a line-by-line coverage ratio. They make clear that the merged extraction is an architectural starting point, not a complete reimplementation.

The public entrypoint inventory explicitly includes: createChart/createChartEx/defaultHorzScaleBehavior; createOptionsChart; createYieldCurveChart; LineSeries, AreaSeries, BaselineSeries, BarSeries, CandlestickSeries, HistogramSeries; custom series contracts/default options; CrosshairMode, PriceScaleMode, LineStyle, LineType, TrackingModeExitMode, MismatchDirection, PriceLineSource, LastPriceAnimationMode, ColorType, TickMarkType and time type guards; createTextWatermark, createImageWatermark, createSeriesMarkers and createUpDownMarkers; version().
The full upstream source was checked out locally during this audit at `D:\Code\lightweight-charts-5.3.0` for reference inspection only. It is not a build/runtime dependency and must not be copied wholesale into the ApexTrader repository.

### 2.2 Included

- Every core chart API capability and behavior exposed by v5.3.0.
- All six built-in series: Line, Area, Baseline, Bar, Candlestick, Histogram.
- Custom series extension contract.
- Time-based, custom horizontal-scale behavior, options-chart and yield-curve-chart behavior.
- Multiple panes, independent price scales, overlays, axes, grid, crosshair, visible ranges, data updates, events, localization, formatters, autoscaling, hit testing, screenshots/export-equivalent output, resize/lifecycle.
- All first-party plugins exported by v5.3.0: series markers, up/down markers, text watermark, image watermark; plus pane/series primitive contracts required to author equivalent extensions.
- Rendering primitives and visual semantics needed to reproduce the built-in series and plugin output.
- API-level examples, docs, tests, and compatibility fixtures.

### 2.3 Not a target of this native crate

Browser DOM/container management, HTML/CSS widgets, React/Vue/Web Components wrappers, JavaScript package publishing/tree-shaking, and browser-specific ResizeObserver integration are host-platform concerns, not Rust chart-core features. Their user-visible lifecycle and resize semantics must still be representable through host-neutral APIs and adapters.

ApexTrader-only features (trading, order placement, indicators, exchange connectivity, symbol search, workspace persistence) are not part of upstream parity. They may be implemented as external extensions and must not leak into the core.

## 2.4 Initial ApexChart coverage audit

This is a source-structure audit of the merged main baseline, not a claim of behavioral parity. Status is deliberately conservative.

| v5.3.0 capability family | Current evidence in ApexChart | Initial status |
|---|---|---|
| Public chart/pane/series API facade | ChartModel and public Rust model types exist; no equivalent full ChartApi/PaneApi/SeriesApi facade or full lifecycle/event surface | Missing |
| Data layer | TimePoint, TimeScale, SeriesCollection, typed candlestick and histogram containers exist; no complete shared DataLayer/update response pipeline | Partial |
| Built-in series | CandlestickSeries and HistogramSeries exist; no native Line, Area, Baseline, Bar or CustomSeries implementations | Partial |
| Horizontal scales | TimeScale, HorizontalViewport and LogicalRange exist; no complete public ITimeScaleApi/custom behavior/options/yield-curve contract | Partial |
| Price scales | PriceScale and PriceScaleCollection exist; full modes, options, formatting, axis integration and price-line API require audit/implementation | Partial |
| Panes | ChartLayout/PaneRect geometry exists; no pane model/identity/lifecycle/PaneApi or independent pane composition | Missing |
| Interaction | Framework-neutral events/controller and hit testing exist; v5.3 crosshair modes, full event payloads, gesture parity and primitive hit ordering remain | Partial |
| Scene/rendering | ChartScene, RenderLayer and neutral candle/volume geometry exist; full renderer coverage for every series/plugin and a complete native wgpu backend remain | Partial |
| Plugins/primitives | No general pane/series primitive runtime or v5.3 first-party plugin implementations in the crate | Missing |
| Formatters/localization | No complete time/date/price/volume formatter and localization subsystem | Missing |
| Options/configuration | InteractionOptions exists; complete chart/series/scale option types, defaults, patch/reset semantics and validation remain | Missing |
| Options chart/yield curve chart | No matching chart modes or horizontal behavior implementations | Missing |
| Compatibility fixtures | Existing Rust unit/property/integration tests cover parts of current behavior; no full v5.3.0 differential/visual suite | Partial |

The current source inventory therefore confirms substantial work remains. Do not upgrade a family to Verified until its public contract, behavior and regression evidence are present.
## 3. Architecture principles

1. **Single ownership:** one authoritative owner for every data set, scale, pane, interaction state, and resource.
2. **Dependency direction:** adapters and application depend on ApexChart; ApexChart never depends on ApexTrader or a UI framework.
3. **Core/backend split:** model, data layer, calculations, layout, event semantics, plugin lifecycle, and scene contracts are backend-neutral. Renderers consume immutable render inputs.
4. **Explicit extension boundaries:** built-in series, custom series, pane primitives, series primitives, formatters, horizontal-scale behaviors, and render backends use documented traits/contracts.
5. **Encapsulation:** internal data structures stay private unless public extension authors need them. Public APIs expose capabilities, not implementation details.
6. **Modularity with purpose:** modules are separated by ownership and change boundaries; avoid both a monolith and premature micro-crates.
7. **Determinism:** identical input/options/viewport produce identical model, layout, hit-test, and scene results.
8. **Financial correctness:** retain exact timestamps and price values through the model; rounding/formatting occurs only at explicit presentation boundaries.
9. **Lifecycle safety:** attach/detach, remove, resize, update, and resource destruction are explicit and idempotent where appropriate.
10. **Compatibility evidence:** each feature has fixtures and behavioral tests against the frozen reference.
11. **No premature optimization:** do not run benchmark campaigns, add speculative caches, SIMD, data conflation, or optimize hot paths before functional completeness and correctness are established. Existing benchmark scaffolding may remain dormant and compile-only.

## 4. Required module and ownership map

The following is a responsibility map, not a mandate to create one file per bullet.

| Subsystem | Owns | Must not own |
|---|---|---|
| Public API/facade | Chart, pane, series, scale handles; options; events; lifecycle | Rendering internals or app state |
| Data layer | Validation, ordered time points, whitespace, set/append/update/historical update/pop, shared time index, per-series mappings | Exchange/provider semantics |
| Chart model | Canonical chart state, pane/series registration, invalidation | UI widgets or GPU handles |
| Series | Series identity, options, data contract, autoscale contribution, render-view generation | Other series' mutable data |
| Horizontal scale | Time/custom horizontal behavior, logical/time conversions, spacing, offsets, ranges, ticks | Price scale state |
| Price scale | Price range, transforms, modes, margins, ticks, format and autoscale | Horizontal time indexing |
| Pane/layout | Pane lifecycle/order/height, plot and axis regions, separators, measurements | Series data mutation |
| Interaction | Pointer/scroll/keyboard semantic inputs, crosshair, gesture state, hit testing, event payloads | Platform event types |
| Scene/visual model | Ordered render layers and immutable geometry/text/image/primitive commands | Backend-specific resources |
| Renderer backend | GPU/device/surface lifecycle, pipelines, buffers, textures, rasterization | Financial/data semantics |
| Plugin runtime | Registration, attachment, update, invalidation, hit testing, z-order, detach | Global application state |
| Format/localization | Price, volume, time/date formatting, locale and custom formatter contracts | Mutation of source values |
| Platform adapters | Translate OS/UI events and surfaces into public contracts | Duplicate chart state |

## 5. Full v5.3.0 parity inventory

Status vocabulary: `Not audited`, `Missing`, `Partial`, `Implemented-unverified`, `Verified`.
The inventory starts conservatively: prior ApexChart work is credited only where implementation and tests prove the contract. PR #159 does not mark whole feature families complete.

### A. Public chart API and lifecycle
- [ ] Chart creation/configuration; apply/read options; resize; remove/destroy; auto-size host contract.
- [ ] Chart API handles, pane enumeration/add/remove/swap, pane sizes.
- [ ] Series add/remove with pane assignment; custom series creation.
- [ ] Price scale lookup by id and pane; time scale access.
- [ ] Crosshair programmatic positioning/clearing.
- [ ] Click, double-click, crosshair-move and visible-range event subscription/unsubscription.
- [ ] Screenshot/export-equivalent render capture, with explicit layer/crosshair inclusion semantics.
- [ ] Options chart and yield curve chart creation/configuration.
- [ ] Public enums, defaults, option patch/merge semantics, validation and error behavior.

### B. Data layer and time model
- [ ] UTCTimestamp, BusinessDay, date-string semantics; strict validation and canonical ordering.
- [ ] Shared horizontal time scale across series, including sparse series and whitespace points.
- [ ] Data validation, duplicate/out-of-order behavior, setData replacement.
- [ ] Realtime update of latest point, append of new point, historical update, pop/remove-tail behavior.
- [ ] Data conflation feature and its v5.3 options/semantics.
- [ ] Mapping from shared time points to each series' rows; data lookup in event payloads.
- [ ] Empty data, gaps, whitespace, partial history and extreme timestamp behavior.
- [ ] No implicit fabrication/interpolation of real market points.

### C. Built-in series types
- [ ] Line: line styles, line types (including curved), point markers, per-point colors, last value/price line, price format, autoscale and hit testing.
- [ ] Area: top/bottom lines, fill, gradients, relative gradient, price line, autoscale and hit testing.
- [ ] Baseline: base value, top/bottom fill and line styles, relative gradient, autoscale and hit testing.
- [ ] Bar: OHLC geometry, up/down/unchanged colors, thin bars, per-point colors and hit testing.
- [ ] Candlestick: body/border/wick styling, up/down/unchanged defaults and per-point overrides, wick/border visibility and hit testing.
- [ ] Histogram: base, positive/negative/per-point colors, price scale integration and hit testing.
- [ ] Common series options, visibility, z-order, price scale assignment, price format, last-value behavior, markers compatibility.
- [ ] Custom series: user-defined data, pane view/renderer, autoscale info, hit-test result, options and lifecycle.

### D. Horizontal scales
- [ ] Time scale and custom horizontal-scale behavior contract.
- [ ] Logical/time range APIs, strict and nearest conversions, coordinate/index/time conversion.
- [ ] Bar spacing, right offset, min/max spacing, right-bar/sticky behavior, fit content, scroll position.
- [ ] Visible logical/time ranges, range subscriptions, range clamping and empty-data semantics.
- [ ] Tick generation, weights, formatting, label density, borders, visibility, margins and axis sizing.
- [ ] Inverted/reversed scale behavior if exposed by v5.3 options.
- [ ] Options-chart price horizontal scale behavior.
- [ ] Yield-curve horizontal scale behavior.
- [ ] Cross-chart synchronization possible through public range/event contracts.

### E. Price scales
- [ ] Multiple independent scales per pane; left/right/custom/overlay scale IDs.
- [ ] Scale modes: Normal, Logarithmic, Percentage, IndexedTo100.
- [ ] Inversion, auto-scale, manual price range, margins, scale distribution and mode transitions.
- [ ] Series-to-scale association and overlay hidden/visible defaults.
- [ ] Price-to-coordinate and coordinate-to-price conversion.
- [ ] Tick mark generation, density, label formatting, precision/minMove and custom formatters.
- [ ] Axis visibility, border, width measurement, alignment, minimum width and entire-text-only behavior.
- [ ] Autoscale providers and per-series autoscale contributions.
- [ ] Price lines: create/update/remove/list, source, title, line style/width, axis label, axis visibility, hitTestTolerance.
- [ ] Price range edge cases: zero, negative, flat, huge/small values and invalid logarithmic domains.

### F. Panes and layout
- [ ] Multiple panes with stable identity and mutable order.
- [ ] Add/remove/swap panes; preserve-empty behavior; automatic pane creation from series pane index.
- [ ] Pane height, stretch/size allocation, min size, separator drag/resize and insufficient-space behavior.
- [ ] Per-pane series, price scales, primitives and autoscale.
- [ ] Shared time scale alignment across panes.
- [ ] Plot, price-axis, time-axis, separator and attribution regions.
- [ ] Axis label measurement, margins, font metrics and layout convergence.
- [ ] Pane-level coordinate conversion and hit testing.
- [ ] Removing last series/pane and empty-pane lifecycle.

### G. Interaction, crosshair and events
- [ ] Crosshair modes: normal, magnet, hidden; magnet alignment and snapping rules.
- [ ] Crosshair position, line styles/colors/labels, marker visibility and axis labels.
- [ ] Mouse, touch, wheel, pinch, drag, double-click and axis gestures.
- [ ] Independent time/price scale scroll and scale options; modifier behavior.
- [ ] Zoom anchoring at cursor, pan, kinetic/deceleration behavior where applicable.
- [ ] Click/double-click/crosshair event payloads with time, logical index, point, pane and per-series data.
- [ ] Synthetic/programmatic crosshair and clearing.
- [ ] Hit testing for series, price lines, primitives, markers, axes and panes.
- [ ] Hover priority/order and tolerance rules, including v5.3 PriceLineOptions.hitTestTolerance.
- [ ] Event subscription lifecycle, reentrancy and safe removal during callbacks.

### H. Rendering and visual fidelity
- [ ] Grid, background/layout colors, font family/size, text color, attribution.
- [ ] Price/time axes, tick marks, borders, label alignment and clipping.
- [ ] All six built-in series renderers and their style variants.
- [ ] Line types: Simple, WithSteps, Curved; curved interpolation matches v5.3 FritschCarlson monotone behavior.
- [ ] Solid/dashed/dotted line rendering and dash continuity across per-point color changes.
- [ ] Gradients, alpha/color parsing, pixel alignment and high-DPI behavior.
- [ ] Crosshair, last price animation, price lines, markers and plugin layers.
- [ ] Layer ordering, clipping, z-order, invalidation and deterministic scene generation.
- [ ] Text metrics, localization labels and font fallback contract.
- [ ] Backend-neutral render command model and at least one complete native production backend (wgpu).
- [ ] Resource ownership/recreation on resize, device loss, surface changes and teardown.

### I. Plugin and extension system
- [ ] Public pane primitive lifecycle: attached/detached, update, pane views, hit test, autoscale/invalidation.
- [ ] Public series primitive lifecycle and coordinate/scale access.
- [ ] Primitive renderers/views for pane, price axis and time axis.
- [ ] Custom series as a distinct extension point from decorative primitives.
- [ ] Primitive z-order, invalidation, update scheduling, hit-test priority and cleanup.
- [ ] Text watermark plugin.
- [ ] Image watermark plugin.
- [ ] Series markers plugin: marker types, shapes, positions, sizes, text, colors, ordering, collision/placement rules and updates.
- [ ] Up/down markers plugin and expiration/retention semantics.
- [ ] Plugin registration/discovery and versioned capability contract suitable for internal extensions.
- [ ] Failure isolation and no dangling callbacks/resources after detach.

### J. Formatters, localization and options
- [ ] Date/time, tick mark, price, percentage and volume formatters.
- [ ] Locale-aware labels and configurable localization options.
- [ ] Custom price formatter and custom time/tick formatter contracts.
- [ ] PriceFormat built-ins: price, volume, percent, custom; precision/minMove semantics.
- [ ] Option defaults, partial application, nested patch behavior and reset/null semantics.
- [ ] Color types/parsers, font construction, line styles and enum behavior.
- [ ] Strict validation and actionable errors for invalid options/data.

### K. Verification and compatibility
- [ ] A traceable upstream API inventory derived from v5.3.0 exports and typings.
- [ ] Reference fixtures for each public behavior and built-in feature family.
- [ ] Numerical differential tests for data, scales, ranges, coordinates, autoscale and hit testing.
- [ ] Golden/reference visual scenarios for each series, axes, panes, markers, watermarks and interactions.
- [ ] Property tests for conversion round-trips, ranges, layout invariants and updates.
- [ ] API contract tests for lifecycle, subscriptions, plugin attach/detach and custom series.
- [ ] Cross-platform CI for supported host/backend targets.
- [ ] A documented compatibility report listing verified, intentionally different and unimplemented behavior.

## 6. Required implementation sequence (no benchmark/optimization phase yet)

### Phase 0  -  Reference inventory and architecture correction
- [ ] Replace historical/contradictory parity status with this authoritative complete scope.
- [ ] Build a machine-readable or tabular mapping from every upstream public export/type/API method to the ApexChart Rust API and tests.
- [ ] Audit every current ApexChart module against the inventory; classify it honestly.
- [ ] Define module ownership, public/private visibility and extension lifecycle contracts before expanding implementations.
- [ ] Add an architecture test preventing app/UI/GPU dependencies from entering the pure model crates/modules.

### Phase 1  -  Complete foundational contracts
- [ ] Finish data layer, time model, horizontal scale behavior and all conversions.
- [ ] Finish price scales, autoscale providers, price formats and price lines.
- [ ] Finish pane model and full layout/measurement contracts.
- [ ] Finish chart/series/pane API lifecycle and event model.
- Exit gate: numerical contracts and lifecycle tests pass; no duplicate state owners.

### Phase 2  -  Complete built-in chart functionality
- [ ] Implement and verify Line, Area, Baseline, Bar, Candlestick and Histogram series.
- [ ] Implement custom series API and rendering lifecycle.
- [ ] Implement options chart and yield curve chart behavior.
- [ ] Implement formatting, localization, all public options and data update semantics.
- Exit gate: every built-in series and chart mode has behavioral and visual fixtures.

### Phase 3  -  Complete interactions and panes
- [ ] Complete multi-pane lifecycle, independent scales and shared time alignment.
- [ ] Complete crosshair modes, gestures, event payloads and all public conversions.
- [ ] Complete hit testing and hover priorities, including 5.3 hit-test tolerance behavior.
- Exit gate: interaction contract matrix passes for pointer, touch, wheel, keyboard/modifier and programmatic operations.

### Phase 4  -  Complete plugin ecosystem and native rendering
- [ ] Complete primitive/custom-series extension traits and lifecycle.
- [ ] Implement all first-party plugins exported by v5.3.0.
- [ ] Complete renderer-neutral scene and wgpu backend for all built-ins and plugins.
- [ ] Validate resource lifecycle, resize, DPI and teardown.
- Exit gate: full feature visual suite passes on the native backend; plugin examples work without app-internal access.

### Phase 5  -  Full parity audit and release readiness
- [ ] Resolve every inventory row to Verified or approved documented compatibility decision.
- [ ] Run full tests, property tests, docs, architecture/security checks and cross-platform CI.
- [ ] Publish internal API documentation and extension-author guide.
- [ ] Produce a v5.3.0 parity report with links to tests/fixtures per capability.
- **Only after this phase is accepted may benchmark measurement and optimization work begin.**

## 7. Benchmark and optimization gate (explicitly deferred)

Criterion scaffolding may exist and benchmark targets may be compile-checked, but do not collect baseline numbers, claim performance improvements, or begin optimization until Phase 5 is accepted.

After the gate, performance work must be evidence-driven: establish reproducible workloads, measure CPU/GPU and allocation behavior, profile, optimize one bottleneck at a time, and rerun correctness/parity suites. Performance must never be gained by weakening feature behavior or test coverage.

## 8. Definition of Done for every parity change

- Maps to a specific v5.3.0 feature/API/behavior and inventory row.
- Has explicit ownership, invariants, lifecycle, errors and extension boundary.
- Includes unit/property/contract tests appropriate to the behavior.
- Includes numerical or visual reference fixture when externally observable.
- Does not add app/provider/UI dependencies to the core.
- Does not duplicate model state or leak backend handles through the public API.
- Updates the parity matrix only with evidence.
- Formatting, lint, docs, architecture checks and CI are green.
- No unrelated refactor, speculative optimization or benchmark claim.

## 9. Canonical references

- Frozen source: https://github.com/tradingview/lightweight-charts/tree/v5.3.0
- Frozen commit: https://github.com/tradingview/lightweight-charts/commit/0bad38a070220e6315aa779bb80483fe97cf6d1b
- Release notes: https://tradingview.github.io/lightweight-charts/docs/5.3/release-notes
- Public API source: https://github.com/tradingview/lightweight-charts/tree/v5.3.0/src/api
- Model source: https://github.com/tradingview/lightweight-charts/tree/v5.3.0/src/model
- Built-in plugins: https://github.com/tradingview/lightweight-charts/tree/v5.3.0/src/plugins
- Plugin contracts: https://tradingview.github.io/lightweight-charts/docs/plugins/intro
- Series primitives: https://tradingview.github.io/lightweight-charts/docs/plugins/series-primitives
- Price scale: https://tradingview.github.io/lightweight-charts/docs/price-scale
- Time scale: https://tradingview.github.io/lightweight-charts/docs/time-scale
