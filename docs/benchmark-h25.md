# H2.5 · Inspección, logs y Compose

## Reproducir

Desde la raíz de NexusOps con Rust, Python 3.10+, Docker CLI y el complemento Compose, ejecutar `python tools/container-api-probe/benchmark-h25.py`. El script usa las imágenes locales de H2 en Windows y `busybox:1.37` en Kubuntu. No descarga imágenes. Requiere un shell compatible con Alpine o BusyBox. Ambos motores deben estar activos.

Para actualizar la copia de Kubuntu desde PowerShell ejecutar

~~~powershell
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\benchmark-h25.py .\tools\container-api-probe\h25_latency.py .\tools\container-api-probe\h25_memory.py charmandiox9@192.168.3.8:~/nexusops-h1/
~~~

En la sesión SSH ejecutar

~~~bash
cd ~/nexusops-h1
cargo test --workspace --locked
python3 benchmark-h25.py
~~~

Para aislar un fallo usar `--engine docker` o `--engine kiri`. La opción `--setup-only` comprueba Compose y limpieza sin tomar medidas. Una serie más larga puede usar `--runs 50 --seconds 120`. Los JSON en `target/benchmarks/h25-*.json` contienen muestras, versiones y la huella del binario. Cualquier fallo invalida la comparación del escenario afectado.

## Qué se mide

1. El [programa principal](../tools/container-api-probe/benchmark-h25.py) compila con `--release --locked`. En cada motor crea un proyecto Compose único sin red ni puertos publicados. Compara la salida de `nexus containers projects` con los IDs y las etiquetas de un servicio finalizado y dos réplicas activas. Antes de eliminar los contenedores verifica el ID completo, la etiqueta de la ejecución, el proyecto y el servicio.
2. El [módulo de latencia](../tools/container-api-probe/h25_latency.py) cronometra procesos nuevos hasta recoger la salida. Excluye construcción y validación. Alterna el orden de los clientes, realiza tres calentamientos y diez mediciones por celda. El p95 por rango superior equivale al máximo con diez muestras. Para inspección se valida identidad y estado finalizado. Docker CLI formatea esos dos campos mientras NexusOps imprime su vista de inspección. Los logs se comparan línea a línea con las últimas 100, 1000 o 5000 líneas de una secuencia conocida.
3. El [módulo de memoria](../tools/container-api-probe/h25_memory.py) abre dos seguimientos simultáneos sobre la misma réplica con una línea por segundo. Muestrea el conjunto residente del cliente aproximadamente cada 250 ms durante 30 s. Comprueba continuidad, solapamiento y que ambos clientes sigan activos. Una línea en los extremos puede variar según el arranque. El máximo observado puede omitir picos breves. Esta ventana no permite descartar fugas a largo plazo. La cancelación con Ctrl+C se valida aparte en el recorrido de ciclo de vida.

Las comparaciones son entre clientes dentro de cada motor. Los tiempos incluyen el arranque y la configuración del cliente. No extrapolar a una UI o a la memoria del motor.

## Windows · 27 de diciembre de 2026

Docker Desktop 28.4.0 con API anunciada 1.51, Kiri 27.5.1 con API anunciada 1.47 y Compose v2.39.2-desktop.1. La carga usó respectivamente `nginx:1.28-alpine` y `node:22-alpine` como proveedores del shell. El JSON local `h25-20261227T220620844758Z.json` registra 160 mediciones y 48 calentamientos sin fallos.

| Motor | Operación | NexusOps mediana / p95 (ms) | Docker CLI mediana / p95 (ms) |
| --- | --- | ---: | ---: |
| Docker | Inspección | 37,483 / 46,297 | 68,623 / 79,278 |
| Docker | 100 líneas | 39,926 / 44,012 | 73,781 / 78,957 |
| Docker | 1000 líneas | 50,938 / 61,936 | 81,093 / 103,292 |
| Docker | 5000 líneas | 79,763 / 99,311 | 116,184 / 121,257 |
| Kiri | Inspección | 21,460 / 33,744 | 60,476 / 78,814 |
| Kiri | 100 líneas | 22,300 / 36,402 | 61,160 / 77,632 |
| Kiri | 1000 líneas | 25,120 / 34,096 | 65,351 / 78,139 |
| Kiri | 5000 líneas | 37,568 / 42,956 | 72,525 / 94,007 |

| Motor | NexusOps mediana / máximo (MiB) | Docker CLI mediana / máximo (MiB) | Secuencia común |
| --- | ---: | ---: | --- |
| Docker | 6,566 / 6,566 | 19,316 / 19,316 | 30 líneas sin saltos |
| Kiri | 6,281 / 6,281 | 19,301 / 19,305 | 30 líneas sin saltos |

Ambos motores conservaron las dos réplicas en la agrupación. Se verificó la limpieza por etiqueta y la conservación del contexto Docker.

## Kubuntu · 27 de diciembre de 2026

Ubuntu AMD64. Docker Engine 29.10.2 con API 1.57 y Kiri 27.5.1 con API 1.47. Ambos motores usaron BusyBox 1.37 con el mismo digest, una réplica finalizada con 5000 líneas y una réplica que emitió 30 líneas en 30 segundos. No hubo fallos. El informe remoto quedó en `target/benchmarks/h25-20261227T220936785478Z.json`.

| Motor | Operación | NexusOps mediana / p95 (ms) | Docker CLI mediana / p95 (ms) |
| --- | --- | ---: | ---: |
| Docker Engine | Inspección | 9,935 / 11,088 | 29,377 / 30,209 |
| Docker Engine | 100 líneas | 10,956 / 12,187 | 30,178 / 31,588 |
| Docker Engine | 1000 líneas | 15,634 / 16,990 | 34,740 / 35,790 |
| Docker Engine | 5000 líneas | 38,183 / 38,883 | 58,428 / 66,315 |
| Kiri | Inspección | 3,174 / 3,511 | 28,409 / 29,261 |
| Kiri | 100 líneas | 3,391 / 3,764 | 29,318 / 34,708 |
| Kiri | 1000 líneas | 4,641 / 5,037 | 31,355 / 34,387 |
| Kiri | 5000 líneas | 9,034 / 10,392 | 39,772 / 45,720 |

| Motor | NexusOps mediana / máximo (MiB) | Docker CLI mediana / máximo (MiB) | Secuencia común |
| --- | ---: | ---: | --- |
| Docker Engine | 4,590 / 5,344 | 31,781 / 31,781 | 30 líneas sin saltos |
| Kiri | 5,246 / 5,250 | 31,473 / 31,473 | 30 líneas sin saltos |

No se produjeron errores y los proyectos Compose descartables se limpiaron en ambos motores.

## Resultado conjunto de H2.5

Windows y Kubuntu pasaron inspección, logs de 100/1000/5000 líneas y seguimiento simultáneo en Docker y Kiri. En estos escenarios NexusOps tuvo menor latencia mediana y menor consumo residente observado que Docker CLI. Las pruebas verifican el cliente, no los servicios, la UI futura ni picos de memoria menores que el intervalo de muestreo.
