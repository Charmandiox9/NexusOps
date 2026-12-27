# Plan de trabajo de NexusOps

Este plan organiza el trabajo desde el [MVP](MVP.md) y las decisiones de [arquitectura](architecture/pending-decisions.md). H1 está cerrado. **El ciclo de vida de H2 está validado en los cuatro destinos**. Quedan por documentar el rendimiento y las limitaciones de cobertura antes del cierre del hito.

## Estado de la integración del 27 de diciembre de 2026

Tres agentes GPT-6 Luna con razonamiento medio entregaron módulos independientes. La revisión central corrigió la firma de inicio de Bollard 0.22, restringió los destinos de acciones a sockets locales, comprobó la identidad antes de operar y limitó la salida de Docker utilizada en la comparación. HTTP 501 se expone como `UnsupportedOperation`. El soporte se evalúa por operación.

| Operación | Docker Desktop Windows | Kiri Windows | Docker Engine Kubuntu | Kiri Kubuntu |
| --- | --- | --- | --- | --- |
| Inventario frente a Docker CLI | 6 IDs coincidentes | 5 IDs coincidentes | Ambos vacíos | 22 IDs coincidentes |
| Inspección, estado y etiquetas Compose | 6 coincidencias | 5 coincidencias | Estado verificado con BusyBox, sin etiquetas Compose | 22 coincidencias |
| Logs con `--tail 1` en la auditoría inicial | 6 consultas sin error | 5 consultas sin error | Omitidos por inventario vacío | 22 consultas sin error |
| Seguimiento, Ctrl+C y `--tail 2` tras parar | Con y sin TTY | Con y sin TTY | Con y sin TTY | Con y sin TTY |
| Rechazo, inicio, reinicio, parada y limpieza | Con y sin TTY | Con y sin TTY | Con y sin TTY | Con y sin TTY |

En Windows y Kubuntu pasaron las diez pruebas de Rust por sistema, tres de la CLI y siete del núcleo. En Windows también pasaron formato y Clippy con todos los targets. Las pruebas unitarias de rechazo utilizaron perfiles ficticios y comprobaron cambios de acción, ID, motor y endpoint antes de conectar. Las acciones reales se limitaron a los contenedores descartables.

Las 33 consultas iniciales de logs se comprobaron por código de salida. El verificador descartó el contenido sin comprobar la cantidad de líneas.

### Validación con contenedores descartables

En Kubuntu se ejecutaron cuatro recorridos con `busybox:1.37` en Docker Engine 29.10.2 y Kiri 27.5.1, con y sin TTY por motor. Ambos motores descargaron el mismo digest. Los cuatro recorridos pasaron las siete comprobaciones, incluida la limpieza. El verificador también comprobó que el contexto global permaneciera intacto. Estas ejecuciones cubren inspección y logs en Docker Engine pese a que su inventario inicial estaba vacío. La agrupación de servicios con etiquetas Compose en ese destino sigue sin evidencia.

Los 16 segundos observados por ejecución incluyen la preparación, las esperas y la limpieza de ambos motores. Para comparar rendimiento, medir por separado la inspección y la lectura de un volumen fijo de logs con binarios optimizados y la misma carga por cliente.

En Windows se ejecutó [el recorrido de ciclo de vida](../tools/container-api-probe/check-h2-lifecycle.py) en Docker Desktop 28.4.0 con `nginx:1.28-alpine` y Kiri 27.5.1 con `node:22-alpine`. Se utilizó únicamente el shell de las imágenes locales, sin red, puertos publicados ni montajes del host. Se repitió con y sin TTY en el contenedor. El verificador controla una pseudoterminal y reproduce la confirmación solo para la instancia que acaba de crear.

En ambos motores se rechazó una confirmación incorrecta sin cambiar el estado. Se confirmó el inicio, se observaron dos líneas distintas en seguimiento y se envió Ctrl+C. La CLI salió correctamente y el contenedor siguió activo. Se verificó el reinicio por cambio de `StartedAt`, la parada por estado `exited` y la lectura de dos líneas consecutivas con `--tail 2` tras detenerlo. La limpieza cotejó ID y etiqueta única antes de eliminar cada instancia. El contexto global permaneció en `desktop-linux`.

El primer intento de Ctrl+C reveló que la pseudoterminal heredaba la señal deshabilitada. El lanzador la habilita solo para esa prueba en Windows. Dos pruebas adicionales del núcleo verifican el corte a 4 MiB de entrada con datos sintéticos y el filtrado de controles con salida interrumpida. En Windows pasaron las diez pruebas, formato y Clippy.

En Windows instalar la dependencia local con `python -m pip install --target target/h2-python pywinpty==3.1.2` y ejecutar `python tools/container-api-probe/check-h2-lifecycle.py`. Repetir con `--tty`.

