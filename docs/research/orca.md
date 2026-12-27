# Auditoría técnica de Orca para NexusOps

## Resultado ejecutivo

La CLI de Orca 1.4.324 expone comandos para consultar estado, descubrir su esquema, crear worktrees, lanzar agentes y operar terminales. Esto permite diseñar un adaptador local concreto. Falta probar una tarea real y verificar resultados, errores, cancelación y compatibilidad entre versiones.

Propuesta para el MVP: integración opcional, con descubrimiento y estado de solo lectura primero. Lanzar agentes será una acción explícita. NexusOps conservará sus permisos, workspaces y recursos. Orca conservará la identidad de agentes y el estado de sesiones.

## Alcance y evidencia

| Evidencia | Resultado |
| --- | --- |
| Windows, ejecutable instalado | `orca --version` devolvió `1.4.324` |
| Ayuda raíz | `orca --help` |
| Ayudas consultadas | `status`, `agent-context`, `mcp list`, `agent launch`, `worktree create`, `terminal send` y `terminal wait` |
| Repositorio | Etiqueta v1.4.324 resuelta al commit d785a30f152398afcc3be6f59f7c3c41b3a38d4c |
| Runtime | `status --json` indicó que Orca estaba activo y listo |
| Acciones de agente | No se lanzó ningún agente ni se modificó ningún worktree |
| Prueba de lanzamiento y cancelación | Ejecutada en un worktree sintético descartable en Windows |

La revisión local no guardó IDs del runtime, datos de cuentas, pairing codes, variables de entorno ni contenido de sesiones. La salida completa de `agent-context --json` no se archivó porque incluye un esquema muy extenso.

La etiqueta es anotada. El checkout temporal inicial quedó incompleto durante la descarga y se restauró desde Git. No se modificó el repositorio NexusOps durante esa recuperación.

## Resultados de integración en Windows

Se creó un repositorio local sintético en `%TEMP%\nexusops-orca-fixture-20261227`, se registró en Orca y se creó el worktree `nexusops-integration-probe` con `--setup skip`. La ruta del worktree es `C:\Users\Charm\orca\workspaces\nexusops-orca-fixture-20261227\nexusops-integration-probe`. Su rama parte del mismo commit que el repositorio fixture. Orca registró el repo y el worktree en su runtime local.

### Lanzamiento y resultado

`orca agent launch --agent codex --surface terminal --worktree <ruta> --prompt <texto> --json` devolvió `ok: true`, `outcome.kind: terminal`, un handle, `prompt.outcome: handed-to-terminal` y `receipt.detail: Started a terminal agent, as requested.`. El prompt pidió crear solamente `ORCA_PROBE.md` con una línea fija en el repo sintético y no usar red ni comandos de shell.

`orca terminal wait --for tui-idle` devolvió `satisfied: true`, `status: running`: el agente había terminado el turno, mientras el proceso interactivo permanecía abierto. `orca terminal read --json` mostró la respuesta del agente. Git confirmó un único archivo nuevo con el contenido solicitado y sin otros cambios.

### Cancelación

Enviar `orca terminal send --interrupt --json` después de finalizar el primer agente devolvió `accepted: true`, pero no comprobaba una cancelación en curso. Se realizó una segunda ejecución que pidió generar un archivo de 20 000 líneas. Se envió la interrupción inmediatamente tras el recibo de lanzamiento. La terminal mostró `Conversation interrupted`; el TUI volvió a estado inactivo y siguió ejecutándose. El archivo solicitado no apareció en el worktree.

Esto verifica que la CLI entrega Ctrl+C al agente en terminal y permite observar que el TUI quedó inactivo. No verifica cancelación de un proceso que se ejecuta fuera de la terminal, ni cierre/terminación de sesión persistente. La prueba dejó deliberadamente intacto `ORCA_PROBE.md`; no se borraron archivos.

Una invocación inicial con prompt sin agrupar fue interpretada por PowerShell como argumentos separados y Orca la rechazó antes de lanzar. Al citarlo como un solo argumento, el lanzamiento funcionó. El adaptador debe construir argv correctamente para PowerShell y no concatenar el prompt a una cadena de comando.

### Verificación de Unicode

Desde el prototipo Rust se lanzó otra tarea en el mismo worktree. El prompt pidió escribir esta línea literal:

```text
Prueba Rust Unicode ñ, espacios y comillas dobles OK.
```

Orca informó que creó `ORCA_RUST_PROMPT.md`. La primera lectura de PowerShell mostró `Ã±`, lo que parecía una pérdida de UTF-8. Se inspeccionaron los bytes del archivo y eran UTF-8 válido (`C3 B1` para `ñ`). El contenido coincidió con el texto esperado. Se añadió el subcomando `verify-file <ruta> <texto>`, que valida UTF-8 y compara el contenido sin depender de cómo la consola decodifique caracteres. Resultado:

