# Tasks — maquina-que-no-llega

Vía completa. Un commit atómico por tarea, con referencia
`(maquina-que-no-llega N.M)` y sin trailers de co-autoría. Nada de esto se
implementa hasta que el mantenedor apruebe la propuesta y responda sus cuatro
decisiones.

## 1. La regla

- [ ] 1.1 `scripts/rerun-unacquired.mjs`: `unacquired(job, annotations)` con
  las tres pruebas de design D2, sin tocar la red — escenarios «Un trabajo que
  ejecutó un paso no se relanza» y «Sin la declaración de la plataforma no se
  relanza»
- [ ] 1.2 `decide(run, jobs, annotations, policy)` con las condiciones de
  design D3 y el cupo de D4; devuelve la acción y su razón — escenarios «Un
  trabajo sin máquina se relanza», «Un fallo real junto a un trabajo sin máquina
  no se relanza», «Una ejecución cancelada no se relanza», «Otra rama u otro
  repositorio no se relanzan», «El máximo agotado se declara» y «Un
  relanzamiento hecho por una persona cuenta»
- [ ] 1.3 `scripts/rerun-unacquired.test.mjs` con las respuestas reales del
  2026-12-23 como fixtures (design, «Cómo describe la API un trabajo que
  ninguna máquina tomó») y una por cada rama de la decisión; `ci.yml` la corre
  junto a la de `automatic-release.mjs`; gate: `node --test`

## 2. El flujo

- [ ] 2.1 La parte que habla con la API: leer la ejecución, sus trabajos y sus
  anotaciones, esperar, volver a leer y relanzar los trabajos fallidos; el
  resumen de design D6 — escenarios «Si alguien ya la relanzó no se relanza otra
  vez» y «Cada decisión queda escrita»; pruebas con una API falsa, como las de
  `automatic-release.test.mjs`
- [ ] 2.2 `.github/workflows/retry.yml` según design D5, con el ensayo a mano
  de D10 — escenario «El ensayo no relanza»; gate: los controles estructurales
  que ya recorren todo flujo (pines, permisos de solo lectura arriba, bloques)
- [ ] 2.3 `core/meltemid/tests/release.rs`: el control nuevo de design D9 —
  escenario «El job que relanza solo puede relanzar»: un solo permiso de
  escritura, ningún secreto, ningún entorno, ninguna llamada que lance, cancele
  o borre una ejecución

## 3. Documentación

- [ ] 3.1 `docs/release.md` y `docs/es/release.md`: que una publicación puede
  tardar cuando GitHub no entrega una máquina, que el pipeline lo reintenta
  solo y dónde se ve; sin prometer un plazo
- [ ] 3.2 `docs/plan-de-cambios.md`: la change, y las dos propuestas futuras que
  anota (la arquitectura de la descarga de macOS y fijar la imagen)

## 4. Verificación

- [ ] 4.1 Local: `cargo fmt --all --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo build --workspace`, `cargo test
  --workspace` y las pruebas de Node
- [ ] 4.2 Tras el merge, el ensayo de design D10 sobre la ejecución real del
  2026-12-23: el token lee lo que necesita y la regla la reconoce; evidencia en
  `docs/qa/`
- [ ] 4.3 La primera vez que ocurra de verdad: anotar si se relanzó sola, si la
  publicación arrancó después (design D8, lo que no se sabe) y si llegaron
  correos; evidencia en `docs/qa/`. Hasta entonces el escenario «La publicación
  sigue al relanzamiento que termina en verde» queda sin verificar y la change
  no se archiva
- [ ] 4.4 `meltemi validate` y `verify`; archivar