Para Kubuntu, actualizar primero la copia de trabajo desde PowerShell.

~~~powershell
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\check-h2-lifecycle.py charmandiox9@192.168.3.8:~/nexusops-h1/
~~~

En Kubuntu se necesita `python3-ptyprocess`. El verificador usa únicamente imágenes locales. Si falta BusyBox, descargarla en el motor correspondiente o indicar otra imagen local con `/bin/sh` y `sleep`.

~~~bash
cd ~/nexusops-h1
python3 -c 'import ptyprocess' || sudo apt install python3-ptyprocess
cargo test --workspace --locked
docker --host unix:///var/run/docker.sock pull busybox:1.37
docker --host unix:///run/kiri/docker.sock pull busybox:1.37
python3 check-h2-lifecycle.py --docker-image busybox:1.37 --kiri-image busybox:1.37
python3 check-h2-lifecycle.py --docker-image busybox:1.37 --kiri-image busybox:1.37 --tty
~~~

La limpieza conserva las imágenes. Para repetir un solo destino añadir `--engine docker` o `--engine kiri`.

El registro de dependencias local indica MIT para Tokio 1.55.1 y MIT o Apache-2.0 para futures-util 0.3.34 y signal-hook-registry 1.4.9.

### Uso y reproducción

Ejecutar `cargo run -p nexus -- containers --help` para ver la sintaxis. Tras `cargo build --locked -p nexus`, usar el binario en `target/debug/` con el workspace que tenga seleccionado el motor deseado.

~~~text
nexus containers projects <workspace>
nexus containers inspect <workspace> <id>
nexus containers logs <workspace> <id> --tail 100 --follow
nexus containers start <workspace> <id>
nexus containers stop <workspace> <id>
nexus containers restart <workspace> <id>
~~~

Usar el ID completo en minúsculas. Las acciones exigen una terminal y transcribir la confirmación exacta. En logs, Ctrl+C cancela el seguimiento. El límite es de 5000 líneas solicitadas y 4 MiB de datos recibidos por consulta, incluso con seguimiento. El corte puede truncar una línea. Los logs pueden contener datos sensibles de la aplicación. La CLI filtra caracteres de control y no guarda el flujo.

El [verificador de lectura](../tools/container-api-probe/check-h2.py) crea perfiles temporales, compara con Docker CLI y omite acciones. Sin `--logs` evita leer logs. Si el inventario está vacío solo acredita el listado vacío.

Desde PowerShell en la raíz del repositorio, actualizar la copia existente de Kubuntu con

~~~powershell
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\check-h2.py charmandiox9@192.168.3.8:~/nexusops-h1/
~~~

En la sesión SSH ejecutar

~~~bash
cd ~/nexusops-h1
cargo test --workspace --locked
python3 check-h2.py --logs
~~~

## Principios de ejecución

- Rust es el núcleo compartido por la CLI y futuras interfaces. Mantener la CLI como primera superficie de integración hasta que el núcleo tenga contratos estables.
- Conectar solo al motor seleccionado explícitamente. No cambiar contexto Docker, servicios, sockets, permisos ni contenedores fuera de la acción solicitada.
- Usar IDs completos de contenedor para inspección, logs y acciones. No incluir secretos, variables de entorno, argumentos de proceso ni contenido sensible en salidas o registros.
- Mantener perfiles y selección local en `.nexusops/local.toml`; los datos compartibles del workspace no deben contener endpoints locales ni credenciales.
- Registrar decisiones y capacidades por operación. Docker Engine API compartida es la base propuesta; las diferencias de Kiri deben verificarse y exponerse con errores claros, sin detección por versión como sustituto de capacidades.
- Separar implementación de aceptación: compilar o integrar una operación no demuestra que funcione de forma equivalente en ambos sistemas y motores.

## H2: inspección, logs y acciones de contenedor

### H2.1 — Inspección segura

**Responsable:** agente `inspect` para `nexus-core/src/inspect.rs`; integración central para exportar el módulo y conectarlo a la CLI.

**Trabajo:** aceptar únicamente IDs completos de 64 caracteres hexadecimales; consultar el cliente del motor seleccionado; producir un tipo público pequeño con identidad del motor y campos útiles permitidos. Excluir `Config.Env`, argumentos, etiquetas arbitrarias, rutas de montaje y detalles de error del daemon. La representación CLI debe neutralizar caracteres de control.

**Dependencias:** `Workspace::selected_client()` y los contratos de `CoreError` y workspace; integración con el comando `containers inspect <workspace> <id>`.

**Cierre:** ID de respuesta coincide con el solicitado; salida legible y acotada; identificador de motor explícito; errores sin datos internos sensibles; misma operación contra Docker y Kiri en ambos sistemas.

### H2.2 — Logs con límites y cancelación

