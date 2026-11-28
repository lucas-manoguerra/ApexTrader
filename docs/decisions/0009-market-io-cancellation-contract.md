# ADR-0009: Frontera de I/O remoto con deadlines y cancelación efectiva

## Estado

Aceptada. Autoriza la implementación del contrato de I/O descrito en esta ADR dentro de la Issue #34. No autoriza integrar Binance, credenciales privadas ni envío de órdenes.

## Contexto

ADR-0008 estableció workers dedicados con `std::thread`, canales/mailboxes acotados y cancelación cooperativa. Esa decisión resuelve la separación respecto del hilo UI, pero no puede interrumpir una llamada síncrona bloqueada.

El contrato actual de `MarketDataProvider::fetch_candles_cancellable` y `RealtimeMarketDataProvider::next_update_cancellable` comprueba `CancellationToken` antes y después de invocar los métodos legacy. Si el método queda bloqueado en I/O, la cancelación solo se observa cuando retorna. El reaper de `Drop` evita bloquear al llamador, pero no garantiza que el thread termine.

ADR-0007 condiciona cualquier provider remoto a timeouts finitos y cancelación efectiva durante I/O. Esta ADR especifica cómo satisfacer esa condición sin trasladar red, runtime ni estado mutable del gráfico a UI/dominio.

## Alternativas consideradas

### A. Mantener transporte síncrono con timeouts

Usar clientes HTTP y WebSocket bloqueantes con timeouts finitos de connect/read/write, polling del token entre operaciones y cierre explícito del socket.

**Ventajas**
- Conserva el modelo de threads de ADR-0008 sin runtime async.
- Es sencillo de razonar para una petición HTTP individual.
- Puede ser suficiente si el transporte permite configurar timeouts y cierre fiable en todas las fases.

**Desventajas**
- La cancelación queda limitada por el timeout de la operación bloqueante; no es inmediata.
- Resolver DNS, handshake, lectura, escritura y cierre tienen fases y garantías distintas según la biblioteca.
- Interrumpir desde otro thread mediante cierre del socket puede depender del sistema operativo y del wrapper.
- Es fácil declarar cobertura incompleta si una fase no admite deadline propio.

### B. Runtime async dedicado dentro de cada worker de I/O

Mantener los workers/threads de ADR-0008 como frontera de aplicación, pero ejecutar las operaciones remotas como futures dentro de un runtime Tokio de hilo actual (current-thread), propiedad del worker. Usar clientes async para HTTP y WebSocket; seleccionar entre operación, cancelación y deadline. El runtime no se comparte con UI y no se crea por cada request.

**Ventajas**
- El future de una lectura puede descartarse al cancelar, sin esperar a que el socket entregue otro mensaje.
- Los deadlines pueden abarcar connect/handshake, request/response y operaciones de stream.
- Mantiene la arquitectura externa de workers, mailbox y mensajes inmutables.
- Permite reutilizar el ecosistema Tokio para HTTP y WebSocket.

**Desventajas**
- Añade Tokio y adaptadores async como dependencias de infraestructura.
- Hay que definir ownership y cierre del runtime, clientes, streams y tareas.
- Cancelar un future no implica que cualquier operación auxiliar del sistema operativo desaparezca instantáneamente; se requieren límites y pruebas de recursos.
- Las escrituras WebSocket pueden no ser cancel-safe. Ante cancelación durante escritura, se debe abandonar y descartar la conexión completa, no reutilizar el sink.

### C. Runtime global compartido por toda la aplicación

Crear un runtime Tokio global y enviarle tareas desde UI y workers.

Se descarta para esta etapa: amplía el ownership del runtime a bootstrap/aplicación, aumenta el acoplamiento y no aporta una ventaja necesaria frente a un runtime confinado al worker que ya posee el ciclo de vida del provider.

## Decisión propuesta

Adoptar la alternativa B para los futuros adaptadores de red, manteniendo intacta la frontera exterior de ADR-0008. La implementación queda acotada a la Issue #34 y debe satisfacer las pruebas de aceptación de esta ADR antes de habilitar cualquier provider remoto.

### Ownership y responsabilidades

