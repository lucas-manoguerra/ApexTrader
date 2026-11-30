# Arquitectura

## Propósito

ApexTrader se organiza alrededor de responsabilidades independientes. La arquitectura debe permitir reemplazar infraestructura, incorporar fuentes de mercado y ampliar capacidades sin propagar detalles técnicos por todo el sistema.

## Capas y responsabilidades

### Dominio

Define conceptos, invariantes y reglas de negocio. No depende de frameworks de UI, APIs de sistema operativo, proveedores externos ni backends de renderizado.

### Aplicación

Orquesta casos de uso y coordina puertos del dominio con adaptadores de infraestructura. No debe absorber reglas de negocio que pertenecen al dominio.

### Mercado

Aísla la adquisición, normalización y validación de datos externos. Los formatos de proveedores no deben filtrarse a través de los límites de aplicación y dominio.

### Gráficos

La biblioteca interna crates/apex-chart es una reimplementación Rust nativa cuyo objetivo normativo es la paridad funcional completa con TradingView Lightweight Charts v5.3.0. La extracción arquitectónica está mergeada; la paridad de funcionalidades sigue en desarrollo. La matriz y el alcance completos están en [lightweight-charts-parity.md](lightweight-charts-parity.md).

### Renderizador

Convierte una representación visual estable en operaciones específicas del backend. El backend no define reglas de negocio ni modifica el estado del dominio.

### Infraestructura y presentación

La UI, ventanas, GPU, logging y proveedores concretos son detalles reemplazables. Deben conectarse mediante interfaces explícitas y permanecer fuera del dominio.

La matriz de ownership y las pruebas de responsabilidad por componente están definidas en [component-ownership.md](component-ownership.md). Ese documento es la referencia para asignar una única capacidad cohesiva a cada componente y delimitar lo que no debe hacer.

## Reglas de dependencia

1. El dominio no depende de capas externas.
2. Las capas externas dependen de contratos estables definidos hacia el interior.
3. Los datos externos se validan en el límite de entrada.
4. `ChartScene` y `RenderLayer` desacoplan la escena sem?ntica de los backends de dibujo.
5. No se permiten ciclos de dependencias.
6. No se extraen crates por razones cosméticas; cada crate debe justificar una frontera real.

## Estado conocido

La base contiene la frontera independiente apex-chart y adaptadores egui/wgpu. La extracción no implica paridad funcional completa. El estado de extracción está en [apex-chart-full-migration.md](apex-chart-full-migration.md); el objetivo, inventario y aceptación de paridad v5.3.0 están en [lightweight-charts-parity.md](lightweight-charts-parity.md).

## Evolución

Toda modificación de límites debe incluir análisis de dependencias, impacto en tests, costo de compilación y consecuencias sobre APIs públicas. Las decisiones significativas se registran como ADR.
