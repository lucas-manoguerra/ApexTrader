# Apex Chart benchmark strategy

## Scope

Benchmarks belong to the `apex-chart` crate and must not compile or initialize the desktop application, UI toolkit, provider adapters, or GPU backend unless a benchmark explicitly measures that backend.

Benchmark infrastructure is prepared independently from the current chart-library migration. Performance optimization work begins after the migration boundaries and public contracts are complete.

## Framework

Criterion is the planned benchmark harness. It will be added as a development dependency of `apex-chart` together with the corresponding reproducible `Cargo.lock` update. The dependency is intentionally not introduced until the lockfile can be generated and validated by Cargo; lockfile contents must not be hand-authored.

## Target layout

- `crates/apex-chart/benches/autoscale.rs`: autoscale workloads.
- `crates/apex-chart/benches/time_scale.rs`: time lookup, logical conversion, and visible-range workloads.
- `crates/apex-chart/benches/series_updates.rs`: historical upsert, realtime append, last-point replacement, and multi-series synchronization.
- `crates/apex-chart/benches/geometry.rs`: CPU scene-to-geometry workloads.
- `crates/apex-chart/benches/interaction.rs`: deterministic input and viewport interaction workloads.

Each target must measure one responsibility. GPU rendering, resource upload, and frame presentation must be measured separately from CPU model and geometry preparation.

## Workload conventions

- Include 100,000, 500,000, and 1,000,000 point datasets where the operation supports those sizes.
- Autoscale cases include 100%, 50%, 10%, and 5% visible ranges.
- Include both dense and sparse series where relevant.
- Keep fixture/model construction outside the timed routine unless construction itself is the subject.
- Use deterministic inputs and stable identifiers.
- Include warm-up and enough samples for Criterion's statistical analysis.
- Report throughput using the actual number of points processed by the measured operation.
- Keep baseline names stable and document hardware, operating system, Rust toolchain, and benchmark command when publishing results.
- Do not infer application frame rate or end-to-end chart performance from an isolated CPU benchmark.

## Commands

The intended crate-scoped commands after Criterion is added are:

```sh
cargo bench -p apex-chart
cargo bench -p apex-chart --bench autoscale
cargo bench -p apex-chart --bench time_scale
cargo bench -p apex-chart --bench series_updates
cargo bench -p apex-chart --bench geometry
cargo bench -p apex-chart --bench interaction
```

## Acceptance criteria

- Benchmark targets compile without building the desktop binary's UI and provider dependencies.
- Every benchmark is deterministic and isolates the operation under measurement.
- Criterion reports distributions and comparison against saved baselines.
- Benchmarks are not CI pass/fail performance gates until stable runners and variance limits are established.
- Performance claims require recorded measurements and environment metadata.