- **UI / aplicación:** conserva propiedad exclusiva de `ChartState`; envía solicitudes y drena mensajes sin espera bloqueante.
- **Worker de mercado:** conserva el ciclo de vida de la sesión, el provider, el runtime de hilo actual y los clientes/conexiones pertenecientes a esa sesión.
- **Infraestructura de transporte:** implementa REST/WebSocket, deadlines, cancelación, parseo DTO y cierre. Es el único lugar que conoce Tokio, reqwest, tungstenite o payloads del exchange.
- **Dominio de mercado:** conserva símbolos/series, velas, validaciones y errores neutrales. No depende de Tokio, HTTP, WebSocket ni DTOs externos.
- **Mailbox:** recibe mensajes inmutables y acotados. Nunca contiene referencias mutables a `ChartState`.

No crear un runtime por mensaje/request ni usar un runtime global accesible desde la UI. Un runtime current-thread se construye una vez dentro del thread dedicado que ya ejecuta el worker y se destruye al finalizar el ciclo de vida de ese worker.

### Contrato de operaciones

Cada operación de transporte debe recibir un deadline absoluto o un timeout derivado de una política central configurable. Los límites deben ser finitos y explícitos para:

1. Resolución/conexión TCP y TLS.
2. Handshake HTTP/WebSocket.
3. Envío de request y recepción de headers/body HTTP.
4. Lectura del siguiente mensaje WebSocket.
5. Escritura de mensajes de control/subscripción.
6. Cierre ordenado de stream/socket.

El timeout total de operación limita el tiempo completo, además de los límites por fase. No depender únicamente de timeouts de lectura inactiva: un servidor que envía bytes lentamente no debe extender indefinidamente una operación.

El worker selecciona entre el future de I/O, la señal async de cancelación y el deadline. La cancelación debe abandonar el future activo y comenzar el cierre/descartado del recurso. Si la cancelación ocurre durante una escritura WebSocket, descartar la conexión y crear una sesión nueva; no continuar usando un sink cuyo estado tras cancelar la escritura sea incierto.

#### Contrato de señalización de cancelación

El `CancellationToken` actual de `market` es un `AtomicBool`: permite consultar estado, pero no despierta un future suspendido. **No** se debe usar directamente como rama de `select!`, ni envolverlo en un bucle de polling para simular cancelación async.

La implementación debe introducir un control de cancelación de sesión en la capa de aplicación/worker que señalice, en una misma transición, (a) el token cooperativo existente para código síncrono y (b) una primitiva notificable compatible con el runtime para operaciones async. La primitiva async (por ejemplo, un token de cancelación de `tokio-util` o una abstracción equivalente) y sus tipos permanecen en infraestructura; no se exportan a dominio ni a UI. El worker es propietario de ambas señales y las entrega al adaptador de transporte mediante un puerto interno.

El contrato debe garantizar:
- Cancelar antes de que la operación registre su waiter sigue produciendo cancelación inmediata al iniciar la operación.
- Cancelar mientras HTTP/WebSocket está suspendido despierta la rama de cancelación sin esperar tráfico de red ni un intervalo de polling.
- Cancelación concurrente con el registro del waiter no se pierde (no hay lost wakeup).
- La señal se propaga a todas las operaciones/tareas de la misma sesión y no puede cancelar otra generación.
- No se crean threads de monitor ni tareas de polling por conexión para traducir el booleano a una señal async.
- Los adaptadores convierten la cancelación a `MarketError::Cancelled`/resultado neutral; ningún tipo Tokio cruza el límite de infraestructura.

El punto de señalización debe ser el mismo que hoy cancela la sesión activa al cambiar símbolo/timeframe o apagar el worker. Por ello, la implementación puede requerir evolucionar el tipo interno que almacena `WorkerState.active`; no debe añadir dependencias de Tokio a `market::cancellation` ni hacer que UI conozca la señal async.

Los futures/tareas de una sesión no pueden publicar resultados después de su cancelación. Cada resultado conserva `session_id`/generación; el consumidor sigue validando identidad como defensa adicional.

### Política de cierre

