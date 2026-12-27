# Decisiones arquitectónicas pendientes

Estado: registro inicial para definición. Las recomendaciones son propuestas hasta aprobación explícita. Las preferencias confirmadas se separan de opciones técnicas no aceptadas.

## Confirmado

- DevOps Hub local-first, modular, Windows y Kubuntu.
- Núcleo en Rust.
- Prioridades: rendimiento, seguridad, interoperabilidad y utilidad cotidiana.
- Se alterna entre Docker Desktop y Kiri en Windows, y Docker Engine y Kiri en Kubuntu.
- Preferencia por conservar el motor Kiri y evaluar sustituir su interfaz gradualmente.
- Integración con Orca sin intentar reemplazar agentes o servicios.
- No hay implementación de producto.
- Las metas de rendimiento previas son aspiracionales, no mediciones.

## Decisiones pendientes

### A-001 Alcance y orden del MVP

**Pregunta:** qué recorrido debe quedar listo primero y qué significa terminado.

**Propuesta:** workspace local, selección explícita de motor y listado de contenedores. API Studio y Workflow Engine siguen en fases posteriores.

**Evidencia:** Docker CLI verificó lectura de versión y lista en Kubuntu para Docker Engine y Kiri. En Windows ambos motores no estaban activos durante la inspección.

**Criterio:** abrir workspace, seleccionar motor, ver únicamente su inventario y alternar sin cambiar el contexto global de Docker.

### A-002 Procesos y propiedad del estado

**Pregunta:** núcleo dentro del desktop, CLI independiente o daemon compartido.

**Propuesta:** biblioteca Rust con casos de uso compartidos por CLI. Posponer Tauri y daemon hasta medir el primer flujo. No introducir daemon persistente aún.

**Reconsiderar cuando:** una función deba sobrevivir al cierre de UI o varios clientes requieran estado compartido.

### A-003 Contrato de contenedores

**Pregunta:** un cliente Docker Engine API común o adaptadores específicos.

**Propuesta:** cliente común, negociación por conexión y capacidades explícitas. No identificar producto solo por versión de servidor.

En [las pruebas de H1](../MVP.md#validación-de-bollard), Bollard negoció API 1.41 en los cuatro destinos. Los IDs de inventario coincidieron con Docker CLI en Windows y Kubuntu, tanto con Docker como con Kiri. Esta evidencia cubre la lectura de inventario.

**Criterio:** IDs iguales a Docker CLI en los cuatro destinos, con API negociada y sin cruce de resultados.

### A-004 Contextos y motores

**Pregunta:** uno activo o varios y qué se persiste.

**Propuesta:** varios motores disponibles, uno seleccionado por workspace y equipo. Conexiones independientes. No modificar contexto global ni redirigir automáticamente.

### A-005 Configuración del workspace

**Pregunta:** formato, versión, rutas relativas y datos por equipo.

**Propuesta:** archivo portable con rutas relativas cuando sea posible. Endpoints locales, IDs y credenciales quedan fuera del archivo compartido. El nombre y formato siguen pendientes.

### A-006 Eventos y consistencia

**Propuesta:** eventos acotados con correlación y reconciliación con fuente de verdad. Kiri tiene colas finitas, por lo que no depender exclusivamente de eventos.

**Pendiente:** backpressure, orden, idempotencia, reintentos y persistencia.

### A-007 Bruno y HTTP

**Propuesta:** leer colecciones en solo lectura. Inventariar Code-Nexus antes de elegir el orden de parser. Preferir OpenCollection YAML y mantener lectura de Bru por compatibilidad. REST y GraphQL HTTP con capabilities explícitas. Scripts y tests bloquean ejecución. Auth queda pendiente de política de Secrets.

**Pendiente:** colección representativa, precedencia verificada, política de destinos, auth, TLS, redirects y comportamiento GraphQL.

### A-008 Workflows

**Propuesta:** posponer DSL hasta validar casos de uso reutilizables. Empezar secuencial, cancelable, con logs acotados y aprobación por acción con efectos.

**Pendiente:** persistencia, recuperación, retry, timeout, idempotencia, secretos y evolución de formato.

### A-009 Orca y MCP

**Propuesta:** integración Orca opcional mediante frontera de proveedor. Orca 1.4.324 lanzó y permitió interrumpir una tarea TUI en un worktree de prueba. MCP como herramienta de NexusOps es un camino separado.

**Pendiente:** Kubuntu, compatibilidad entre versiones, procesos fuera de TUI y transporte MCP local.

### A-010 Permisos

**Propuesta:** capacidades por operación, separando lectura, red y escritura. Aprobación contextual para efectos destructivos y despliegue. Secretos fuera de logs por defecto.

**Pendiente:** política persistente por workspace, daemon y auditoría local.

### A-011 Persistencia

**Propuesta:** no añadir SQLite hasta que exista estado que deba sobrevivir reinicio. Archivos del usuario son fuente de verdad de workspace y colecciones.

**Pendiente:** migraciones, cifrado, backup, concurrencia y limpieza.

### A-012 UI y distribución

**Propuesta:** medir prototipo mínimo de UI luego de validar núcleo por CLI. Incluir árbol completo de procesos en mediciones.

**Pendiente:** Tauri 2, frontend, firma, instalador, actualizaciones y licencia.

### A-013 Benchmarks

**Propuesta:** fijar protocolo antes de optimizar. Igual hardware, carga, motores y muestreo. Medir p50/p95, errores y RAM/CPU del árbol completo.

**Pendiente:** hardware comparable, carga reproducible y umbrales. No convertir metas anteriores en resultados.

### A-014 Dependencias y licencia

**Propuesta:** revisar licencia, mantenimiento, seguridad y soporte multiplataforma antes de añadir cada crate; conservar lockfiles y avisos.

**Pendiente:** licencia del producto y dependencias transitivas.

## Registro

| ID | Tema | Estado |
| --- | --- | --- |
| A-001 | Alcance del MVP | Propuesta |
| A-002 | Procesos y estado | Propuesta |
| A-003 | Adaptador de contenedores | Propuesta |
| A-004 | Selección de motores | Propuesta |
| A-005 | Formato workspace | Pendiente |
| A-006 | Eventos | Pendiente |
| A-007 | API Studio | Pendiente |
| A-008 | Workflows | Pendiente |
| A-009 | Orca y MCP | Propuesta |
| A-010 | Permisos | Pendiente |
| A-011 | Persistencia | Pendiente |
| A-012 | UI y distribución | Pendiente |
| A-013 | Benchmarks | Pendiente |
| A-014 | Dependencias y licencia | Pendiente |
