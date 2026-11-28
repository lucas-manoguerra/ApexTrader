# Registro de decisiones de arquitectura

Esta carpeta contiene decisiones técnicas permanentes o costosas de revertir.

## Formato

Cada decisión nueva usa un archivo numerado `NNNN-titulo.md` con:

1. Estado: propuesta, aceptada, reemplazada o descartada.
2. Contexto y problema.
3. Alternativas consideradas.
4. Decisión y justificación.
5. Consecuencias positivas, negativas y riesgos.
6. Condiciones para revisar la decisión.

## Índice

- [Plantilla ADR](0000-template.md)
- [ADR-0001: Prohibir comentarios en el código](0001-zero-code-comments.md)
- [ADR-0002: Arquitectura modular](0002-modular-architecture.md)
- [ADR-0003: WGPU como backend gráfico principal](0003-wgpu-rendering-backend.md)
- [ADR-0004: Modelo temporal y biblioteca de fechas](0004-time-model-and-library.md)
- [ADR-0005: Soporte desktop multiplataforma](0005-desktop-cross-platform-support.md)
- [ADR-0006: Estrategia de tipografía y renderizado de texto](0006-text-rendering-and-font-strategy.md)
- [ADR-0007: Estrategia de integración de datos de mercado de Binance](0007-binance-market-data-integration.md)
- [ADR-0008: Ejecución aislada para I/O de mercado](0008-market-io-worker-architecture.md)
- [ADR-0009: Frontera de I/O remoto con deadlines y cancelación efectiva](0009-market-io-cancellation-contract.md)

Las reglas operativas actuales están en los estándares de ingeniería y arquitectura.