- Cambio de símbolo/timeframe/mercado: cancelar la sesión anterior, cerrar su mailbox/salida y crear una sesión nueva.
- Error de transporte: publicar un error neutral, descartar el recurso roto y dejar que la política de reconexión del worker decida cuándo crear otra sesión.
- Shutdown: señalizar cancelación, detener nuevas operaciones, cerrar/destruir streams y clientes, esperar el fin del future dentro del worker y finalmente destruir el runtime.
- Drop de UI: nunca ejecutar join ni esperar un deadline de red. Delegar el cierre al worker/reaper existente; la terminación del transporte debe estar acotada por deadlines y cancelación, no por una espera en UI.
- No usar `spawn_blocking` para sockets/HTTP de larga vida. Si una biblioteca exige una operación bloqueante, deberá tener timeout finito y aislamiento explícito; no se considerará cancelable solo por abortar el future que la espera.

### Errores neutrales

El borde de infraestructura traduce timeout, cancelación, conexión cerrada, protocolo inválido y rate limit a categorías de error del dominio/aplicación sin filtrar tipos de biblioteca. La cancelación solicitada no debe mostrarse como fallo de proveedor. Los errores deben conservar contexto seguro (fase y causa resumida), sin credenciales ni URLs firmadas.

## Pruebas de aceptación requeridas para #34

Las pruebas usarán servidores HTTP/WebSocket locales controlados; CI no dependerá de Binance ni de Internet pública. Los límites temporales tendrán margen explícito para evitar flakiness, y cada test verificará tanto el resultado observable como la liberación de recursos.

1. **HTTP sin respuesta:** servidor acepta conexión y no envía headers; el request termina por deadline finito.
2. **HTTP body detenido:** servidor envía headers/parcial body y se detiene; el deadline total vence aunque haya actividad parcial.
3. **Cancelación HTTP en curso:** cancelar durante espera de headers/body termina la tarea dentro del presupuesto de cancelación y no publica respuesta tardía.
4. **Connect/handshake:** servidor TCP que no completa handshake o WebSocket handshake queda limitado por deadline; la cancelación de sesión abandona el intento.
5. **Lectura WebSocket pendiente:** con conexión establecida y sin mensajes entrantes, cancelar termina la lectura dentro del presupuesto y cierra la sesión.
6. **Escritura WebSocket:** cancelar durante una escritura controlada descarta la conexión completa; nunca se reutiliza el sink.
7. **Shutdown/drop:** la UI retorna inmediatamente; el worker completa cierre dentro del límite configurado y no deja tareas/socket vivos.
8. **Sesión obsoleta:** resultados/eventos posteriores a cancelar una generación no alcanzan mailbox/UI.
9. **Backpressure/error:** mailbox llena, cancelación y error simultáneos no bloquean UI ni pierden silenciosamente cierres de vela.
10. **Cross-platform:** ejecutar el contrato de transporte en Windows, macOS y Linux.

Las pruebas deben incluir un límite máximo medido para cada caso y comprobar que el servidor detecta cierre del peer cuando la plataforma lo permita. Un test que solo comprueba que `Drop` retorna no demuestra cancelación de I/O.

## Consecuencias

### Positivas esperadas
- Se mantiene la separación de responsabilidades y el ownership de ADR-0008.
- El transporte tiene deadlines y un mecanismo real para abandonar operaciones async pendientes.
- Los errores y DTOs externos quedan confinados a infraestructura.
- La UI no espera por operaciones de red ni por el cierre de sockets.

### Costes y riesgos
- Se agregan dependencias de runtime y clientes async en infraestructura como consecuencia de esta decisión.
- Deben probarse diferencias de cancelación y cierre entre HTTP, TLS y WebSocket.
- La cancelación de un future no prueba por sí sola que el sistema operativo haya liberado todos los recursos; las pruebas deben observar cierre y ausencia de tareas retenidas.
- Los límites de tiempo deben calibrarse para latencia real y no confundirse con política de reintentos/backoff.

## Condiciones de revisión

Revisar si una biblioteca síncrona demuestra mediante pruebas equivalentes deadlines por fase, interrupción durante I/O y cierre fiable en las tres plataformas, sin introducir complejidad mayor.

Esta decisión no autoriza integrar Binance. El provider Spot sigue bloqueado hasta implementar los adaptadores de transporte y pasar los tests de aceptación anteriores. No autoriza credenciales privadas, órdenes ni I/O en UI.
