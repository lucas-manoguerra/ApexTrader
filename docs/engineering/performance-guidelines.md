# Directrices de rendimiento

## Filosofía

**No optimices por intuición. Medí, identificá el cuello de botella y optimizá.**

## Tres principios

1. No introduzcas optimizaciones sin evidencia.
2. No sacrifiques claridad por microoptimizaciones irrelevantes.
3. No permitas que una decisión de arquitectura impida alcanzar los objetivos de rendimiento.

## Áreas de vigilancia

| Área | Qué vigilamos |
|------|---------------|
| CPU | Costo de cálculos y procesamiento |
| RAM | Asignaciones, copias y estructuras de datos |
| GPU | Transferencias, buffers, shaders y draw calls |
| Concurrencia | Contención, bloqueos y sincronización |
| Market Data | Throughput, latencia y pérdida de eventos |
| Chart Engine | Cantidad de datos y geometría procesada |
| Indicadores | Cálculo incremental y reutilización de resultados |

## Benchmarks y l?nea base

El repositorio mantiene benchmarks Criterion sobre las APIs nativas de `apex-chart`:

- `crates/apex-chart/benches/transforms.rs`: conversiones de coordenadas con `HorizontalViewport` y `VerticalViewport`.
- `crates/apex-chart/benches/autoscale.rs`: autoscale por escala y rango visible, con distintas cantidades de datos y fracciones visibles.

Los dos targets compilan, pero todav?a no existe una l?nea base de rendimiento medida. Durante la migraci?n no ejecutes benchmarks ni afirmes mejoras de rendimiento. Una vez completada y validada la migraci?n, establec? una l?nea base reproducible en release con:

```sh
cargo bench -p apex-chart --bench transforms
cargo bench -p apex-chart --bench autoscale
```

Compar? cambios posteriores con esa l?nea base; no uses los n?meros de builds debug como evidencia de rendimiento.

## Profiling

- Usá `cargo flamegraph` o el profiler de Windows (PerfView / Visual Studio Profiler) para identificar puntos calientes reales.
- El profiling se ejecuta sobre builds de release (`--release`) para que los números sean representativos.
- No perfiles en debug: el código no optimizado distorsiona los resultados.

## Ejemplo

Si querés representar cientos de miles de velas, no redibujees innecesariamente toda la geometría cada vez que se mueve el cursor. Eso se resuelve con arquitectura, estructuras de datos y estrategias de renderizado, no solo escribiendo código más rápido.

## Cuándo medir

- Antes de cualquier cambio que afirme mejorar el rendimiento.
- Cuando un usuario reporta lentitud.
- Cuando se añade una nueva fuente de datos o indicador.
- Antes y después de cambiar el backend de renderizado (glow → wgpu).
