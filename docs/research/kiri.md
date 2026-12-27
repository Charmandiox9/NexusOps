# Auditoría técnica de Kiri para NexusOps

**Recomendación pendiente de aprobación.** Conservar Kiri como motor externo y probar un cliente de Docker Engine API común a Docker y Kiri. Empezar por lectura. Dejar la gestión del ciclo de vida del motor en manos de Kiri. El primer objetivo es poder consultar un proyecto sin abrir la ventana de Kiri.

## Alcance y evidencia

| Entorno | Fuente inspeccionada | Evidencia de ejecución |
| --- | --- | --- |
| Kubuntu | [v0.3.0](https://github.com/libracoder/kiri/tree/dbaa28c4ed0d5e0bd327ca264794930d27360e0e) | El usuario consultó versión y listado mediante Docker CLI. El contexto kiri devolvió 22 contenedores en total y default devolvió 0. |
| Windows | [v0.3.3](https://github.com/libracoder/kiri/tree/d6518b5b234332e66c26d52821fa0e3134073ee3) | CLI y contexto instalados. El canal de Kiri no estaba presente durante esta revisión. |

Las etiquetas corresponden a las versiones de CLI observadas. No se cotejaron binarios con el código fuente. La revisión fue estática, sin compilar Kiri, iniciar motores ni ejecutar su suite. Solo las dos operaciones indicadas tienen evidencia funcional en Kubuntu. Véanse [inventario y comandos](docker.md).

## ¿Puede funcionar sin la ventana?

**Kubuntu, sí por diseño.** La [unidad de v0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/packaging/linux/kiri.service) ejecuta `/usr/bin/kiri daemon` por separado. El destino observado es `unix:///run/kiri/docker.sock`. La unidad puede crear un enlace desde `/run/docker.sock` si está libre. Dos nombres de contexto no garantizan dos motores distintos. Para sockets locales, comprobar el destino resuelto y detectar alias antes de contar motores. No modificar enlaces, grupos ni permisos.

**Windows, con un proceso auxiliar.** En [main.rs de v0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri-win/src/main.rs#L241-L307), `kiri-win --background` inicia la bandeja y, tras la configuración inicial, puede trabajar sin cargar la página. También pone en marcha el servidor del canal, puertos y DNS. El [puente](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri-win/src/serve.rs) comunica `npipe:////./pipe/kiri` con WSL 2. Arrancar en segundo plano puede iniciar el motor. Ocultar la ventana y terminar el proceso tienen efectos distintos. No se ha validado una vía equivalente sin ese proceso.

Para NexusOps, separar contexto configurado, canal presente y API operativa. No lanzar Kiri al explorar contextos. Si el usuario lo detuvo, respetar su decisión. Cuando falle la conexión, ofrecer reintento en el mismo destino.

## Contrato externo y cobertura

Comparación de los manejadores [API 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/src/daemon/api.rs), [API 0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/daemon/api.rs), [operaciones 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/src/daemon/ops.rs) y [operaciones 0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/daemon/ops.rs). La presencia de una ruta permite diseñar una prueba. No garantiza que todos los campos, filtros y errores coincidan con Docker.

| Función | Rutas presentes en ambas versiones | Criterio para NexusOps |
| --- | --- | --- |
| Versión | GET /version | Ambas anuncian Engine 27.5.1, API 1.47 y mínima 1.24. Negociar por conexión. No identificar el producto a partir de 27.5.1. |
| Inventario | GET /containers/json?all=1 | Comparar IDs completos con la CLI. Admitir motores vacíos y recursos sin etiquetas Compose. |
| Detalle | GET /containers/{id}/json | Comprobar puertos y State.Health. Distinguir ausencia de healthcheck de estado saludable. |
| Logs | GET /containers/{id}/logs | Solicitar stdout o stderr, limitar tail, probar follow y cancelación. Con TTY se recibe un flujo crudo, sin TTY hay tramas multiplexadas. Contemplar 501 si el controlador impide leer. |
| Métricas | GET /containers/{id}/stats | Admitir muestras parciales. Calcular CPU con dos muestras válidas. |
| Eventos | GET /events | Aplicar filtros y refrescar inventario al reconectar. |
| Control | POST /containers/{id}/start, stop, restart | Validar por separado con un contenedor desechable y autorización explícita. |
| Ejecución | POST /containers/{id}/exec y POST /exec/{id}/start | Aplazar hasta definir permisos, argumentos, cancelación y captura del código de salida. |

### Rendimiento y consistencia

- En [engine.rs 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/src/daemon/engine.rs) y [0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/daemon/engine.rs#L7556-L7565), el historial reciente tiene un límite de 512 eventos y cada suscriptor tiene una cola de 256. Un envío a una cola llena puede perderse sin desconectar al lector. Usar eventos para acelerar la actualización y reconciliar periódicamente con el listado. Antes de una acción, verificar destino e ID.
- En [stats](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/daemon/ops.rs#L117-L141), la consulta sin streaming y sin `one-shot` espera 500 ms entre muestras. El flujo continuo toma muestras aproximadamente cada segundo. Son intervalos del código, no latencias medidas. Evitar pedir métricas de todos los contenedores al abrir el workspace. Probar `stream=false&one-shot=true` para una muestra puntual.
- En [logs 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/src/daemon/api.rs#L4528) y [0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/daemon/api.rs#L5820), probar límites por bytes además de líneas. Cancelar suscripciones al cambiar de contexto y descartar respuestas tardías mediante un identificador de sesión.

## Compose, dependencias y permisos

La interfaz de Kiri [0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/src/ui/compose.rs) y [0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/src/ui/compose.rs) descubre proyectos mediante etiquetas y delega la resolución de configuración y la aplicación en Docker Compose. Para el listado bastan las etiquetas `com.docker.compose.project` y `com.docker.compose.service` cuando existen. Mantener las réplicas por ID. Tratar las rutas de etiquetas como datos sin confianza. No abrir archivos ni ejecutar Compose automáticamente.

Para una fase posterior, probar Compose v2 y v5 con el mismo proyecto sintético y contexto explícito. Usar argumentos separados y directorio aprobado. La configuración expandida puede contener valores de entorno. Evitar persistirla, al igual que respuestas completas de inspect y logs. El acceso al socket permite operaciones privilegiadas. Limitar la interfaz del núcleo a casos de uso concretos y mantener el socket fuera del frontend.

Los manifiestos de [kiri 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/crates/kiri/Cargo.toml) y [0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri/Cargo.toml) enlazan módulos internos de imágenes y protocolo, Serde, ureq y Rustls. El segundo añade Tokio como dependencia directa. El [componente Windows](https://github.com/libracoder/kiri/blob/v0.3.3/crates/kiri-win/Cargo.toml) añade integración nativa. Evitar acoplar NexusOps a esos módulos, al almacenamiento privado o a rutas /kiri/*.

Ambas etiquetas incluyen Apache-2.0 ([0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/LICENSE), [0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/LICENSE)). Los archivos [NOTICE 0.3.0](https://github.com/libracoder/kiri/blob/v0.3.0/NOTICE) y [NOTICE 0.3.3](https://github.com/libracoder/kiri/blob/v0.3.3/NOTICE) difieren e identifican componentes de terceros, incluido el kernel invitado GPL-2.0-only. Propuesta inicial: conectar a una instalación existente sin copiar fuentes ni distribuir Kiri. Si se empaqueta, revisar por versión los artefactos, avisos, licencias y obligaciones de código fuente. No se evaluaron todas las dependencias transitivas.

## Siguiente prueba de integración

1. Evaluar [Bollard](https://docs.rs/bollard/latest/bollard/struct.Docker.html) con conexión explícita Unix o named pipe y negociación por cliente. Fijar versión y registrar la API efectiva. Verificar la conversión del destino Docker al formato del cliente. No cambiar el contexto global.
2. Ejecutar en Kubuntu con default y kiri, y en Windows con desktop-linux y kiri cuando estén disponibles. Comparar cada listado con `docker --context CONTEXTO container ls -aq --no-trunc` antes y después. Si cambia el conjunto de referencia, repetir. No guardar IDs reales en el repositorio.
3. Forzar un cambio de contexto con una lectura pendiente mediante un doble de prueba. Simular destino ausente, permiso denegado y timeout. Exigir cero resultados cruzados, cero escrituras y cero cambios automáticos de motor.
4. Con una carga desechable, probar TTY y sin TTY, salud ausente y presente, réplicas, puertos, desconexión y una ráfaga de eventos con consumidor lento. Verificar que el inventario converge al listado y que cancelar libera las suscripciones.
5. Medir por sistema con la misma carga estable. Separar conexión inicial y listado con conexión reutilizada. Registrar versiones, hardware, cinco calentamientos y 100 repeticiones por escenario, p50, p95 y errores. Para comparar memoria y CPU, muestrear cada segundo durante cinco minutos en reposo con motor solo, motor con interfaz de Kiri y motor con NexusOps. En Windows mantener el mismo puente en la línea base y atribuir WSL por separado. No comparar el motor vacío con el de 22 contenedores como si fueran cargas equivalentes.

**Criterio de decisión.** Si coinciden los IDs y se conserva el aislamiento en los cuatro destinos, continuar con un adaptador común para inventario. Mantener cada capacidad adicional pendiente hasta pasar su propia prueba. Documentar cualquier divergencia antes de introducir un adaptador exclusivo de Kiri.
