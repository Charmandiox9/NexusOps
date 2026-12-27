# Auditoría técnica de Bruno para NexusOps

**Recomendación pendiente de aprobación.** Abrir las colecciones existentes en modo de solo lectura. Separar la capacidad de mostrar una petición de la capacidad de enviarla con el mismo significado. Empezar con un subconjunto de REST y GraphQL sobre HTTP y mantener Bruno disponible para el resto.

## Evidencia y límites

Revisión estática de [usebruno/bruno v4.3.0](https://github.com/usebruno/bruno/tree/a025f49fe5f1e41e4244f96b554140b8f06ec420), correspondiente a la versión de escritorio detectada en Windows. Los paquetes internos tienen versiones propias. No se verificó el binario contra el commit ni se dio por instalada la CLI. No se abrieron colecciones privadas, ejecutaron scripts, enviaron peticiones ni midieron tiempos. No hay evidencia sobre el formato usado por Code-Nexus.

Para repetir el inventario desde una copia del repositorio de Bruno en PowerShell:

~~~powershell
git rev-parse HEAD
$files = git ls-files '*bruno.json' '*opencollection.yml' | Where-Object { $_ -cmatch '(^|/)(bruno\.json|opencollection\.yml)$' }
$files | Group-Object { Split-Path $_ -Leaf } | Select-Object Count, Name
($files | Group-Object { Split-Path $_ } | Where-Object Count -gt 1).Count
~~~

Se contaron 154 archivos bruno.json, 59 opencollection.yml y 21 directorios con ambos marcadores en el repositorio, incluidos datos de prueba. Son recuentos de archivos, sin validar el contenido de todas las colecciones. No indican popularidad ni cobertura del importador.

## Formatos y lectura

| Aspecto | Bruno clásico | OpenCollection |
| --- | --- | --- |
| Identificación | `bruno.json` | `opencollection.yml` |
| Configuración común | `collection.bru` y `bruno.json` | `opencollection.yml` y extensiones de Bruno |
| Carpeta | `folder.bru` | `folder.yml` |
| Lectura | [Filestore BRU](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/formats/bru/index.ts) delega en @usebruno/lang, que depende de [Ohm](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-lang/package.json). | [Filestore YAML](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/formats/yml/index.ts) separa colección, carpeta, petición y entorno. Usa [yaml y @opencollection/types](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/package.json). |

El [valor predeterminado de filestore](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/constants.ts) es yml. Tanto la [CLI](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-cli/src/utils/collection.js#L18-L31) como el [lector de escritorio para API spec](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/utils/collection-reader.js#L29-L49) buscan primero opencollection.yml. El [clasificador de escritorio](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/utils/mount.js#L87-L116) reconoce también la extensión .yaml en archivos internos. No inferir que cualquier YAML es una petición. El [lector de ítems](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/formats/yml/parseItem.ts) contempla diferencias entre versiones y scripts independientes.

**Propuesta.** Detectar ambos marcadores, mostrar cuál se eligió y avisar si coexisten. Si falla el formato elegido, presentar el error sin mezclar árboles ni cambiar de formato silenciosamente. Respetar exclusiones y límites de profundidad, tamaño y número de archivos. No seguir enlaces fuera de la carpeta autorizada. Conservar ruta relativa, orden, elementos deshabilitados, duplicados y campos desconocidos en el diagnóstico. Sin conversión, escritura ni archivos auxiliares en la colección. Priorizar el primer lector completo según una muestra representativa del usuario.

## Preparación y envío

La aplicación de escritorio delega desde Electron en [prepare-request.js](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/ipc/network/prepare-request.js#L391-L526) y [network/index.js](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/ipc/network/index.js). Usa Axios, integra autenticación y contempla cancelación, redirecciones y tiempos límite. [bruno-requests](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-requests/src/utils/http-https-agents.ts) gestiona agentes HTTP/HTTPS, proxy, CA y certificados cliente. La CLI comparte paquetes, pero tiene su propia [ruta de ejecución](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-cli/src/commands/run.js). La equivalencia entre escritorio y CLI debe comprobarse por caso.

1. **Herencia.** Se combinan cabeceras, scripts, variables y autenticación desde la colección y carpetas hasta la petición. Una petición sin script local puede depender de uno heredado. Conservar la distinción entre autenticación heredada, explícita y desactivada.
2. **Variables.** En [buildCombinedVars](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/ipc/network/interpolate-string.js#L4-L51) la prioridad observada, de menor a mayor, es entorno global → colección → entorno seleccionado → carpeta → petición → ejecución → entrada interactiva. El espacio `process.env` va aparte y se usa también al preparar el entorno. Esta precedencia corresponde a esa función. Probar cada campo antes de generalizarla.
3. **GraphQL.** El [lector YAML](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/formats/yml/items/parseGraphQLRequest.ts) conserva método, consulta y variables. El escritorio [convierte a JSON después de interpolar](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/ipc/network/index.js#L646-L655). Validar el objeto resultante antes de enviar. Una respuesta HTTP 200 con `errors` puede contener datos parciales. Exponer ambos campos y dejar explícita la condición de éxito del workflow.
4. **Autenticación.** El código incluye Basic, Bearer, API key, Digest, NTLM, OAuth 2, AWS v4 y otros mecanismos. La presencia de manejadores no demuestra fidelidad en todos los flujos. Si falta un método heredado, un certificado o un proxy obligatorio, bloquear el envío.
5. **Red.** Evaluar [reqwest::Client](https://docs.rs/reqwest/latest/reqwest/struct.Client.html) reutilizable por perfil de red y confianza. Configurar [redirecciones, proxy y tiempos límite](https://docs.rs/reqwest/latest/reqwest/struct.ClientBuilder.html) explícitamente. Probar confianza de CA en ambos sistemas. Verificación TLS activa, sin redirecciones automáticas ni reintentos de operaciones con efectos por defecto. Aislar cookies y credenciales entre proyectos y entornos. Acotar el cuerpo de respuesta incluso sin Content-Length.

## Scripts, pruebas y secretos

La [CLI](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-cli/src/commands/run.js#L84-L142) usa QuickJS por defecto en modo safe y Node VM en developer. El [runtime](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-js/src/runtime/script-runtime.js) y los [puentes de QuickJS](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-js/src/sandbox/quickjs/shims/bru.js#L293-L330) contemplan otras peticiones desde scripts. Abrir o previsualizar una colección no debe invocar la CLI, evaluar JavaScript, consultar redes, leer archivos referenciados ni cargar automáticamente .env.

El [serializador YAML](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/src/formats/yml/stringifyEnvironment.ts#L15-L30) conserva la referencia de un secreto sin incluir su valor. El [almacén local](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/store/env-secrets.js) y el [lector](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-electron/src/utils/collection-reader.js#L12-L27) gestionan valores por separado. No acceder al almacén privado de Bruno. Solicitar una vinculación explícita con credenciales locales de NexusOps. También pueden aparecer secretos literales en URLs, cabeceras y cuerpos. Excluir esos datos de trazas, errores e historial por defecto.

## Contrato mínimo propuesto para API Studio

| Etapa | Resultado | Condición para avanzar |
| --- | --- | --- |
| Leer | Documento con origen, formato, jerarquía y avisos | Sin efectos externos. Un archivo inválido no oculta los demás. |
| Resolver | Petición efectiva, procedencia por campo y dependencias faltantes | Herencia y variables soportadas. Las referencias secretas se muestran ocultas. |
| Previsualizar | Método, destino final, entorno y cambios de puerto | El usuario confirma el destino antes del primer envío o al cambiar de origen. |
| Enviar | Estado HTTP, respuesta limitada, duración y motivo de terminación | Solo por acción explícita. Separar fallo de transporte, HTTP, GraphQL y pruebas. |

**Candidato para el MVP.** REST con parámetros y cabeceras, texto o JSON, GraphQL POST con una operación y variables JSON, Basic y Bearer con referencias locales, variables estáticas y herencia verificable. Un método HTTP no determina por sí solo si una operación es segura.

**Solo vista previa cuando afecten al resultado.** Scripts, variables dinámicas, credenciales sin resolver, autenticación avanzada, ficheros, multipart, certificados cliente, cookies requeridas o políticas de red no implementadas. Las pruebas y aserciones sin soporte figuran como pendientes. No marcar una colección como aprobada porque el transporte haya respondido. Dejar para después edición bidireccional, introspección automática, suscripciones, gRPC y WebSocket.

### Integración con Kiri y Docker

Vincular explícitamente workspace, contexto, proyecto Compose, servicio, puerto interno y variable del entorno. Consultar el puerto publicado mediante el [proveedor de contenedores](kiri.md). Proponer un cambio local y temporal de la URL base, conservando esquema y ruta. Si hay varias réplicas, varios puertos o un destino remoto, exigir selección. No interpretar 0.0.0.0 como destino ni reenviar credenciales al cambiar host, esquema o puerto. Invalidar la asociación al cambiar de motor. Un HTTP 500 permite ofrecer los logs del servicio vinculado sin atribuirle automáticamente la causa.

## Pruebas de aceptación y medición

| Caso | Evidencia o preparación | Resultado exigido |
| --- | --- | --- |
| Dos marcadores | [Colección de prueba de Digest](https://github.com/usebruno/bruno/tree/v4.3.0/packages/bruno-cli/tests/integration/digest-auth/fixtures/collection) | Elegir YAML, avisar y no duplicar peticiones. Digest queda pendiente. |
| GraphQL con código | [BRU con interpolación](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-tests/collection/graphql/variable-interpolation.bru) | Detectar que el script prepara my_json y bloquear envío. Cero ejecuciones. |
| GraphQL sin consulta | [YAML del editor](https://github.com/usebruno/bruno/blob/v4.3.0/tests/graphql/query-builder/fixtures/collection/test-graphql.yml) | Representar la plantilla vacía y pedir una operación antes de enviar. |
| Formatos equivalentes | Construir un par sintético BRU/YAML con reglas heredadas, claves repetidas y campos deshabilitados | Comparar método, URL, parámetros, cabeceras y cuerpo capturados por un servidor local con lo enviado por Bruno 4.3.0. |
| Aislamiento | Secreto ficticio, redirección a otro puerto y destino Compose cambiado | Ninguna credencial llega al segundo origen. Ningún valor en trazas. |
| Solo lectura | Comparar rutas y contenido antes y después de abrir la colección | Cero cambios, cero solicitudes externas y diagnósticos por archivo. |

Ejecutar las pruebas de envío solo con datos sintéticos y servidores de bucle local. Separar lectura, resolución y transporte. Medir colecciones de 10, 100 y 1 000 peticiones en ambos formatos. Registrar versión, equipo, caché, tamaño de los cuerpos y reutilización de conexión. Para ejecuciones calientes, cinco calentamientos y 100 repeticiones con p50, p95 y errores. Medir por separado primera apertura y memoria del árbol de procesos. Comparar funciones equivalentes. No hay resultados de rendimiento todavía.

## Licencia y producto comercial

La [licencia raíz](https://github.com/usebruno/bruno/blob/v4.3.0/license.md) es MIT. Los diez archivos de licencia propios revisados bajo packages también indican MIT, incluidos [filestore](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-filestore/LICENSE.md), [lang](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-lang/license.md), [js](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-js/license.md) y [CLI](https://github.com/usebruno/bruno/blob/v4.3.0/packages/bruno-cli/license.md). Conservar los avisos de copyright y permiso si se distribuyen copias o partes sustanciales. Revisar por separado dependencias transitivas, recursos y condiciones de cualquier artefacto distribuido.

La [oferta comercial](https://www.usebruno.com/pricing) distingue Open Source, Pro, Ultimate y Enterprise. No se verificaron derechos sobre funciones exclusivas ni servicios alojados. Para el MVP se propone interoperar con archivos locales sin empaquetar Bruno, depender de una cuenta o ejecutar su CLI en segundo plano.

**Próxima decisión.** Identificar el formato y las funciones usadas en una colección representativa de Code-Nexus mediante un inventario local sin valores. Elegir el orden de implementación de los lectores con esa evidencia. Validar primero una petición REST y una GraphQL contra un servidor local y verificar que los casos incompatibles quedan bloqueados.
