# Benchmark de inventario H1

## Reproducción

Usar el mismo código y Cargo.lock, Rust, CPython 3.10 o posterior y Docker CLI. Mantener ambos motores activos, los contenedores estables y una carga de fondo similar. Registrar el equipo y el modo de energía al compartir resultados. Evitar ejecutar dos series simultáneas.

Desde la raíz del repositorio en Windows ejecutar

```powershell
python .\tools\container-api-probe\benchmark-h1.py
```

Para actualizar la copia de trabajo existente de Kubuntu desde PowerShell ejecutar

```powershell
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\benchmark-h1.py charmandiox9@192.168.3.8:~/nexusops-h1/
```

En la sesión SSH, con GNU time instalado en `/usr/bin/time`, ejecutar

```bash
cd ~/nexusops-h1
python3 benchmark-h1.py
```

Si falta GNU time, se instala con `sudo apt install time`. En un checkout completo el script está en `tools/container-api-probe/`. Para una serie más larga añadir `--runs 50` en ambos equipos.

## Método

- El [script](../tools/container-api-probe/benchmark-h1.py) compila con `cargo build --release --locked -p nexus` y crea un workspace temporal. Usa las conexiones locales explícitas documentadas en [H1](MVP.md). No cambia el contexto global.
- Por cada motor y cliente realiza tres calentamientos, diez mediciones de latencia y diez de memoria. Alterna el orden de los clientes en cada ronda. Cada ejecución abre un proceso nuevo.
- El reloj monotónico mide desde antes de iniciar el proceso hasta recoger la salida y la terminación. Excluye compilación, configuración del workspace y validación. Incluye el trabajo propio de cada CLI, como leer configuración, negociar API y formatear la salida. No mide el modo interactivo ni aísla la latencia del servidor.
- Se compara `nexus containers list` con `docker --host … ps -a --no-trunc --format …`. Ambos solicitan ID completo, nombre, imagen, estado, descripción de estado y etiquetas Compose de proyecto y servicio. Se valida la igualdad de IDs frente a una referencia inicial por motor. Las representaciones de los demás campos pueden variar.
- La memoria es la mediana de los picos del proceso cliente. Windows usa PeakWorkingSetSize y Kubuntu usa RSS máximo de GNU time. Se excluyen Python, servicios, máquinas virtuales y procesos auxiliares. Comparar clientes dentro del mismo sistema y motor.
- El p95 usa el rango entero superior. Con diez muestras equivale al máximo. Los fallos incluyen los calentamientos y se excluyen de las estadísticas. Si hay errores, revisar y repetir la serie antes de comparar.
- El JSON local en `target/benchmarks/` contiene muestras, fallos, versiones y huellas del ejecutable y Cargo.lock. Omite IDs y nombres de contenedores. Un fallo produce un código de salida distinto de cero.

## Primera serie de Windows del 27 de diciembre de 2026

Windows 11 AMD64, Ryzen 5 7535HS, 12 procesadores lógicos, 15,3 GiB utilizables, Rust 1.98.1, CPython 3.13.5 y Docker CLI 28.4.0. Diez muestras por métrica y combinación, sin fallos. Informe local `h1-20261227T213555058895Z.json`.

| Motor y contenedores | Cliente | Mediana (ms) | p95 (ms) | Mediana del pico (MiB) |
| --- | --- | ---: | ---: | ---: |
| Docker Desktop 28.4.0 · 6 | NexusOps | 96,292 | 125,540 | 6,670 |
| Docker Desktop 28.4.0 · 6 | Docker CLI | 127,751 | 146,182 | 19,710 |
| Kiri 27.5.1 · 5 | NexusOps | 26,381 | 29,113 | 6,666 |
| Kiri 27.5.1 · 5 | Docker CLI | 75,267 | 84,693 | 19,648 |

## Primera serie de Kubuntu del 27 de diciembre de 2026

El resumen de terminal de Kubuntu registró diez muestras por métrica y combinación, sin fallos. El informe `h1-20261227T213839331423Z.json` quedó en el equipo remoto. Los 76 segundos de compilación quedan fuera de la latencia.

| Motor y contenedores | Cliente | Mediana (ms) | p95 (ms) | Mediana del pico (MiB) |
| --- | --- | ---: | ---: | ---: |
| Docker Engine 29.10.2 (API 1.57) · 0 | NexusOps | 25,931 | 26,906 | 4,711 |
| Docker Engine 29.10.2 (API 1.57) · 0 | Docker CLI | 40,845 | 42,235 | 30,816 |
| Kiri 27.5.1 (API 1.47) · 22 | NexusOps | 6,600 | 13,275 | 4,863 |
| Kiri 27.5.1 (API 1.47) · 22 | Docker CLI | 43,164 | 45,698 | 31,146 |

Frente a Docker CLI, la mediana de latencia de NexusOps fue un 36,5 % menor con Docker Engine y un 84,7 % menor con Kiri. La mediana del pico de memoria del cliente fue un 84,7 % y un 84,4 % menor, respectivamente. La reducción se calcula como `100 × (1 − NexusOps / Docker CLI)`.

## Alcance

En los cuatro destinos, NexusOps registró menor latencia mediana y menor pico mediano de memoria que Docker CLI. El inventario vacío de Docker en Kubuntu mide sobre todo el coste de iniciar el cliente y consultar el motor. Las diferencias de equipo, transporte y carga impiden atribuir los resultados al sistema operativo o al número de contenedores. Estas series tampoco estiman el consumo de una aplicación de escritorio.