```json
{"byte_length":55,"matches":true,"utf8_valid":true}
```

La prueba confirma que Rust pasó el prompt y Orca produjo el archivo con el contenido Unicode correcto. El mojibake fue solo de la presentación de salida en Windows PowerShell con la página de códigos heredada. No se necesitó modificar la codificación del prompt ni los bytes del archivo.

No se consultó ni imprimió información de cuentas o credenciales. La salida de estado previamente observada incluía IDs y una lista extensa de capacidades. NexusOps debe reducir y sanear ese resultado antes de mostrarlo o persistirlo.

Fuentes principales: [README en el commit auditado](https://github.com/stablyai/orca/blob/d785a30/README.md), [notas de v1.4.324](https://github.com/stablyai/orca/releases/tag/v1.4.324) y [LICENSE](https://github.com/stablyai/orca/blob/d785a30/LICENSE).

## Capacidades de la CLI verificadas

| Capacidad | Comando documentado | Evidencia y alcance |
| --- | --- | --- |
| Versión | `orca --version` | Ejecutado. Devolvió 1.4.324. |
| Estado | `orca status --json` | Ejecutado. Runtime local activo y listo. Incluye datos de diagnóstico que NexusOps debería reducir antes de guardar. |
| Esquema para agentes | `orca agent-context --json` | Ayuda consultada. Se describe como lectura local que funciona sin runtime. Anuncia schemaVersion y commandCount. |
| MCP configurado | `orca mcp list --json` | Ayuda consultada. Lista servidores configurados. Incluye IDs, transporte y conteos. El listado no se ejecutó. |
| Agentes | `orca agent launch --agent <id> ... --json` | Ayuda consultada. Lanza en worktree existente o por defecto. No se ejecutó. |
| Worktrees | `orca worktree create ... --agent <id> ... --json` | Ayuda consultada. Puede crear checkout e iniciar agente. Es una operación con efectos. |
| Terminales | `orca terminal list/send/wait/close ... --json` | Ayuda consultada. Usa handles del runtime. Enviar texto escribe a una PTY. |
| Verificación UTF-8 de archivo | `orca-cli-probe verify-file <ruta> <texto>` | Ejecutado sobre un archivo creado por agente. Comparó el contenido Unicode esperado y confirmó UTF-8 válido. |
| Servidor | `orca serve` | La ayuda lo presenta como runtime headless. No se ejecutó. |

La mayoría de los comandos necesitan el runtime de Orca activo. La ayuda propone `orca open` para iniciarlo, por lo que NexusOps no debe iniciar la aplicación automáticamente al consultar estado. La CLI permite seleccionar entornos locales o remotos. Integrar entornos remotos requiere revisar pairing y límites de confianza.

El README documenta cambios entre UI y CLI, agentes distribuidos y workspaces independientes. Esto respalda la interoperabilidad como posibilidad, pero no prueba una API pública de sesiones para terceros.

## Implicaciones arquitectónicas

### Adaptador externo

| Responsabilidad | Propuesta |
| --- | --- |
| Descubrimiento | Buscar el ejecutable sin iniciarlo. Registrar ruta y versión. |
| Estado | Consultar disponibilidad y reducir la respuesta a estado y versión. |
| Lanzamiento | Invocar solo ante acción explícita. Pasar argv separados, cwd aprobado y prompt revisable. |
| Seguimiento | Usar handles o IDs devueltos por Orca, ligados a runtime y versión. No inferir estado desde texto libre de terminal. |
| Cancelación | Verificar el mecanismo soportado. Cerrar NexusOps no debe terminar procesos ajenos. |
| Salida | Tratar JSON como contrato versionado. Manejar stderr, códigos de salida, timeout y JSON inválido sin exponer secretos. |
| MCP | Mantener como interfaz aparte. `mcp list` no demuestra que Orca sea un servidor de control de sesiones para NexusOps. |

No leer bases privadas de Orca ni acoplar el dominio de NexusOps a archivos internos. No construir comandos como cadena de shell. Tratar rutas, IDs y handles como entrada no confiable.

### Propiedad del estado

NexusOps debería controlar workspaces, proyectos, motor seleccionado, asociaciones de servicios, permisos, aprobaciones y operaciones que él inicia. Orca controla sus cuentas, proveedores de modelos y conversaciones. El adaptador comparte referencias mínimas, como ruta de worktree e identificador de operación.

Git Worktree aísla cambios entre ramas. No restringe por sí solo acceso del agente a red, credenciales ni al host.

## Seguridad para Agent Studio

| Herramienta MCP candidata | Acceso | Límite inicial |
| --- | --- | --- |
| `workspace.list` | Lectura | Solo workspaces abiertos explícitamente |
| `containers.list` | Lectura | Contexto de motor seleccionado |
| `containers.logs` | Lectura | Servicio elegido, ventana acotada y redacción |
| `api.request` | Efecto de red | Mostrar destino. Revisar credenciales antes de cambiar host |
| `git.diff` | Lectura | Repositorio y worktree seleccionados. Excluir contenido sensible |
| `workflow.run` | Escritura | Mostrar pasos y pedir aprobación para efectos |

No incluir shell genérica en el MVP. Limitar concurrencia, duración y tamaño de datos. Cancelar o desconectar solo operaciones iniciadas por NexusOps y que pueda identificar. Mantener secretos fuera de prompts y resultados por defecto.

## Licencia

La etiqueta examinada declara MIT, con copyright de Lovecast Inc. Si se redistribuye código o una porción sustancial, conservar los avisos correspondientes. No se revisaron todas las dependencias ni recursos de distribución. La propuesta actual es interoperar con instalaciones existentes sin empaquetar código de Orca.

## Pruebas pendientes

| Prueba | Criterio |
| --- | --- |
| Descubrimiento en Windows | Encontrar versión y ruta sin abrir Orca ni leer datos de cuenta |
| Protocolo CLI | Confirmar JSON, códigos de salida y timeout con fixtures simulados |
| Lanzamiento | ✅ Verificado en Windows con worktree sintético. Repetir con versiones posteriores |
| Reintento | Verificar semántica idempotente ante pérdida ambigua de respuesta |
| Cancelación de sesión | Determinar cómo detener una operación creada por NexusOps sin afectar otras |
| MCP | Probar servidor local de solo lectura y validar transporte y esquema |
| Compatibilidad | Comparar `agent-context` y comandos entre versiones |
| Kubuntu | Consultar versión e interfaces disponibles |
| Rendimiento | Medir CLI/runtime aparte de UI y agente. Aún sin benchmarks |

## Decisiones propuestas para el MVP

- Añadir una frontera conceptual `AgentProvider`, sin fijar aún el protocolo.
- Hacer la integración de Orca opcional.
- Empezar con detección de ejecutable y consulta de estado bajo demanda.
- Tratar el lanzamiento como acción explícita y asociada a workspace y worktree seleccionados.
- Preferir `agent launch` con prompt sobre escritura arbitraria a una terminal. Usar handles runtime para observar salida y estado.
- Interpretar `tui-idle` como fin del turno del agente, no como proceso terminado; `terminal wait --for exit` espera la salida del proceso terminal.
- Exponer herramientas NexusOps mediante MCP después de definir permisos individuales.
- Posponer sesiones remotas, coordinación de workers, cuotas y sincronización de conversaciones.

Estas son propuestas de ingeniería, no decisiones aprobadas.

## Siguiente paso propuesto: prototipo CLI pequeño en Rust

La prueba ya confirmó lanzamiento, recibo JSON, lectura de salida y Ctrl+C de una sesión TUI. El paso siguiente debe comprobar que NexusOps puede encapsular esas operaciones con argumentos y errores tipados, sin conectar todavía agentes a Docker, APIs ni MCP.

Crear un binario temporal dentro de NexusOps, separado del producto, con estas operaciones:

1. `discover`: localizar `orca` y leer `orca --version`.
2. `status`: ejecutar `orca status --json` solo si el runtime está activo; devolver un estado reducido, sin IDs ni lista de capacidades.
3. `launch`: recibir una ruta de worktree seleccionada y un prompt de prueba; invocar `agent launch --surface terminal --json` con cada argumento separado.
4. `observe`: usar el handle devuelto para llamar `terminal read` y `terminal wait --for tui-idle`; modelar el turno completado aparte del proceso terminal.
5. `interrupt`: enviar `terminal send --interrupt` al handle emitido por el mismo lanzamiento y observar el resultado. No enviar CTRL+C a otros procesos ni cerrar terminales no creados por la prueba.

### Criterios para considerar viable el adaptador

- Los prompts con espacios, Unicode, comillas y saltos de línea llegan íntegros a Orca.
- stdout JSON, stderr, código de salida, timeout y JSON inválido quedan representados en errores tipados.
- Se diferencia el turno inactivo del agente de la salida del proceso terminal.
- La interrupción se liga a un handle y runtime concretos, y la cancelación observada se confirma con salida y estado.
- Las salidas persistidas excluyen prompts, IDs privados y credenciales salvo que la tarea requiera explícitamente conservarlos.
- La prueba usa exclusivamente el fixture descartable, no Code-Nexus.

Después de ese prototipo, repetir descubrimiento y ayudas en Kubuntu. Solo entonces decidir si la primera integración entregable debe depender de la CLI o si conviene implementar el servidor MCP de NexusOps como camino separado. La prueba en Windows no demuestra compatibilidad Linux, estabilidad entre versiones ni cancelación de procesos independientes.
