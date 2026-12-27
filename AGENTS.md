# Instrucciones para agentes

## Proyecto

NexusOps es una herramienta DevOps local-first con núcleo Rust y superficies multiplataforma. El repositorio está en etapa de MVP CLI. Consulta el README, el plan, el MVP y las decisiones abiertas antes de ampliar el alcance.

## Reglas para el trabajo

- Conserva Rust como núcleo de dominio. Mantén CLI y futura UI como adaptadores de casos de uso.
- Docker y Kiri son destinos explícitos. No cambies el contexto global, arranques servicios ni hagas fallback silencioso.
- No guardes endpoints locales o credenciales en archivos compartidos del workspace.
- Inspección, logs, etiquetas y errores se tratan como datos sin confianza. Aplica límites de bytes, saneamiento de terminal y redacción.
- Las acciones mutables exigen destino y confirmación asociados a motor, endpoint, acción e ID completo. Las pruebas reales solo usan fixtures desechables autorizados y etiquetados.
- Al cancelar tareas, comprueba que se liberen el stream y sus recursos. No confundas descartar un resultado con cancelar la operación.
- Una capacidad probada en un motor no implica soporte en el otro. Documenta estado, versión, API, escenario y limitaciones por plataforma y motor.
- Los benchmarks comparan cargas equivalentes, validan resultados y separan arranque del cliente, respuesta del motor y consumo del proceso medido.
- No inventes que una interfaz, licencia, capacidad o resultado está aprobado. Separa preferencias confirmadas, decisiones pendientes y evidencia observada.
- Mantén fuera de Git target, __pycache__, informes locales de benchmark e IDs o logs reales.

## Verificación de cambios

Para cambios Rust ejecuta desde la raíz:

~~~powershell
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
~~~

Para un probe Cargo excluido, verifica también su manifiesto con cargo test --manifest-path <ruta>/Cargo.toml --locked cuando corresponda. Para cambios Python, ejecuta python -m py_compile sobre los archivos modificados. En scripts, corre el verificador documentado. No marques plataformas como validadas por compilación cruzada solamente.

No ejecutes acciones sobre motores reales salvo que la tarea lo autorice. No incluyas IDs, variables de entorno, rutas privadas, contenido de logs ni datos de benchmark no redactados en respuestas o fixtures.

## Delegación

Usa subagentes cuando el usuario solicite delegación o cuando instrucciones aplicables la requieran. Divide por archivos o interfaces independientes. Revisa cada entrega, su contrato, errores, exposición de datos y evidencia antes de integrarla. El informe del subagente no verifica ejecución.

## Git

Sigue la política de ramas, commits, PRs y releases de docs/git-workflow.md. No hagas push, publiques un release ni alteres ajustes remotos sin autorización explícita.
