# actualizar-desde-el-cliente

> Vía completa (proposal → design → specs → tasks): crea la capacidad
> `update-channel`. Es la change del IDE que pide el paraguas
> `actualizacion-de-la-familia` (design D1–D4 y D7, filas 1ª y 2ª), cuyo diseño
> aprobó el propietario el 2026-12-05. Esta change no reabre esas decisiones:
> fija cómo se construyen.

## Why

El núcleo, el escritorio y el CLI de Diagrams no saben que hay una versión
nueva. Cada push a `main` publica una release, así que una instalación se queda
atrás en horas y nadie se entera hasta que vuelve a la página de releases. El
paraguas decidió que el cliente lo pregunte, lo diga y lo aplique cuando el
usuario quiera, con el `curl` del sistema y sin red en el daemon. Falta
construirlo.

## What Changes

- **Un módulo `updates` en `meltemi-client`**: qué piezas hay instaladas, su
  versión y cómo se instalaron; qué versión es la última; descarga con el `curl`
  del sistema; verificación por checksum, y por atestación si `gh` está; y la
  forma de aplicar de cada canal.
- **`meltemi update --check` y `meltemi update`**, con `--yes` y `--json`, y un
  código de salida nuevo para «hay versiones nuevas».
- **El escritorio avisa** al abrir, como mucho una vez al día, con un aviso que
  no desplaza la vista; **Ajustes › Información** muestra la lista, consulta a
  pedido y tiene el interruptor que apaga la consulta automática.
- **Cada release publica el escritorio de Windows sin instalador**
  (`meltemi-desktop-Windows.zip`), que el paquete de Forge necesita para
  construirse en CI.
- **La documentación dice qué se consulta, qué viaja y cómo se apaga** (§9).
- Los requisitos del IDE pasan del paraguas a esta change; el paraguas conserva
  los del paquete de Forge y los skills.

## Capabilities

### New Capabilities

- `update-channel`: qué piezas se consultan y cuándo, con qué consentimiento se
  descarga, cómo se verifica y cómo se aplica según la forma de instalación.

### Modified Capabilities

- `cli-contract`: la orden `update` y el código de salida 16.
- `gui-shell`: el aviso de versiones nuevas y su sección en Ajustes.
- `release-distribution`: el escritorio de Windows sin instalador como recurso de
  cada release.

## Impact

- Código: `core/meltemi-client/src/updates/` (nuevo), `tui/src/{cli.rs,run.rs,
  exit.rs}`, `desktop/src/{lib.rs,uistate.rs,updates.rs}`,
  `desktop/ui/src/{App.svelte,lib/views/Settings.svelte,
  lib/components/UpdateNotice.svelte,lib/messages.ts,lib/ui-state.ts}`,
  `.github/workflows/{release.yml,build.yml}`, `scripts/automatic-release.mjs`,
  `core/meltemid/tests/release.rs`, `docs/`.
- Ninguna dependencia nueva: la red es el `curl` del sistema, la huella SHA-256
  ya está en el crate (`sha2`) y `deny.toml` no cambia.
- Ninguna RPC nueva y ninguna red en el daemon.
- Riesgo: reemplazar binarios en uso. Se espera a que ninguna sesión trabaje o se
  pide detenerlas, y un reemplazo que falla a medias vuelve atrás.

## Fuera de alcance

- Actualizar el paquete de Forge y adoptar perfiles: tarea 5.1 del paraguas, tras
  la change de `meltemi-forge`. Hasta entonces, una pieza dentro de un paquete se
  nombra como «se actualiza con el paquete» y no se ofrece por separado.
- El skill de Diagrams copiado a un proyecto: change de `meltemi-diagrams`.
- Bajar de versión, actualizar en silencio y el compañero Android.
