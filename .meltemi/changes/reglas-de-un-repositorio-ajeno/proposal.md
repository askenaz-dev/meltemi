# reglas-de-un-repositorio-ajeno

> Vía completa: cambia qué reglas rigen al abrir una sesión, el contrato y las
> cuatro superficies, y lleva revisión independiente. Nace del cierre de
> `permisos-sin-ruido`, que lo dejó anotado en su «Fuera de alcance» y en
> `docs/plan-de-cambios.md`. No enmienda la constitución. Las «reglas de usuario» de
> `configuracion-con-lo-suyo` son del harness y son otra cosa: este cambio solo toca
> las reglas de permiso que viajan en el repositorio. `modo-sin-preguntas` sella los
> archivos de reglas de Meltemi: el almacén de aceptación entra en ese mismo grupo.

## Why

Un proyecto guarda sus reglas en `.meltemi/permissions.toml`, dentro del
repositorio. El daemon las carga al abrir una sesión igual que las del usuario
(`core/meltemid/src/permissions.rs:571-586`). Nadie pregunta de dónde salieron.

Eso significa que quien escribe el repositorio decide qué se concede en el equipo
de quien lo clona:

- Una regla `allow` con la clase `execute` y sin prefijo permite **todo comando**.
  Una regla sin condición alguna permite casi todo. Leído en
  `permissions.rs:428-500`; no se ejecutó contra un repositorio de prueba.
- Las reglas del proyecto pesan más que las del usuario, enteras
  (`permissions.rs:361-369`). Un `allow` del repositorio gana a un `deny` que la
  persona escribió para todos sus proyectos, y hay una prueba que lo fija
  (`permissions.rs:1001-1026`).
- Rigen en «Según tus reglas», «Edita solo» y «Autónomo». Desde
  `permisos-sin-ruido`, una regla concede en todos los modos salvo el manual.

Basta un `git clone`, o un `git pull` que añada una línea. También basta que un
agente edite ese archivo: hoy esa escritura pregunta siempre, pero una persona que
la aprueba una vez deja la regla puesta para todas las sesiones siguientes.

`permisos-sin-ruido` hizo las reglas útiles. Este cambio hace que solo sean de
quien las aceptó.

## What Changes

- **Un `allow` que viene en el repositorio no rige hasta que la persona lo acepta
  en este equipo.** Un `deny` rige siempre: nadie tiene que aceptar una
  restricción.
- **Se acepta la regla, por su contenido.** Una regla que cambia es otra regla y
  vuelve a esperar. Lo que no cambió sigue aceptado, aunque el archivo se
  reordene.
- **La aceptación vive fuera del repositorio**, en la carpeta de configuración del
  usuario, ligada a la carpeta del proyecto. Ninguna regla ni modo concede
  escribirla.
- **Lo que la persona crea desde Meltemi queda aceptado al crearlo.**
- **Se ve qué trae el proyecto, en palabras**, con tres salidas: aceptar, revisar
  una a una, dejar sin aceptar. Se acepta lo que se vio: si el archivo cambió
  entre mirar y aceptar, se rehúsa.
- **Dejar sin aceptar no impide trabajar.** Solo se pregunta más. La petición que
  una regla sin aceptar habría concedido lo dice.
- **Paridad**: escritorio, TUI y CLI revisan y aceptan. El teléfono lo dice en la
  petición y no acepta.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `permission-rules`: qué reglas del proyecto rigen, dónde se guarda la
  aceptación, cómo se pide y qué deja en el registro.
- `project-registry`: el listado de proyectos dice cuántas reglas esperan.
- `gui-shell`, `tui-shell`, `cli-contract`: ver y aceptar las reglas de un
  proyecto.
- `mobile-companion`: la petición dice que una regla sin aceptar la habría
  concedido.

## Impact

- `core/meltemid/src/{permissions,governance,tree,server,projects,pending}.rs`,
  `proto/`, `tui/`, `desktop/ui/` (escritorio y Android), `docs/`.
- Sin dependencias nuevas: `sha2` y `toml` ya están en el daemon.
- La constitución no cambia. §3 pide aprobación explícita, y este cambio hace
  explícita una que hoy se da por hecha.
- **Quien actualiza verá una vez, por proyecto, sus propias reglas como «sin
  aceptar».** No hay forma de distinguir las que creó de las que llegaron con un
  `git pull` (P2).
- Tres entregas. La primera ya cierra el hueco.

## Fuera de alcance

- **Lo demás que trae el repositorio.** `.meltemi/config.toml` y
  `.meltemi/harness/` también llegan con un `git clone` y también cambian lo que
  hace un agente. Queda anotada una propuesta futura, `confianza-del-proyecto`.
  La preparación de worktrees ya tiene su propia aprobación.
- **Cambiar la precedencia.** Una regla aceptada del proyecto sigue pesando más
  que un `deny` global del usuario, como dice la spec viva. La pantalla lo dice.
  Si debe ser al revés, es otro cambio.
- **Las reglas de usuario del harness**: son de `configuracion-con-lo-suyo`.
- **Firmar o verificar el autor de las reglas.** Se acepta contenido, no autoría.
