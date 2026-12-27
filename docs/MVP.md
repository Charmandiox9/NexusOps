# MVP: alcance y primer hito

Este documento separa preferencias confirmadas de decisiones que siguen siendo propuestas.

## Objetivo

Vincular un workspace local con los motores existentes. El usuario escoge el motor y consulta su inventario. NexusOps no arranca ni cambia motores por su cuenta.

## H1: workspace y lectura de contenedores

### Resultado

En Windows y Kubuntu, abrir un workspace, escoger Kiri o Docker y mostrar el inventario del destino seleccionado.

### Incluido

- CLI Rust con inicialización y lectura de workspace.
- Manifiesto compartido `nexusops.toml` y perfiles locales en `.nexusops/local.toml`.
- Perfiles Docker Engine API con endpoint explícito.
- Disponibilidad, versión del servidor y versión API negociada.
- Inventario de contenedores con estado y etiquetas Compose.
- Selección explícita entre motores, sin fallback silencioso.
- Guard de solicitudes para descartar respuestas que ya no corresponden a la selección o consulta vigente.

### Fuera de H1

- Crear, iniciar, detener o reiniciar contenedores.
- Compose up/down/build, logs, métricas o streams de eventos.
- API Studio, scripts, autenticación y workflows.
- Daemon, SQLite, instalador y auto-update.
- MCP, Agent Studio, acceso remoto y Secrets Vault.
- Edición o sincronización de configuraciones compartidas.

## Criterios y protocolo de comprobación

1. En Kubuntu comparar la lista con Docker CLI para Docker y Kiri.
2. En Windows repetir con Docker Desktop y Kiri activos.
3. Mostrar proveedor, endpoint saneado, versión de servidor y API negociada.
4. Descartar resultados tardíos si cambia motor o comienza una consulta más reciente.
5. Ante un fallo, conservar la selección y mostrar error sin cambiar de motor.
6. No cambiar contextos Docker, sockets, permisos, servicios ni contenedores.

Guardar versiones, latencias y errores sin versionar IDs reales. Para un baseline de rendimiento, repetir diez veces después de tres calentamientos y reportar mediana, p95 y fallos. H1 no promete ahorro de RAM; para memoria se compararían árboles de proceso bajo la misma carga.

## Validación de Bollard

| Sistema y motor | Transporte | API cliente/servidor | Inventario frente a Docker CLI |
| --- | --- | --- | --- |
| Kubuntu / Docker Engine | Unix socket | 1.41 / 1.57 | 0; coincide |
| Kubuntu / Kiri | Unix socket | 1.41 / 1.47 | 22; coincide |
| Windows / Docker Desktop | Named pipe | 1.41 / 1.51 | 6; coincide |
| Windows / Kiri | Named pipe | 1.41 / 1.47 | 5; coincide |

El recuento es histórico y no una constante de aceptación. La validación cubrió inventario completo en los destinos observados, no todas las operaciones o filtros de la API.

## Implementación inicial

El workspace Cargo contiene `nexus-core` y la CLI `nexus`. `nexusops.toml` contiene metadatos compartibles; perfiles de motor y selección activa se guardan localmente en `.nexusops/local.toml`, excluido mediante `.nexusops/.gitignore`.

Comandos de ejemplo en Windows:

```powershell
cargo run -p nexus -- workspace init C:\ruta\proyecto "Code-Nexus"
cargo run -p nexus -- engine add C:\ruta\proyecto docker "npipe:////./pipe/dockerDesktopLinuxEngine"
cargo run -p nexus -- engine add C:\ruta\proyecto kiri "npipe:////./pipe/kiri"
cargo run -p nexus -- engine select C:\ruta\proyecto docker
cargo run -p nexus -- containers list C:\ruta\proyecto
cargo run -p nexus -- engine select C:\ruta\proyecto kiri
cargo run -p nexus -- containers list C:\ruta\proyecto
```

En Kubuntu, los endpoints observados son `unix:///var/run/docker.sock` y `unix:///run/kiri/docker.sock`.

### Ejecución H1 en Kubuntu

El 27 de diciembre de 2026 se compiló y ejecutó la CLI desde `~/nexusops-h1`. El script creó el workspace temporal `/tmp/nexusops-h1-kubuntu.Y3vF0o`, registró ambos sockets y ejercitó inicialización, alta y selección de perfiles, inventario y listado.

| Perfil | Endpoint | API cliente/servidor | Servidor | Contenedores listados |
| --- | --- | --- | --- | ---: |
| docker | `unix:///var/run/docker.sock` | 1.41 / 1.57 | 29.10.2 | 0 |
| kiri | `unix:///run/kiri/docker.sock` | 1.41 / 1.47 | 27.5.1 | 22 |

Al terminar, `engine list` mostró ambos perfiles y `kiri` como selección activa. Esta ejecución valida el flujo de la CLI H1 en Kubuntu. No volvió a comparar IDs con Docker CLI; esa comparación está cubierta por la validación anterior de Bollard.