**Responsable:** agente `logs` para `nexus-core/src/logs.rs`; integración central para CLI, cancelación y documentación de límites.

**Trabajo:** admitir tail acotado y seguimiento opcional; imponer máximo de bytes y saneamiento de caracteres; procesar el stream incrementalmente y liberar el consumidor al cancelar o salir. Evitar acumular logs completos en memoria y no registrar el contenido en telemetría.

**Dependencias:** cliente seleccionado, stream de Bollard 0.22, política de límites compartida y capa CLI que propaga cancelación y errores de escritura.

**Cierre:** probar contenedor parado y activo, tail pequeño y límite de bytes, errores de stream, salida rota y cancelación de seguimiento. Comparar comportamiento con la herramienta del motor cuando aplique, tanto con Docker como Kiri en Windows y Kubuntu.

### H2.3 — Acciones start/stop/restart con confirmación

**Responsable:** agente `actions` para validación y ejecución en `nexus-core/src/actions.rs`; integración central para interacción de confirmación en CLI.

**Trabajo:** lista cerrada de acciones; validación de ID completo; desafío de confirmación ligado a motor, endpoint local, acción e ID; revalidar selección y configuración persistida antes de ejecutar. Rechazar endpoints remotos para estas operaciones hasta acordar una política de permisos.

**Dependencias:** `selected_client()`, persistencia local y mecanismo CLI que muestra el desafío exacto y solo ejecuta tras coincidencia explícita. No permitir que una selección vieja autorice una acción sobre otro motor.

**Cierre:** cada acción alcanza únicamente el destino seleccionado; confirmación incorrecta, vieja o de otro motor no produce llamada mutante; documentar resultados y estados previos/posteriores. Ensayar start/stop/restart solo en contenedores de prueba designados y con autorización del operador del entorno. No cambiar servicios o motores durante la validación.

### H2.4 — Integración central de CLI y Compose

**Responsable:** integración central (CLI/core); agentes de operación entregan interfaces de módulo y notas de compatibilidad.

La CLI ofrece `inspect`, `logs`, `start`, `stop`, `restart` y `projects`. El listado agrupa por `com.docker.compose.project` y `com.docker.compose.service`, conserva las réplicas por ID y deja vacías las columnas sin etiquetas. No interpreta rutas ni ejecuta Compose.

**Dependencias:** interfaces H2.1–H2.3; contratos estables de errores; selección explícita de motor y guard de solicitudes existente.

**Cierre:** ayuda CLI clara, salida consistente, ninguna operación redirigida silenciosamente y ninguna mutación implícita al listar, inspeccionar o leer logs. Verificar que los metadatos Compose faltantes no rompan el flujo.

### H2.5 — Auditoría y aceptación multiplataforma

El [benchmark H2.5](benchmark-h25.md) pasó en Windows y Kubuntu con Docker y Kiri. El 27 de diciembre de 2026 se revisaron en paralelo latencia, memoria y seguridad con tres agentes GPT-6 Luna de esfuerzo medio. La integración central verificó los scripts, el aislamiento de proyectos y la limpieza.

Se unificó la validación del destino local al registrar perfiles y al conectar, incluido el inventario con configuración editada a mano. El listado filtra caracteres de control y conserva los sockets locales válidos para identificar el destino. Pasaron las 11 pruebas Rust, formato, Clippy con advertencias como errores y la regresión interactiva de alternancia y recuperación.

Cargo Audit 0.23.0 consultó 1695 avisos RustSec. No informó vulnerabilidades conocidas en los lockfiles del workspace (108 dependencias), container-api-probe (86) y orca-cli-probe (12). La revisión se limita a esos lockfiles. El inventario completo sigue materializándose en memoria y su coste crece con la cantidad de contenedores. El límite de logs se aplica a bytes procesados tras recibir cada trama de Bollard.

**Responsable:** integración central coordina la matriz; responsables de `inspect`, `logs` y `actions` corrigen defectos de su módulo. Revisión de seguridad y dependencias antes del cierre.

**Auditoría:** comprobar límites de ID, redacción de errores, allowlist de campos, control de salida terminal, límites de memoria y bytes, cancelación, carrera de selección, confirmación y revalidación, dependencia de endpoint, y ausencia de secretos en stdout/stderr y registros. Revisar dependencias y cambios del lockfile conforme A-014. Mantener evidencia sin IDs reales ni payloads sensibles.

**Matriz requerida:**

| Sistema | Docker | Kiri |
| --- | --- | --- |
| Windows | Named pipe de Docker Desktop | Named pipe configurada para Kiri |
| Kubuntu | Socket Unix de Docker Engine | Socket Unix configurado para Kiri |

**Criterios de cierre de H2:**

