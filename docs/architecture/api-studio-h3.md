# H3 — API Studio

**Estado: propuesta de diseño, implementación pendiente.** El objetivo es probar peticiones REST y GraphQL locales desde la CLI y abrir colecciones existentes de Bruno sin cambiar sus archivos. No se propone implementar scripting de Bruno ni reemplazar Bruno en H3.

## Evidencia de Bruno

La auditoría estática local corresponde a Bruno 4.3.0 en Windows y no demuestra qué formato o funciones usa Code-Nexus. La [documentación oficial actual de Bru Lang](https://docs.usebruno.com/bru-lang/language) marca el formato Bru como obsoleto y anuncia el fin del soporte en enero de 2028. Las colecciones nuevas usan OpenCollection YAML. Hay que mantener un lector de Bru por compatibilidad con colecciones existentes y añadir YAML como formato preferido.

Bruno ordena variables con runtime, request, folder, collection y environment. En la versión 4 la documentación informa que las escrituras hechas por APIs de scripts persisten en disco por defecto. Esto refuerza la decisión de mantener scripts fuera del primer runtime NexusOps.

## Alcance de H3

### H3.0 — Inventario representativo

Antes de implementar parsers, identificar una colección representativa de Code-Nexus. El inventario puede generarse localmente. Debe incluir extensiones y estructura de directorios, métodos, tipos de cuerpo, scopes, nombres de variables, auth por tipo, scripts presentes y capabilities por request. Debe excluir valores, contenido de body, URLs con credenciales, cabeceras, tokens, nombres de hosts y rutas personales.

El inventario determina qué subconjunto es útil. Sin esa muestra, la prioridad entre Bru y YAML y la matriz de compatibilidad quedan como propuestas.

### H3.1 — Lectura de colección

- Abrir un directorio de colección en modo lectura.
- Detectar OpenCollection YAML y archivos Bru sin escribir migraciones.
- Exponer requests y carpetas con ruta relativa, identificador estable, método y URL saneada.
- Preservar campos desconocidos en diagnóstico. No reinterpretarlos para ejecución.
- Distinguir formato no válido, desconocido, capability no soportada y error de filesystem.
- Rechazar symlinks que escapen la raíz de colección y validar límites de tamaño, profundidad y archivos.
- No cargar archivos secretos como variables compartidas automáticamente.

### H3.2 — Resolver variables

- Modelo inicial de scope: request > folder > collection > environment.
- Las variables runtime se crean dentro de una ejecución y no se guardan.
- No asumir precedencia hasta compararla con fixture controlada de Bruno y el inventario de Code-Nexus.
- Permitir inicialmente expresiones simples de variable con doble llave. Expresiones, filtros, referencias anidadas y código permanecen no soportados y bloquean el envío si alteran destino o contenido.
- Variables secretas se resuelven como referencias explícitas de la máquina. No leer archivos env automáticamente. Una variable requerida sin resolver detiene la ejecución.
- La vista de petición muestra valores redactados. El envío usa el valor en memoria sin imprimirlo.

### H3.3 — Envío HTTP controlado

REST y GraphQL comparten transporte HTTP con método, URL, headers, body, timeout, política de redirect y respuesta acotada. La UI futura no recibe acceso directo al socket desde el frontend.

- REST inicial: métodos comunes, query params, headers y cuerpos raw, text, JSON o form simples. Importación OpenAPI queda fuera.
- GraphQL inicial: POST JSON con query, variables opcionales y operationName opcional. No enviar introspection ni GraphQL subscriptions automáticamente.
- Desactivar scripts y tests pre-request y post-response. Si una request contiene scripts, marcarla no ejecutable. No saltar hooks silenciosamente.
- Auth inicial queda pendiente del inventario. No asumir que es seguro añadir Bearer o Basic antes de decidir Secrets y redacción.
- Seguir redirects solo según política explícita. Quitar Authorization si cambia el origen. No registrar contenido de request o response por defecto.
- Límite inicial propuesto: timeout de 30 s, respuesta de 10 MiB y redirect desactivado. Valores sujetos a prueba cotidiana.
- No escribir variables runtime ni alterar colecciones como efecto de ejecutar una request.
- Cancelar timeout o cierre de sesión debe soltar el future HTTP. El historial inicialmente no se persiste.

### H3.4 — Integración con Bruno

Abrir una colección no significa que toda ella sea ejecutable.

| Capability | H3 inicial |
| --- | --- |
| OpenCollection YAML y Bru | Lectura |
| HTTP REST | Subconjunto auditado |
| GraphQL sobre HTTP | POST JSON básico |
| Variables simples | Sí, scopes verificados |
| Scripts y tests | No, request bloqueada |
| Auth | Pendiente de inventario y política de Secrets |
| gRPC, WebSocket y SOAP | Fuera de H3 |
| OAuth y credenciales guardadas | Fuera hasta decidir Secrets |
| Escritura o conversión de colecciones | No |

Un reporte de compatibilidad explica por qué una request no se puede ejecutar y qué datos perdería una conversión. H3 no convierte colecciones.

## Contratos Rust propuestos

- CollectionReader: raíz → metadatos y requests normalizados.
- RequestDefinition: id, ruta relativa, método, URL template, headers, tipo de body, variables por scope, capabilities y bloqueos.
- VariableResolver: scopes explícitos → ResolvedRequest o UnresolvedVariable, sin persistencia.
- HttpExecutor: petición resuelta → ExecutionResponse o error tipado.
- ExecutionResponse: status, versión HTTP, duración, headers allowlisted y body truncado por bytes. No conserva valores secretos.
- ExecutionPolicy: timeout, límite de respuesta, redirects y allowlist de origen.

Las dependencias HTTP/TLS y YAML requieren revisión de licencia, mantenimiento, tamaño y comportamiento Windows/Kubuntu antes de incorporarlas al lockfile. Mantener parsers detrás de traits para no acoplar dominio al formato.

## Riesgos y controles

| Riesgo | Control requerido |
| --- | --- |
| Colección local maliciosa | Parser sin ejecutar scripts, límites de lectura y paths confinados |
| SSRF o acceso a servicios internos | Política de destino visible y decisión de alcance antes de enviar |
| Fuga por redirects | Desactivados inicialmente y Authorization removido al cambiar de origen si se habilitan |
| Secretos en YAML, Bru, body o logs | No imprimir valores, detectar campos sensibles y redactar reportes |
| Parsear un feature y alterar su significado | Capability explícita y bloqueo si hay scripts o construcciones desconocidas |
| Respuesta enorme | Timeout, máximo de bytes y streaming acotado |
| Headers de respuesta sensibles | Lista pequeña por defecto y redacción |
| Precedencia incompatible con Bruno | Fixture diferencial con nombres y valores sintéticos |

## Condiciones de cierre

1. Inventario seguro de una colección representativa, sin valores ni secretos.
2. Fixtures de OpenCollection YAML y Bru para requests soportadas y bloqueadas.
3. Diferencial de precedencia de variables frente a Bruno con casos sintéticos.
4. REST y GraphQL contra servidores locales controlados en Windows y Kubuntu.
5. Pruebas de URL, redirect, TLS, timeout, cancelación y límite de respuesta.
6. Confirmar que parser y ejecución no escriben en colecciones, environment files ni archivos env.
7. Auditar dependencias, licencias, errores y captura de secretos.
8. Benchmarks reproducibles para peticiones pequeñas y respuestas próximas al límite.

## Primer paso implementable

Completar H3.0 con una colección representativa de Code-Nexus. Si no se puede compartir, ejecutar un script local que informe solo extensiones, conteos, métodos, scopes, tipos de auth, tipos de body y presencia de scripts. No imprimir nombres sensibles ni valores. Tras revisar esa matriz, implementar fixtures del parser y cerrar la precedencia de variables antes del executor HTTP.

## Fuentes

- [Bru Lang y estado de deprecación](https://docs.usebruno.com/bru-lang/language)
- [JavaScript API y precedencia de variables](https://docs.usebruno.com/testing/script/javascript-reference)
- [OpenCollection YAML como formato recomendado](https://docs.usebruno.com/introduction/quick-start)
