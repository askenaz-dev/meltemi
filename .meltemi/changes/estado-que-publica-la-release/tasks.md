# Tasks — estado-que-publica-la-release

Vía completa. Un commit atómico por tarea, con referencia
`(estado-que-publica-la-release N.M)` y sin trailers de co-autoría.

## 1. La herramienta

- [x] 1.1 Reusar los crates del workspace para leer el TOML, sin agregar
  paquetes al lockfile ni cambiar `deny.toml` (design D1); el modelo del
  archivo con su lectura y sus errores con nombre
- [x] 1.2 `capabilities --check`: las tres reglas de estado, los dos idiomas y
  el id único, con un fixture por regla (design D2) — escenarios «Publicada
  exige su artefacto», «En desarrollo nombra su change abierta», «Todavía no
  con su change archivada falla» y «Un texto en un solo idioma falla»; gate:
  tests de `meltemi-release`
- [x] 1.3 `capabilities --version <v> --out <archivo> [--signed <a>,…]`: el
  JSON con `platformSigned` en `false` salvo lo que nombra `--signed` (design
  D1, D4) — escenario «Sin firma verificada no se declara firmado»

## 2. El estado de hoy

- [x] 2.1 `docs/capacidades.toml` con las cuatro capacidades del design D3, con
  las notas en los dos idiomas idénticas a las de `ide-state-as-it-is` (design
  D1 de esa change, en meltemi-web)
- [x] 2.2 El test de la suite que corre `--check` sobre el árbol real, para que
  archivar una change o tocar `release.yml` lo ejerza en cada PR (design D2)

## 3. La release

- [x] 3.1 `release.yml`: el paso en `version` y el artefacto
  `meltemi-capabilities`, recogido por `publish` (design D4) — escenario «La
  release publica el estado atestado»; gate: los controles estructurales de
  workflows (pines y permisos)
- [x] 3.2 `docs/release.md`: `capabilities.json` en la tabla de assets, qué
  dice, de dónde sale y que `platformSigned` solo es `true` con firma
  verificada; en inglés y en el resumen en español

## 4. Verificación

- [x] 4.1 La release [v0.2.48](https://github.com/askenaz-dev/meltemi/releases/tag/v0.2.48)
  publicó `capabilities.json`. Se descargó desde la última release y coincidió
  con `SHA256SUMS`. La atestación se verificó con el workflow de publicación.
  Las cuatro capacidades coincidieron con `docs/capacidades.toml` del tag.
  Los assets enumerados estaban publicados y todos declararon `platformSigned: false`.
- [ ] 4.2 `meltemi validate` y `verify`; archivar