1. Compilación de workspace y revisión de cambios en ambos entornos, con lockfile reproducible.
2. Inspección con IDs completos y concordancia del motor; entradas parciales o inválidas rechazadas antes de llamar al daemon.
3. Logs acotados, cancelables y sin exposición de secretos; verificar contenedor parado y activo donde el motor lo permita.
4. Cada acción probada solo sobre contenedores de prueba designados; desafíos y revalidación bloquean autorización obsoleta o cruzada.
5. Alternar Docker/Kiri y simular destino inaccesible: no hay fallback, se conserva selección y no se imprimen resultados tardíos.
6. Registrar sistema, motor, versiones/API negociada, escenario, resultado y defectos; no versionar IDs reales, endpoints privados ni contenido de logs.
7. Los criterios funcionales y el benchmark H2.5 pasaron en Windows y Kubuntu. Registrar que Compose etiquetado no se validó en Docker Engine Kubuntu, porque sus cargas existentes carecen de esas etiquetas. Los conteos históricos de H1 no son criterios de H2.

## H3–H5: hoja de ruta propuesta

El orden y alcance posteriores a H2 siguen sujetos a validación con el uso diario de Code-Nexus y a las decisiones A-007, A-008, A-010–A-014. Los componentes siguientes son propuestas, no compromisos de implementación ya aprobados.

### H3 — API Studio local

- El diseño y sus límites están en [API Studio H3](architecture/api-studio-h3.md).
- H3.0 inventaría una colección representativa de Code-Nexus sin valores.
- H3.1 lee OpenCollection YAML y Bru en modo lectura.
- H3.2 verifica scopes y precedencia de variables.
- H3.3 ejecuta un subconjunto REST y GraphQL sobre HTTP con timeout, límites, cancelación y destino visible.
- H3.4 compara capacidades con Bruno y documenta requests bloqueadas.
- Scripts, tests, OAuth y credenciales persistentes quedan fuera hasta decidir permisos y Secrets.
- El primer cambio de código depende del inventario local H3.0.
- Cierre propuesto: requests REST y GraphQL reproducibles en ambos sistemas, precedencia verificada con Bruno, scripts bloqueados, controles de red cubiertos y sin escrituras o fugas desde colecciones.

### H4 — Workflows y Agent Studio

- Validar primero tareas cotidianas repetibles; empezar por ejecución secuencial, cancelable, con timeout, correlación y logs acotados.
- Añadir aprobaciones por operación con efectos y definir reintento, idempotencia, persistencia y recuperación antes de automatizar cambios.
- **Agent Studio** se plantea como un espacio para componer y revisar agentes y workflows que usen capacidades registradas. Mantener integración Orca opcional detrás de una frontera de proveedor; no reemplazar agentes ni servicios existentes. MCP local es una línea separada y requiere decisión de transporte y controles de acceso.
- Cierre propuesto: un workflow visible y auditable, cancelación predecible, permisos mínimos y ejecución de acciones con confirmación contextual.

### H5 — UI multiplataforma y distribución

- Evaluar una UI (posiblemente Tauri 2) luego de validar los casos del núcleo por CLI. No introducir daemon hasta que una función deba sobrevivir al cierre de la UI o varios clientes necesiten estado compartido.
- Medir el árbol completo de procesos bajo igual hardware, carga y motores; informar p50/p95, fallos y RAM/CPU. No presentar metas aspiracionales como resultados.
- Definir firma, instalador, actualización, licencias, accesibilidad y compatibilidad antes de distribución general.
- Cierre propuesto: flujos equivalentes en Windows/Kubuntu, estado de motor visible y sin cambiar el contexto global, más mediciones reproducibles y artefactos identificables.

## Líneas transversales: Secrets e Infra

### Secrets

Secrets Vault queda fuera de H1 y no se da por resuelto en H2–H5. Antes de adoptarlo, decidir almacenamiento seguro por sistema, cifrado, desbloqueo, backup/recuperación, acceso por workflow, rotación y comportamiento sin disponibilidad. Nunca persistir credenciales en `nexusops.toml`, `local.toml`, colecciones, logs o errores. El diseño debe incluir auditoría de acceso y pruebas de redacción.

### Infra

La primera infraestructura es local y explícita: workspace, archivos de configuración y motores existentes. Daemon, SQLite, sincronización remota, despliegue y auto-update permanecen pospuestos hasta que haya necesidad concreta y una decisión de arquitectura. Si se agregan, especificar propiedad de estado, migraciones, permisos, respaldo, concurrencia y operación de recuperación. Infra no debe arrancar ni cambiar motores como efecto lateral de abrir NexusOps.

## Seguimiento

Para cada hito registrar estado (propuesto, en curso, bloqueado o validado), responsable, dependencias, decisión pendiente, evidencia por sistema/motor y riesgos abiertos. No marcar un hito validado por la mera presencia de código: exigir sus criterios de cierre y mantener separadas la evidencia histórica de H1 y las nuevas verificaciones.
