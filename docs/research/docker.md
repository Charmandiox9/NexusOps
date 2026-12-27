# Motores de contenedores en NexusOps

Inventario de desarrollo para la fase 0. Las observaciones corresponden a dos equipos y momentos distintos. No hay mediciones de rendimiento.

## Uso confirmado

El usuario alterna entre Kiri y Docker Desktop en Windows y entre Kiri y Docker Engine en Kubuntu. Queda abierta la necesidad de gestionar ambos motores simultáneamente.

La preferencia actual es conservar el motor de Kiri y evaluar la sustitución gradual de su interfaz de gestión. Desarrollar un runtime propio queda fuera del alcance propuesto.

## Inventario

| Dato | Windows | Kubuntu |
| --- | --- | --- |
| Entorno | WSL 2, distribuciones kiri y docker-desktop detenidas al consultar | Ubuntu 26.04.1 LTS, x86_64, kernel 7.0.0-48-generic |
| Docker CLI / Compose | 28.4.0 / v2.39.2-desktop.1 | 29.10.2 / v5.8.1 |
| Docker | Desktop 4.46.0, motor inaccesible al consultar | Motor consultado 29.10.2, overlayfs, 4 CPU, 10 356 740 096 bytes de RAM visibles |
| Kiri CLI | 0.3.3 | 0.3.0 |
| Contextos | default, desktop-linux (seleccionado), kiri | default (seleccionado), kiri |

En Windows se inspeccionaron los contextos desktop-linux (`npipe:////./pipe/dockerDesktopLinuxEngine`) y kiri (`npipe:////./pipe/kiri`). Falta probar las conexiones con los motores activos.

## Resultados de lectura en Kubuntu

Ambos servicios estaban activos. El usuario verificó los dos contextos con la CLI de Docker mediante la prueba siguiente.

| Contexto | Destino observado | Versión anunciada por el servidor | API anunciada | Contenedores totales |
| --- | --- | --- | --- | ---: |
| `default` | `unix:///var/run/docker.sock` | 29.10.2 | 1.57 | 0 |
| `kiri` | `unix:///run/kiri/docker.sock` | 27.5.1 | 1.47 | 22 |

El listado incluye contenedores detenidos. Se desconoce cuántos estaban en ejecución y a qué proyectos pertenecían. Kiri CLI informó 0.3.0. El valor 27.5.1 corresponde al campo de versión que expone el servidor a Docker. La prueba no identifica la versión de API negociada para el listado ni valida un cliente Rust.

## Prueba de lectura en Kubuntu

Ejecutar como usuario habitual. El bloque omite destinos distintos de los sockets locales observados. No cambia el contexto persistente ni imprime nombres de contenedores.

```bash
for ctx in default kiri; do
  echo "=== $ctx ==="
  host=$(docker context inspect "$ctx" --format '{{.Endpoints.docker.Host}}') || continue
  case "$host" in
    unix:///var/run/docker.sock|unix:///run/docker.sock|unix:///run/kiri/docker.sock) echo "$host" ;;
    *) echo "Destino sin verificar, omitido"; continue ;;
  esac
  docker --context "$ctx" version --format 'Server={{.Server.Version}} API={{.Server.APIVersion}}'
  ids=$(docker --context "$ctx" container ls -a -q) || continue
  printf '%s\n' "$ids" | awk 'NF {n++} END {print "Contenedores:", n+0}'
done
```

Registrar por separado el resultado de cada operación. Dos contextos podrían apuntar al mismo motor.

## Propuesta pendiente de validación

Para el MVP se propone un motor activo por workspace, con selección local a cada equipo. Mostrar el contexto y su destino sin modificar el contexto global de Docker.

### Criterios de aceptación propuestos

- Cambiar de Docker a Kiri y volver en el mismo workspace en ambos sistemas. Verificar que el contexto global permanece intacto.
- Al cambiar, descartar los resultados pendientes del motor anterior y listar únicamente los contenedores del motor seleccionado.
- Si el destino elegido está inaccesible, mostrar el error y permitir elegir otro motor explícitamente. Nunca redirigir acciones de forma automática.

