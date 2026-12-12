# release-endurecida

> Vía rápida (los cuatro artefactos de una vez): cuatro ajustes de compilación,
> una guarda y un informe. Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brecha R-1), que midió con
> REA la release v0.2.42 con la misma vara que la de Orca. Paraguas:
> `segunda-lectura-de-orca`. Va primera: lo propio se arregla antes que
> cualquier feature.

## Why

Meltemi vende procedencia: cada release lleva atestación y sumas. Pero nadie
había mirado los binarios por dentro. REA lo hizo y encontró cuatro cosas:

- **Control Flow Guard no está habilitado en Windows.** En `meltemid.exe` y en
  `meltemi-desktop.exe` el bit `GUARD_CF` está apagado; ASLR, entropía alta y
  NX sí están. El daemon es el proceso que ejecuta agentes y decide permisos:
  es el que más merece la mitigación.
- **El binario de Linux viaja sin despojar**: 15,2 MB con tabla de símbolos.
- **Ningún binario lleva su lista de dependencias.** Quien descarga
  `meltemid` no puede preguntarle qué crates trae ni cruzarlo con un aviso de
  seguridad.
- **Nada impide la regresión.** Que ASLR, NX, PIE y RELRO estén hoy es mérito
  de los valores por defecto del compilador, no de una regla.

Orca entrega su runtime con los fusibles de Electron sin endurecer. La ventaja
de Meltemi es real, pero hoy es suerte medida una vez; esta change la vuelve
propiedad comprobada en cada release.

## What Changes

- **Control Flow Guard en los binarios de Windows** (núcleo, adaptadores y
  escritorio), con la medición de tamaño y de arranque en frío antes y
  después, contra los presupuestos de huella vigentes.
- **Dependencias embarcadas**: cada binario se compila de modo que lleve su
  lista de crates y versiones, y la release publica un SBOM como recurso. La
  documentación dice cómo leerlos.
- **Símbolos**: los binarios de Linux y macOS se publican despojados, y los
  símbolos de depuración van como recurso aparte de la release, nunca junto al
  binario. El nombre del PDB en los binarios de Windows (solo el nombre, sin
  ruta de compilación) se declara aceptado, con la razón.
- **Una guarda en la verificación de la release**: lee las cabeceras de cada
  binario construido y falla si falta ASLR, NX o CFG (PE), PIE, NX o RELRO
  completo (ELF), o PIE (Mach-O). Corre antes de publicar.
- **El informe** `docs/qa/2026-12-11-auditoria-de-la-release.md`, con lo
  medido, la herramienta y cómo repetirlo.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `release-distribution`: + requisito «Los binarios publicados declaran su
  endurecimiento y sus dependencias, y la release lo comprueba».

## Impact

- Archivos: la configuración de compilación de release, los workflows de
  build, `core/meltemi-release/`, `docs/release.md`, `docs/qa/`.
- Dependencias: `cargo-auditable` como herramienta del pipeline, no como crate
  del workspace; su justificación (§10) va en el design. La guarda lee
  cabeceras sin crates nuevos si el design lo confirma.
- Riesgo: que CFG cueste tamaño o arranque. Se mide; si rompe un presupuesto,
  se decide con el número delante.
- Riesgo: backtraces menos útiles sin símbolos. Los símbolos se publican
  aparte y la guía de errores dice cómo usarlos.

## Fuera de alcance

- La firma de plataforma: es `firma-de-plataforma`. Esta lectura solo le
  aporta que Orca firma Windows con SignPath Foundation.
- CET en Linux: no está disponible en el compilador estable.
- Compilaciones reproducibles bit a bit.
- Auditar el APK y el DMG: cuando `apk-en-la-release` y `firma-de-plataforma`
  los publiquen firmados, entran en la misma guarda.
