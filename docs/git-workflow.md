# Política Git de NexusOps

## Rama principal

- main debe contener cambios revisados y verificables.
- El trabajo nuevo se hace en ramas cortas desde main.
- No se integra directamente en main ni se reescribe historia compartida.
- La protección de rama debe exigir PR y checks. Como todavía no hay workflow CI, estos requisitos se aplican manualmente hasta que se añada CI.
- Una rama de varios días se actualiza con main mediante merge o rebase local antes del PR. No hagas force-push de una rama compartida.

## Nombres de rama

Usa un tipo y una descripción breve en minúsculas:

- feat/container-inspect
- fix/log-cancellation
- docs/git-workflow
- test/kiri-follow
- chore/dependency-audit
- perf/inventory-startup

Incluye el número de issue cuando exista, por ejemplo feat/42-compose-groups.

## Commits

Usa Conventional Commits con asunto imperativo y alcance opcional:

~~~text
feat(core): inspect containers by full ID
fix(cli): cancel stale log streams
docs: document H2 validation
test(kiri): verify stopped container logs
chore(deps): update Bollard lockfile
perf(cli): reduce inventory allocations
~~~

- Un commit representa un cambio coherente y deja el árbol compilable cuando sea práctico.
- Separa implementación, pruebas y documentación cuando cada parte tenga una revisión independiente.
- Asuntos de hasta 72 caracteres, sin punto final. Cuerpo opcional con motivo, efectos, pruebas y limitaciones.
- No agregues secretos, logs reales, IDs de usuario, binarios de build, carpetas target o resultados privados.
- Conserva Cargo.lock del workspace y de cada probe ejecutable. No regeneres un lockfile por formato o documentación.
- No uses amend sobre commits publicados. Para commits locales puedes corregir antes de abrir el PR.

## Pull requests

- Cada PR sale de una rama y tiene un objetivo observable. Divide cambios grandes por hito o contrato.
- Usa un título Conventional Commit, que también será el asunto del squash commit.
- Describe propósito, decisiones de alcance, cambios, pruebas con comandos y resultado, plataformas y motores cubiertos, riesgos y evidencia.
- Enlaza los issues que resuelve. Añade capturas solo si la interfaz las requiere y están libres de datos sensibles.
- Antes de pedir revisión, comprueba formato, pruebas, Clippy y limpieza de git status. Las pruebas de motor identifican Windows o Kubuntu y Docker o Kiri por separado.
- La revisión comprueba contrato público, fallos, límites de recursos, cancelación, seguridad, compatibilidad de configuración y documentación.
- No mezcles refactors sin relación ni cambios de formato masivos con comportamiento.
- Una aprobación no reemplaza checks ni evidencia de ejecución para requisitos multiplataforma.
- Estrategia inicial de merge: squash merge. El título del PR produce el Conventional Commit en main. Borrar la rama después de integrar.

### Plantilla breve

~~~markdown
## Objetivo

## Cambios

## Verificación
- [ ] cargo fmt --all -- --check
- [ ] cargo test --workspace --locked
- [ ] cargo clippy --workspace --all-targets --locked -- -D warnings
- [ ] Prueba por sistema y motor, o motivo por el que no aplica

## Riesgos y limitaciones

## Evidencia
~~~

## Versiones, tags y releases

- El producto no tiene versión publicada ni licencia elegida. Los crates empiezan en 0.1.0. Los cambios incompatibles antes de 1.0.0 incrementan minor, y fixes compatibles incrementan patch.
- Usa SemVer para crates y aplicación. Fija una versión coherente del workspace en un solo PR.
- Los tags de release son anotados y llevan prefijo v, como v0.2.0-alpha.1 o v0.2.0. Cada tag apunta a un commit de main ya integrado.
- No muevas ni reutilices tags publicados. Un arreglo posterior crea versión y tag nuevos.
- Un release debe incluir notas de cambios, compatibilidad probada, binarios reproducibles cuando existan, checksums y referencia al commit. No afirmes firma hasta que el pipeline la produzca.
- Los prereleases se identifican con sufijo SemVer. Un release estable requiere licencia elegida, auditoría de licencias y dependencias, pruebas de ambos sistemas y política de soporte.
- Por ahora se permiten commits y tags locales de prueba. Publicar tags, GitHub Releases o artefactos requiere aprobación explícita.

## Automatización y configuración remota

- Esta política no crea protecciones remotas por sí sola. Configurar en GitHub main como protegida cuando exista un workflow CI.
- Checks iniciales recomendados: format, tests y Clippy sobre Windows y Ubuntu. Las pruebas con motores locales permanecen como checks de integración manuales o runners propios.
- Añadir CI y firma de releases en PRs separados, con versiones fijadas de acciones y permisos mínimos.
- No activar publicación automática de paquetes o releases mientras no se decidan licencia y canal de distribución.
