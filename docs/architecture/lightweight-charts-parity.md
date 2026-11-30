# Hoja de ruta de paridad con Lightweight Charts 5.3

> **Estado actual (2026-11-30):** la extracci?n funcional del chart est? implementada en `crates/apex-chart`; `ChartModel` es el owner ?nico, la interacci?n y el hit-testing son nativos, y egui/wgpu consumen escenas y geometr?a neutrales. La PR integral es [#159](https://github.com/lucas-manoguerra/ApexTrader/pull/159) y permanece Draft hasta completar CI. Este documento conserva el an?lisis y la hoja de ruta hist?rica de paridad; el estado actual de ownership y aceptaci?n se mantiene en [apex-chart-full-migration.md](apex-chart-full-migration.md).


## Propósito y alcance

ApexTrader evolucionará hacia una reimplementación idiomática en Rust de los comportamientos y contratos observables relevantes de TradingView Lightweight Charts 5.3. La biblioteca de referencia define expectativas funcionales; no será una dependencia runtime y no se copiará su implementación TypeScript.

El chart se desarrollará como una **librería Rust interna e independiente del resto de ApexTrader**, integrada en el workspace (nombre de trabajo: `apex-chart`). No será una dependencia pública ni se publicará en crates.io. El motor gráfico objetivo es **wgpu**. El modelo de datos chart-specific, las escalas, el layout, la interacción y la preparación de escenas deben poder probarse sin inicializar GPU ni UI.

La ejecución se divide en Issues y PRs pequeñas. Esta hoja de ruta no exige paridad total en un solo ciclo y no autoriza implementar de antemano capacidades aún no priorizadas.

## Principios de arquitectura

1. **Comportamiento antes que estructura:** replicar contratos públicos observables, no la organización interna de Lightweight Charts.
2. **Separación del renderer:** reglas de tiempo, precios, series, layout e interacción no viven en shaders ni en adaptadores de UI.
3. **wgpu como destino:** la ruta de renderizado principal debe terminar en un backend wgpu real, con ciclo de vida explícito de recursos.
4. **Exactitud financiera:** no introducir pérdidas de precisión antes de la frontera visual; no sintetizar datos ausentes ni alterar su procedencia.
5. **Determinismo:** contratos geométricos, temporalidad y gestos deben tener pruebas sin depender de ventanas o GPU.
6. **Evolución medida:** no agregar crates, traits, cachés ni abstracciones por estética. Medir antes de optimizar.
7. **Paridad verificable:** cada capacidad debe tener escenarios de referencia, fixtures y criterios de aceptación propios.
8. **Librería interna:** el chart tiene crate, API pública y pruebas propias; la aplicación consume esa API y no accede a módulos internos.
9. **PRs pequeñas:** una PR implementa un contrato o una porción cohesiva, conserva compatibilidad o documenta migración y no absorbe tareas laterales.


## Frontera de la librería interna

La Issue [#106](https://github.com/lucas-manoguerra/ApexTrader/issues/106) establece la extracción progresiva del chart a un crate de workspace interno, cuyo nombre de trabajo es `apex-chart`. Es una biblioteca privada del repositorio, no una librería de terceros ni una promesa de API pública estable.

### La librería será propietaria de

- Modelo chart-specific de series y puntos, identidad y contratos temporales.
- Time scale, logical/visible ranges y conversiones de coordenadas.
- Price scales, autoscaling, formato y márgenes.
- Layout, panes y regiones geométricas.
- Interacción semántica: crosshair, hit testing, zoom, pan y eventos.
- Construcción de escena/representación intermedia.
- Backend wgpu y lifecycle de recursos gráficos, encapsulados detrás de la API.
- Tests, property tests, fixtures y benchmarks propios.

### Permanecerá fuera de la librería

- Aplicación desktop, navegación, ventanas y widgets egui/eframe.
- Proveedores HTTP/WebSocket, credenciales, exchanges y política de conexión.
- Orquestación de casos de uso de mercado, persistencia y bootstrap.
- Reglas financieras canónicas que no sean específicas de visualización.

La aplicación entrega datos chart-ready mediante contratos explícitos y consume eventos/salidas de la librería. `apex-chart` no conoce proveedores, símbolos de exchanges, clientes de red, tipos egui/eframe ni estado global de ApexTrader.

### Reglas de dependencia

```text
ApexTrader desktop application / presentation
                  │
                  ▼
          apex-chart (internal)
          ├── chart model and series
          ├── time and price scales
          ├── layout, panes and interaction
          ├── render scene/contracts
          └── wgpu backend

Market-data providers and application use cases
                  │
                  └── supply normalized/chart-ready data to the app
                      which adapts it to apex-chart's public API
```

- `apex-chart` no depende de la aplicación ni de módulos application/presentation/infrastructure.
- La API central no expone tipos egui/eframe.
- El backend wgpu está encapsulado; los contratos puros se prueban sin GPU.
- La UI depende de `apex-chart`, nunca al revés.
- No dividir anticipadamente en varios crates internos sin una frontera de ownership demostrable.
- La extracción será incremental, preservando comportamiento y pruebas; no se moverá todo el código en una sola PR.

## Auditoría de la base actual

Auditoría estática de `main`, 2026-11-28. Describe lo observado en los módulos inspeccionados; no sustituye una auditoría exhaustiva de cada flujo.

| Área | Evidencia actual | Evaluación inicial |
|---|---|---|
| Geometría y coordenadas | `src/chart/coordinate.rs`, `layout/mod.rs`, `domain/transforms` | Parcial. Hay conversiones y pruebas round-trip; el contrato temporal y espacial aún está ligado al viewport/índice actual. |
| Time scale | `apex-chart::TimeScale` con timestamps ordenados, deduplicados, logical index y rangos temporales; `ChartState` aún mantiene su integración legacy | Parcial. La escala compartida reúne timestamps de múltiples series y permite conversiones tiempo ↔ índice lógico; faltan integración en `ChartState`, visible range/spacing/offset completos y conversión integral a píxel. |
| Series | `apex-chart` contiene `SeriesId`, `CandlestickPoint`, `CandlestickSeries` y `SeriesCollection`; `ChartState` todavía usa `Vec<ChartDataPoint>` | Parcial. Existe modelo tipado de candlesticks y registro multi-serie con time scale compartida. Falta integrar la app, definir identidad de instrumento y preservar volumen sin duplicar ownership; otros tipos de series siguen fuera de alcance. |
| Price scales | Capacidades en `Viewport` y formato de etiquetas | Parcial. Hay inversión, porcentaje y precisión; falta un subsistema independiente con múltiples escalas, overlays y autoscaling por serie. |
| Layout y panes | `ChartLayout` contiene plot, ejes, volumen y `additional_panes` | Parcial. Los invariantes geométricos fueron reforzados en PR #98; el cálculo actual deja `additional_panes` vacío. |
| Interacción | `crosshair.rs`, `hit_testing`, `interaction` | Parcial. Crosshair, hit testing, zoom y pan existen; falta completar contratos sobre logical range, eventos y sincronización. |
| Escena de render | `src/renderer/ir.rs`, `ChartScene`, geometría | Parcial. Existe representación intermedia backend-neutral y construcción de geometría. |
| Backend wgpu | `wgpu_callback.rs`, `chart.wgsl`, `create_renderer` | Incompleto. La factoría actual devuelve `EguiPainterChartRenderer` aun con target format disponible; no declarar wgpu como backend de chart terminado. |
| Primitives/extensión | No se identificó un contrato general equivalente | Ausente/no auditado. Diseñar después de estabilizar escena, series y panes. |
| Validación visual | CI multiplataforma y pruebas unitarias/property existentes | Parcial. Faltan escenarios de paridad visual reproducibles y una matriz de resultados contra la referencia. |

## Matriz de paridad y trabajo rastreable

Los estados describen la base observada, no la prioridad final ni una promesa de equivalencia total.

| Dominio de referencia | Estado ApexTrader | Trabajo rastreable |
|---|---|---|
| Frontera de librería interna | Crate `apex-chart` creado; geometría, modelo temporal, candlesticks y colección multi-serie extraídos incrementalmente | En progreso: [#106](https://github.com/lucas-manoguerra/ApexTrader/issues/106) |
| Layout y regiones | Parcial | [#28](https://github.com/lucas-manoguerra/ApexTrader/issues/28) |
| Time scale y logical range | Parcial/insuficiente | [#100](https://github.com/lucas-manoguerra/ApexTrader/issues/100) |
| Modelo de series y datos temporales | Parcial | [#101](https://github.com/lucas-manoguerra/ApexTrader/issues/101) |
| Price scales y autoscaling | Parcial | [#102](https://github.com/lucas-manoguerra/ApexTrader/issues/102) |
| Crosshair, zoom, pan y eventos | Parcial | [#103](https://github.com/lucas-manoguerra/ApexTrader/issues/103) |
| Panes múltiples | Base geométrica parcial; composición ausente | [#104](https://github.com/lucas-manoguerra/ApexTrader/issues/104) |
| Backend wgpu y primitives | Incompleto | [#105](https://github.com/lucas-manoguerra/ApexTrader/issues/105) |
| Transporte realtime cancelable | Infraestructura parcial; cancelación efectiva en transporte pendiente | [#34](https://github.com/lucas-manoguerra/ApexTrader/issues/34) |

## Secuencia de implementación y dependencias

```text
#99 Roadmap de paridad
  └─ #106 Extracción de apex-chart como crate interno
       └─ #28 Layout y regiones
       └─ #100 Time scale y logical range
            └─ #101 Modelo de series
                 ├─ #102 Price scales
                 │    └─ #103 Interacción completa
                 │         └─ #104 Panes múltiples
                 │              └─ #105 Backend wgpu y primitives
                 └──────────────────────────────────────────────┘

#34 Cancelación efectiva de I/O ──> habilita proveedores remotos fiables
#81 Binance Spot ────────────────> permanece bloqueada por #34 y ADR-0007
```

La extracción #106 ya tiene una primera frontera funcional: el workspace contiene `apex-chart`, con geometría/layout, `TimePoint`/`TimeScale`, modelo tipado de candlesticks y colección multi-serie con escala temporal compartida (PRs #107, #108, #109 y #111). La aplicación todavía conserva `ChartState` y `ChartDataPoint` legacy; no se considera completada la integración de la librería ni la migración del estado. El orden es una guía de dependencias técnicas, no obliga a esperar si una PR aislada puede aportar pruebas o reducir riesgo sin anticipar contratos inestables. El trabajo de #34 es una dependencia de infraestructura de mercado, no una etapa de rendering.

## Progreso de extracción

| PR | Resultado integrado en `main` | Límite que permanece |
|---|---|---|
| [#107](https://github.com/lucas-manoguerra/ApexTrader/pull/107) | Crate `apex-chart`, workspace Cargo y geometría pura de layout | La aplicación conserva reexports compatibles y ownership legacy. |
| [#108](https://github.com/lucas-manoguerra/ApexTrader/pull/108) | `TimePoint` y `TimeScale` dentro del crate, con pruebas | La integración de `ChartState` sigue en la aplicación. |
| [#109](https://github.com/lucas-manoguerra/ApexTrader/pull/109) | `SeriesId`, `CandlestickPoint` y `CandlestickSeries` con validación OHLC y operaciones deterministas | No implementa otros tipos de series ni identidad completa de instrumento/venue/sesión. |
| [#111](https://github.com/lucas-manoguerra/ApexTrader/pull/111) | `SeriesCollection` con identidad única y unión temporal compartida entre series | No migra `ChartState` ni resuelve todavía el modelo de volumen. |

Todas estas PRs se integraron con CI multiplataforma aprobado. La siguiente integración debe definir cómo adaptar OHLCV de la aplicación al modelo chart-specific sin pérdida de volumen ni doble ownership; no debe introducir una segunda fuente de verdad temporal.

## Contratos por etapa

### 1. Layout y geometría

- Regiones finitas, válidas, contenidas, alineadas y sin solapamiento.
- Mínimos explícitos y resultado definido cuando el espacio no alcanza.
- Medición de etiquetas y ejes en vez de dimensiones mágicas como contrato permanente.
- Escenarios visuales fijos para ventanas pequeñas, medianas y grandes.

### 2. Time scale

- Tiempo, índice lógico y coordenada con conversiones bidireccionales.
- Logical range fraccional y visible range estricto de puntos temporales existentes.
- Bar spacing, right offset, fit-content, límites y comportamiento de datos vacíos.
- Timestamps duplicados, huecos y puntos fuera de rango con política explícita.
- La conversión exacta tiempo→índice solo acepta timestamps presentes; la búsqueda nearest es explícita y selecciona el siguiente punto disponible, con clipping en los extremos.
- La conversión de coordenada→tiempo selecciona el índice lógico entero superior; nunca presenta un timestamp interpolado como si fuera un punto real.
- El rango lógico conserva sus extremos fraccionales. El rango temporal visible usa límites estrictos de barras (floor del extremo izquierdo y ceil del derecho), recortados al dominio temporal existente.
- La interpolación entre timestamps queda disponible únicamente mediante operaciones nombradas explícitamente como interpolación y no sustituye las conversiones de la API de referencia.
- Referencia de comportamiento: [Lightweight Charts 5.3.0 time-scale.ts](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/time-scale.ts), [time-scale-visible-range.ts](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/model/time-scale-visible-range.ts) y [API ITimeScaleApi](https://github.com/tradingview/lightweight-charts/blob/v5.3.0/src/api/itime-scale-api.ts).

### 3. Series y datos

- Identidad estable de serie e instrumento.
- Política determinista de orden, duplicados, reemplazo, append y actualización.
- Separación entre datos normalizados, modelo de serie y proyección visual.
- Candlestick primero; otros tipos se incorporan solo con alcance y criterios propios.

### 4. Price scales

- Escalas independientes y asignación izquierda/derecha/overlay.
- Autoscaling, márgenes, rangos explícitos, inversión y formatos.
- Modos lineal y porcentaje; logarítmico cuando sus restricciones estén definidas.
- Tests de extremos, rangos degenerados, valores negativos y series superpuestas.

### 5. Interacción

- Crosshair y hit testing definidos en coordenadas de chart.
- Zoom y pan anclados al cursor y coherentes con cada región.
- Eventos semánticos y límites del viewport.
- Invariantes de anclaje y ausencia de saltos demostradas con tests.

### 6. Panes

- Identidad, orden, altura y resize.
- Series y price scales asignadas por pane.
- Time scale compartida con alineación geométrica.
- Comportamiento definido para panes vacíos y dimensiones insuficientes.

### 7. Rendering y extensibilidad

- Flujo real de escena a backend wgpu, no solo disponibilidad de callback/shader.
- Recursos GPU con ownership y lifecycle explícitos.
- Escena y geometría testeables sin GPU.
- Invalidación/caché solo con evidencia de profiling.
- Primitives/overlays mediante contratos mínimos; texto GPU se evalúa con prototipo medido.


## Migración del viewport horizontal: #128

La paridad de la escala temporal horizontal se implementará en dos entregas coordinadas para evitar una transición parcial que desincronice dibujo, cursor e interacción.

- [#129 — Contrato canónico `barSpacing` + `rightOffset`](https://github.com/lucas-manoguerra/ApexTrader/issues/129): modelo puro dentro de `apex-chart`, conversiones con índice base explícito, zoom anclado, pan, fit y rangos visibles.
- [#130 — Migración de consumidores](https://github.com/lucas-manoguerra/ApexTrader/issues/130): integración de `Viewport`, renderer IR, painter, crosshair, hit-testing, interacción, resize y seguimiento realtime.
- [#128 — Issue coordinadora](https://github.com/lucas-manoguerra/ApexTrader/issues/128): mantiene el objetivo global y sus criterios de paridad.

El estado horizontal tendrá una única fuente de verdad basada en `barSpacing` y `rightOffset`. Las conversiones recibirán el último índice lógico disponible y el ancho del panel; no se mantendrá una representación center-relative paralela. El resize predeterminado conservará el spacing y anclará el borde derecho; el modo alternativo conservará el rango lógico visible. El incremento de zoom de producto `zoom_step = 0.08` seguirá siendo configurable y separado de los límites de spacing.

## Protocolo de comparación con Lightweight Charts

Para cada contrato que se implemente:

1. Seleccionar un comportamiento documentado de Lightweight Charts 5.3.
2. Registrar entradas, opciones, datos y dimensiones del escenario.
3. Crear fixture reproducible para ApexTrader y un escenario equivalente de referencia.
4. Comparar resultados numéricos/geométricos cuando sea posible.
5. Comparar capturas para comportamiento visual, anotando diferencias aceptadas.
6. Incorporar regresión automatizada para el contrato estable.
7. Registrar diferencias no cubiertas como Issues; no ocultarlas mediante snapshots actualizados sin revisión.

La referencia no implica igualdad píxel a píxel entre tecnologías de render distintas. La prioridad es equivalencia funcional, geométrica y de interacción; las diferencias de rasterización deben documentarse.

## Definition of Done para cada PR

- Issue y alcance explícitos; dependencias actualizadas.
- Cambio cohesivo, sin refactorizaciones ajenas al objetivo.
- Ownership, invariantes, errores y lifecycle claros.
- Tests unitarios y property tests proporcionales al riesgo.
- Fixtures o evidencia visual cuando el contrato sea observable.
- CI multiplataforma verde y validaciones pertinentes ejecutadas.
- Sin comentarios en código, Rustdoc, TODO/FIXME ni código comentado.
- Documentación actualizada solo en la fuente canónica afectada.
- La matriz de paridad cambia de estado únicamente cuando existe evidencia.

## Fuera de alcance de esta hoja de ruta

No incluye por defecto indicadores técnicos, trading/órdenes, backtesting, sincronización multi-chart, dashboards, proveedor Binance, persistencia de workspace ni selección de librería de texto. Esas capacidades requerirán decisiones y Issues separadas cuando exista una necesidad concreta.

## Referencias oficiales

- [Repositorio Lightweight Charts](https://github.com/tradingview/lightweight-charts)
- [Time scale](https://tradingview.github.io/lightweight-charts/docs/time-scale)
- [Price scale](https://tradingview.github.io/lightweight-charts/docs/price-scale)
- [Panes](https://tradingview.github.io/lightweight-charts/tutorials/how_to/panes)
- [Plugins y primitives](https://tradingview.github.io/lightweight-charts/docs/plugins/intro)
- [Release notes](https://tradingview.github.io/lightweight-charts/docs/release-notes)


## Contratos de interacción extraídos

Los tipos neutrales de eventos de puntero, scroll, modificadores, resultados y opciones de interacción residen en `apex-chart::interaction`. El adaptador egui traduce entradas de plataforma a estos contratos. El controlador de gestos continúa temporalmente en la aplicación porque todavía opera sobre el `Viewport` legacy; su migración requiere trasladar o reemplazar esa dependencia sin duplicar estado temporal/espacial. Las rutas `src/chart/interaction/events.rs` y `options.rs` se conservan como reexports transitorios para compatibilidad interna.

La estrategia y estructura objetivo de benchmarks del crate están documentadas en [docs/benchmarks/apex-chart.md](../benchmarks/apex-chart.md). Criterion se incorporará con una actualización de `Cargo.lock` generada por Cargo, no editada manualmente, una vez cerrada la migración funcional del crate.