La primera prueba en Rust debería consultar la versión y listar los contenedores en ambos sockets, negociando la API por conexión. Comparar los identificadores con la CLI en cada contexto bajo una carga estable, sin fijar los recuentos observados como valores esperados. Repetir en Windows con sus canales locales. Evaluar logs, salud, puertos y Compose por separado antes de decidir si basta un adaptador común.

## Prueba de Bollard

Se añadió [container-api-probe](../../tools/container-api-probe/README.md) con Bollard 0.22.0. Se compila en Windows. Su transporte de named pipe llegó a la solicitud de negociación en ambos endpoints, pero la negociación falló porque los motores estaban detenidos. No se arrancaron servicios.

Se preparó [check-kubuntu.sh](../../tools/container-api-probe/check-kubuntu.sh) para ejecutar Bollard y Docker CLI contra cada contexto, comparar los IDs localmente y reportar solo conteos y versiones. El usuario lo ejecutó en Kubuntu y ambos contextos coincidieron.

### Resultados Bollard en Kubuntu

El script se ejecutó en Ubuntu 26.04.1 con ambos motores activos. Las rutas de contexto coincidieron con los sockets esperados.

| Contexto | Socket | API usada por Bollard | Servidor | API anunciada por servidor | Bollard | CLI | IDs iguales |
| --- | --- | ---: | --- | ---: | ---: | ---: | --- |
| default | /var/run/docker.sock | 1.41 | 29.10.2 | 1.57 | 0 | 0 | Sí |
| kiri | /run/kiri/docker.sock | 1.41 | 27.5.1 | 1.47 | 22 | 22 | Sí |

Bollard negoció correctamente usando API 1.41 en ambos motores. El script comparó localmente los IDs completos ordenados. Los resultados confirman inventario de solo lectura mediante Unix sockets para estas versiones y cargas. No validan operaciones de escritura, eventos, logs, Windows named pipes ni otras versiones.

La negociación quedó en API 1.41 porque es la versión inicial configurada por el probe y ambos servidores la aceptan. No se intentó seleccionar la versión más alta anunciada por cada servidor. Para H1 esto ofrece una API común, pero falta confirmar que los campos y filtros requeridos estén completos en 1.41.

### Resultados Bollard en Windows

Con Docker Desktop y Kiri activos, Bollard 0.22.0 conectó por named pipe, negoció API 1.41 y listó todos los contenedores. Los conjuntos de IDs completos ordenados coincidieron con Docker CLI.

| Contexto | Endpoint | Servidor | API anunciada | Bollard | CLI | IDs iguales |
| --- | --- | --- | ---: | ---: | ---: | --- |
| desktop-linux | npipe:////./pipe/dockerDesktopLinuxEngine | 28.4.0 | 1.51 | 6 | 6 | Sí |
| kiri | npipe:////./pipe/kiri | 27.5.1 | 1.47 | 5 | 5 | Sí |

La prueba fue de solo lectura. Docker Desktop tenía seis contenedores totales y Kiri cinco en ese momento. Antes de la consulta, Kiri informó cero en ejecución y cinco detenidos. Estos recuentos son observaciones de esa ejecución, no expectativas fijas. El estado de ejecución de los contenedores Docker Desktop no se registró.

### Conclusión de compatibilidad para inventario

En las versiones y sockets probados, Bollard negoció la versión común 1.41 y obtuvo el mismo inventario que Docker CLI en los cuatro destinos: Docker Engine y Kiri por Unix socket en Kubuntu, Docker Desktop y Kiri por named pipe en Windows. Esto valida el listado con all=true y los IDs devueltos. No valida otros filtros, inspect, logs, eventos, estadísticas ni mutaciones.

La [documentación de Docker](https://docs.docker.com/engine/manage-resources/contexts/) describe la selección por comando. Kiri [0.3.0](https://github.com/libracoder/kiri/tree/v0.3.0) y [0.3.3](https://github.com/libracoder/kiri/tree/v0.3.3) documentan la interfaz Docker. El alcance real de cada versión se comprobará en el equipo correspondiente.
