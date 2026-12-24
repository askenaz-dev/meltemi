# maquina-que-no-llega

> Vía completa (proposal → design → specs → tasks), no por el tamaño —un flujo
> y un script— sino porque agrega al camino sin paso humano un job con un
> permiso de escritura, y eso enmienda un control estructural escrito. Nace del
> 2026-12-23: el merge del motor de `modo-sin-preguntas` (`6ddc161`) no se
> publicó porque GitHub no le dio máquina de macOS a su CI en cuatro intentos.
> **Aprobada por el mantenedor el 2026-12-23**, con las cuatro decisiones
> recomendadas al final de este documento.

## Why

El 2026-12-23 el trabajo `test (macos-latest)` del CI de `main` terminó
cancelado tras quince minutos en cola, sin ejecutar ningún paso, cuatro veces
seguidas entre las 19:51 y las 23:37 UTC. La anotación de GitHub en el trabajo
dice «The job was not acquired by Runner of type hosted even after multiple
attempts», con un aviso de capacidad limitada en las máquinas macOS arm64. Su
página de estado no registró ningún incidente. Linux, Windows, Android y
`cargo-deny` pasaron. Ya había ocurrido el 2026-11-03, el 2026-12-07 y el
2026-12-15; esas veces bastó relanzar a mano, una vez o tres.

Tres cosas hacen que esto cueste más de lo que parece:

1. **Una release necesita que GitHub entregue una máquina de macOS cuatro
   veces seguidas**: la de `test` en CI, y las de `gates`, `package` y
   `package-gui` en Release. Build pide una quinta, que no decide la
   publicación. Cualquiera que falte detiene todo.
2. **Nada dice que no hubo máquina.** La ejecución se ve fallida, igual que
   con un test roto; el log está vacío y la razón solo aparece en las
   anotaciones del trabajo. Release se omite entera y sin aviso.
3. **Alguien tiene que darse cuenta y relanzar, a la hora correcta.** El
   límite de quince minutos es de GitHub: ningún flujo de este repositorio lo
   fija, así que tampoco se puede alargar.

El relanzamiento a mano ya es la regla escrita («relanzar solo el trabajo
fallido, sobre el mismo commit»). Lo que falta es que no dependa de que una
persona esté mirando.

## What Changes

- **Un flujo nuevo, `retry.yml`**, que corre cuando una ejecución de CI, Build
  o Release de `main` termina fallida. Pregunta a la API si el fallo es
  únicamente que ninguna máquina tomó algún trabajo. Si lo es, relanza los
  trabajos fallidos de **esa misma ejecución**: mismo commit, mismo flujo, sin
  cambiar nada de lo que ejecuta.
- **Qué cuenta como «ninguna máquina lo tomó»**: el trabajo no ejecutó ningún
  paso, no tiene máquina asignada y la propia anotación de GitHub dice que no
  fue adquirido. Con cualquier duda, no se relanza: el fallo queda como hoy.
- **Un trabajo que ejecutó aunque sea un paso nunca se relanza solo.** La
  ejecución se relanza solo si todo otro trabajo pasó o fue omitido, así que un
  test que falla de verdad, un gate rojo o un tiempo agotado siguen siendo de
  una persona.
- **Un Build solo se relanza mientras su commit sea la punta de `main`.** Build
  cancela la ejecución en curso de su rama, y relanzar uno antiguo cancelaría
  el más nuevo.
- **Con límite y con espera**: diez relanzamientos como máximo por ejecución,
  tres seguidos y siete más a razón de uno por hora, unas ocho horas en total.
  Los relanzamientos hechos a mano gastan del mismo cupo.
- **Dice lo que hizo.** Cada relanzamiento deja en su resumen qué trabajo no
  tuvo máquina y qué intento es. Agotado el cupo, el flujo falla con un mensaje
  que nombra la ejecución y dice que la release espera.
- **La regla vive en un script con pruebas**, `scripts/rerun-unacquired.mjs`,
  con las respuestas reales de la API del 2026-12-23 como fixtures.
