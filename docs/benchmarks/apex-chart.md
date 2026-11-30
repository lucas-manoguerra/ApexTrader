# Apex Chart benchmark strategy

## Scope

Benchmarks belong to the `apex-chart` crate and must not compile or initialize the desktop application, UI toolkit, provider adapters, or GPU backend unless a benchmark explicitly measures that backend.

The benchmark targets live entirely inside `crates/apex-chart`; they must not build the desktop binary or its UI/provider dependencies. Performance optimization work begins after the migration boundaries and public contracts are complete.

## Framework

Criterion 0.8.2 is installed as a development dependency of `apex-chart`; Cargo generated and validated the corresponding `Cargo.lock` update. The application crate has no Criterion dependency.

## Target layout

- `crates/apex-chart/benches/transforms.rs`: horizontal and vertical coordinate conversion workloads.
- `crates/apex-chart/benches/autoscale.rs`: visible-range autoscale workloads.
- `crates/apex-chart/benches/time_scale.rs`: time lookup, logical conversion, and visible-range workloads.
- `crates/apex-chart/benches/series_updates.rs`: historical upsert, realtime append, last-point replacement, and multi-series synchronization.
- `crates/apex-chart/benches/geometry.rs`: CPU scene-to-geometry workloads.
- `crates/apex-chart/benches/interaction.rs`: deterministic input and viewport interaction workloads.

Each target must measure one responsibility. GPU rendering, resource upload, and frame presentation must be measured separately from CPU model and geometry preparation.

## Workload conventions

- Current transform sizes are 1,000, 10,000, 100,000, and 500,000 points; autoscale sizes are 1,000, 10,000, and 100,000 points. Expand datasets only when the measured operation and runner can support them reliably.
- Autoscale cases include 100%, 50%, 10%, and 5% visible ranges.
- Include both dense and sparse series where relevant.
- Keep fixture/model construction outside the timed routine unless construction itself is the subject.
- Use deterministic inputs and stable identifiers.
- Include warm-up and enough samples for Criterion's statistical analysis.
- Report throughput using the actual number of points processed by the measured operation.
- Keep baseline names stable and document hardware, operating system, Rust toolchain, and benchmark command when publishing results.
- Do not infer application frame rate or end-to-end chart performance from an isolated CPU benchmark.

## Commands

The implemented crate-scoped commands are:

```sh
cargo bench -p apex-chart
cargo bench -p apex-chart --bench autoscale
cargo bench -p apex-chart --bench transforms
```

## Acceptance criteria

- Benchmark targets compile without building the desktop binary's UI and provider dependencies.
- Every benchmark is deterministic and isolates the operation under measurement.
- Criterion reports distributions and comparison against saved baselines.
- Benchmarks are not CI pass/fail performance gates until stable runners and variance limits are established.
- Performance claims require recorded measurements and environment metadata.