## Solicitudes concurrentes y respuestas tardías

`RequestTracker` ofrece estado compartido entre hilos. Cambiar motor o comenzar una consulta nueva invalida tokens anteriores; `filter_result` solo entrega resultados cuyo token siga vigente. La ruta `containers list` de la CLI ahora crea el tracker desde la selección actual, captura un token y filtra el resultado antes de imprimirlo.

El 27 de diciembre de 2026 pasaron dos pruebas deterministas en Windows:

- Una consulta simulada de Docker queda bloqueada, se selecciona Kiri y luego se libera la respuesta vieja. El resultado se descarta y una consulta nueva de Kiri se acepta.
- Dos consultas de Kiri se solapan. La primera queda obsoleta cuando comienza la segunda, aunque la selección no cambie.

La prueba `cancellation_drops_in_flight_fetch_before_returning` bloquea una consulta simulada en un canal. Tras cancelar, comprueba que el receptor ya se destruyó y que no quedan tareas pendientes. Las siete pruebas de `cargo test --workspace --locked` pasaron en Windows.

### Motor inaccesible y recuperación

La [prueba interactiva](../tools/container-api-probe/check-interactive.py) comparó los IDs completos con Docker CLI en cada consulta exitosa. Todos coincidieron.

| Sistema | Docker → Kiri → Docker | Perfil inaccesible y reintento | Recuperación al elegir Kiri |
| --- | --- | --- | --- |
| Windows | 6 → 5 → 6 | Tubería inexistente, dos errores | 5 contenedores |
| Kubuntu | 0 → 22 → 0 | Socket inexistente, dos errores | 22 contenedores |

En ambos sistemas, la CLI conservó el perfil inaccesible en memoria y en disco tras `refresh`, sin mostrar el inventario de otro motor. El contexto global de Docker permaneció intacto.

En Kubuntu, un socket Unix temporal recibió la petición de Bollard y dejó la respuesta pendiente. Al seleccionar Docker Engine 29.10.2, Tokio confirmó la cancelación de la tarea cliente y la CLI devolvió el inventario vacío esperado. Kiri anunció la versión de servidor 27.5.1. La prueba terminó con `PASS context unchanged`.

## Cierre técnico de H1

El 27 de diciembre de 2026 se completó la validación del flujo de lectura en Windows y Kubuntu. Los cuatro destinos cumplieron los criterios de inventario, identificación del motor, alternancia y recuperación ante errores. Las consultas utilizaron conexiones explícitas y conservaron el contexto global. El [benchmark de H1](benchmark-h1.md) registró cero fallos en ambas plataformas y establece la referencia de latencia y memoria de los clientes CLI. La medición del árbol completo de procesos se reserva para la evaluación de escritorio.

## Plan de entrega

H2 completó ocho recorridos de ciclo de vida en contenedores descartables, con y sin TTY en Docker y Kiri sobre Windows y Kubuntu. Se verificaron confirmaciones, inspección, inicio, reinicio, parada, seguimiento y cancelación de logs, lectura tras la parada y limpieza. El [benchmark H2.5](benchmark-h25.md) cubrió Windows y Kubuntu en ambos motores. Véase el [plan de trabajo y auditoría](plan.md).

| Hito | Resultado propuesto |
| --- | --- |
| H2 | Logs limitados y acciones start/stop/restart con confirmación |
| H3 | API REST/GraphQL local, variables explícitas y respuestas |
| H4 | Workspace, healthcheck, petición API y resumen mediante workflow |
| H5 | UI multiplataforma y mediciones del árbol completo |

El orden posterior a H1 requiere validación con el uso diario de Code-Nexus.

## CLI interactiva para alternar motores

`containers interactive <workspace-path>` consulta el motor seleccionado al abrir la sesión. Usa `list` para ver perfiles y `use <engine-id>` para guardar la selección local. Tanto un cambio válido como `refresh` invalidan el token anterior, abortan la tarea pendiente con Tokio y esperan su finalización antes de iniciar otra. Si la tarea ya terminó, se descarta su resultado. Al salir con `quit`, `exit` o fin de entrada también se cancela la consulta pendiente.

```powershell
cargo run -p nexus -- containers interactive C:\ruta\proyecto
```

En Windows, con Docker Desktop (servidor 28.4.0) y Kiri (27.5.1) activos, se compararon los IDs completos con `docker --host <endpoint> ps -aq --no-trunc` en un workspace temporal. Docker → Kiri → Docker devolvió 6, 5 y 6 contenedores respectivamente, con coincidencia exacta.

Al enviar seguidos `use kiri`, `use docker`, `use kiri` y `refresh`, Tokio confirmó tres cancelaciones. Solo se imprimió el inventario final de Kiri, con los mismos 5 IDs que Docker CLI. La selección local quedó en Kiri y el contexto global siguió en `desktop-linux`. El número de cancelaciones depende de cuántas consultas sigan pendientes. La cancelación libera la tarea cliente y no garantiza que el servidor interrumpa una petición ya recibida.