- **Se puede ensayar sin relanzar nada**: lanzado a mano con el número de una
  ejecución, el flujo solo dice qué haría.
- **Documentación**: `docs/release.md` gana un párrafo, en inglés y en español,
  que dice que una publicación puede tardar por esta causa y cómo se ve.

Lo que **no** cambia: las tres plataformas siguen siendo gates, ninguna release
sale sin sus artefactos de macOS, las etiquetas de los flujos siguen siendo las
de hoy, y `ci.yml`, `build.yml` y `release.yml` no cambian su lógica.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `release-distribution`: + requisito «Un trabajo que ninguna máquina tomó se
  relanza solo, con límite»; se modifica «Controles estructurales del camino
  sin paso humano» para admitir una única elevación que no publica: la de
  relanzar ejecuciones.

## Impact

- Archivos: `.github/workflows/retry.yml` (nuevo), `scripts/rerun-unacquired.mjs`
  y su prueba (nuevos), `.github/workflows/ci.yml` (una línea: correr esa
  prueba), `core/meltemid/tests/release.rs` (los controles del flujo nuevo),
  `docs/release.md` y `docs/es/release.md`.
- Cero dependencias nuevas: Node sin paquetes, como `automatic-release.mjs`.
- Coste: en un día sin máquinas, hasta siete esperas de 45 minutos en un
  runner de Linux, y hasta diez ejecuciones más en la lista de Actions. En un
  día normal, una ejecución omitida de `Retry` por cada flujo que termina.
- Riesgo: relanzar algo que no debía relanzarse. La regla exige las tres
  pruebas a la vez y falla hacia no hacer nada; el flujo no ve secretos, no
  corre en ningún entorno y no puede lanzar un flujo que no existiera.

## Lo que esta change no resuelve

Un día entero sin máquinas de macOS. El 2026-12-23 fallaron cuatro intentos en
tres horas y tres cuartos; con esta change el trabajo habría estado en cola
casi todo el tiempo durante ocho horas sin que nadie mirara, y no se sabe si en
ese plazo habría recibido máquina. Si el cupo se agota, la release espera y el
flujo lo dice. Las alternativas que sí evitarían depender de esas máquinas se
compararon y se descartan en el design, con la condición bajo la cual se
volverían a proponer.

## Fuera de alcance

- Cambiar de etiqueta de macOS, a Intel o a otra imagen arm64 (design, opciones
  C y D).
- Publicar una release sin sus artefactos de macOS (design, opción E).
- Runners de pago o propios (design, opciones F y G).
- Las ejecuciones de pull requests: ahí hay una persona esperando el verde, y
  relanzar código de un fork con un permiso de escritura pide otro análisis.

## Propuestas futuras anotadas, no incluidas

- **La descarga de macOS es solo arm64 y la documentación no lo dice.** Los
  flujos compilan para la arquitectura de la máquina, que es
  `aarch64-apple-darwin`, y publican un solo `meltemi-macOS.tar.gz` y un solo
  DMG. `README.md`, `docs/quickstart.md` y `docs/plataformas.md` dicen
  «macOS 13+» sin arquitectura. Un Mac con Intel recibe un binario que no
  corre.
- **Fijar la imagen de macOS** en vez de `-latest`, por reproducibilidad: la
  etiqueta cambia de imagen sin un commit de este repositorio.

## Decisiones del mantenedor

Tomadas el 2026-12-23, las cuatro como se recomendaba:

1. **El cupo y el plazo**: diez relanzamientos en unas ocho horas.
2. **Build incluido**, para que el commit de `main` no quede con una marca
   roja que no significa nada. La revisión independiente lo acotó: solo
   mientras ese commit sea la punta de `main` (design D3).
3. **Las pull requests del propio repositorio quedan fuera** de esta change.
4. **Al agotar el cupo, solo el fallo visible del flujo**, sin abrir issues ni
   avisar a ningún servicio.
