# Design — actualizar-desde-el-cliente

## Context

El paraguas `actualizacion-de-la-familia` decidió qué se hace (D1–D4): un
actualizador en el cliente, nunca en el daemon; la red sale del `curl` del
sistema; se consulta el manifiesto de la última release del IDE y la etiqueta
`latest` de npm; cada forma de instalación se aplica a su manera. Este design
fija cómo se construye en el IDE.

Hechos del código que lo condicionan:

- `meltemi-client` ya compone informes con procesos acotados por plazo
  (`doctor.rs`, `COMMAND_BUDGET`) y sin RPC nueva. El actualizador sigue ese
  molde.
- El MSI, el DMG y el deb solo traen el escritorio. El escritorio arranca el
  `meltemid` que está a su lado o, si no hay, el del `PATH`
  (`bootstrap::daemon_binary`), que normalmente instaló `install.ps1` o
  `install.sh` junto a `meltemi` y los dos adaptadores.
- Los binarios de una release dicen la versión estampada por CI
  (`CARGO_PKG_VERSION`); una compilación local dice la del código (`0.2.0`).
- `gh attestation verify <archivo> --bundle attestation.sigstore.json` verifica
  sin sesión de `gh`: se comprobó el 2026-12-05 con el manifiesto de v0.2.38
  (código 0) y con un archivo alterado (código 1).

## Goals / Non-Goals

**Goals**: una sola lista de lo instalado con su versión y la nueva; aplicar con
un gesto, verificado; no perder trabajo al reemplazar binarios.

**Non-Goals**: el paquete de Forge (paraguas, tarea 5.1); el skill de Diagrams
copiado a un proyecto; la TUI interactiva (la orden de la CLI cubre la terminal,
y el daemon no gana capacidad, así que no hay deber de paridad).

## Decisions

### D1 — Un módulo síncrono en el crate cliente

`meltemi_client::updates`, con procesos acotados por plazo como `doctor`, sin
tokio. El CLI y el escritorio lo llaman desde un hilo bloqueante.

| Submódulo | Qué hace |
| --- | --- |
| `version` | lee y compara `MAJOR.MINOR.PATCH`; un sufijo de prerelease ordena antes |
| `installed` | las piezas instaladas, su versión, su ruta y su canal (D2, D3) |
| `source` | el rasgo `Fetch` y su implementación con `curl` (D4) |
| `check` | consulta las últimas versiones y compone el informe |
| `verify` | checksum y atestación de un archivo descargado (D6) |
| `apply` | aplicar según el canal (D7) |
| `prefs` | la clave de `config.toml` y la caché de la última consulta (D5) |

El informe se serializa igual para `--json` y para el escritorio: una fila por
pieza con `piece`, `installed`, `latest`, `channel`, `state` (`upToDate`,
`newer`, `unknownVersion`, `unchecked`) y `action` (`apply`, `command`,
`withBundle`, `fromSource`, `releasesPage`), más la URL de las novedades y la
lista fija de lo que se actualiza solo.

### D2 — Tres piezas, cada una con su versión

| Pieza | Quién la ve | Ruta | Versión instalada |
| --- | --- | --- | --- |
| `core` (`meltemi`, `meltemid`, adaptadores) | la CLI: el propio ejecutable; el escritorio: el `meltemid` que arrancaría | la del ejecutable | la CLI: la suya; el escritorio: `meltemi --version` del que está junto a ese `meltemid` |
| `desktop` | el escritorio | la del propio ejecutable | la suya |
| `diagrams-cli` (`mdg`) | los dos | `mdg` en el `PATH` | el `version` del `package.json` del paquete instalado |

La versión de `mdg` se lee del `package.json`, sin ejecutar Node: en Windows el
`mdg.cmd` de npm está junto a `node_modules\@meltemi\diagrams-cli\`; en macOS y
Linux el enlace de `bin` apunta a `.../@meltemi/diagrams-cli/dist/bin.js`.
Una pieza que no está no aparece. Una cuya versión no se puede leer aparece como
`unknownVersion`, con su acción.

La versión del IDE es una sola para `core` y `desktop`: salen de la misma
release.

### D3 — El canal sale de la ruta

Una función pura sobre la ruta y una sonda de existencia, con pruebas de
fixture por plataforma, que amplía la D4 de `distribucion-y-actualizacion`:

| Canal | Señal | Acción |
| --- | --- | --- |
| `forgeBundle` | un ancestro con `Start-Meltemi.ps1` o `bundle.json` | `withBundle`: no se ofrece por separado |
| `source` | la ruta pasa por `target/debug` o `target/release` | `fromSource`: no avisa |
| `homebrew` | `Cellar/meltemi/` o `Caskroom/meltemi` | comando `brew upgrade meltemi` (o `--cask`) |
| `scoop` | `scoop\apps\meltemi\` | comando `scoop update meltemi` |
| `winget` | `WinGet\Packages\askenaz-dev.Meltemi_` | comando `winget upgrade askenaz-dev.Meltemi` |
| `archive` | la carpeta tiene `meltemi`, `meltemid` y los dos adaptadores (lo que deja el script o el archivo) | `apply`: reemplazar en su carpeta |
| `msi` | `meltemi-desktop.exe` en una carpeta `Meltemi` bajo Program Files o `%LOCALAPPDATA%\Programs` | `apply`: abrir el MSI |
| `macApp` | dentro de `Meltemi.app/Contents/MacOS/` | `apply`: abrir el DMG |
| `deb` | `/usr/bin/meltemi-desktop` | `apply`: descargar, verificar y mostrar el comando |
| `npm` | `mdg` de un paquete global de npm | `apply`: `npm install --global` |
| `unknown` | lo demás | `releasesPage` |

El orden importa: `forgeBundle` y `source` se miran primero, porque un paquete o
un árbol de compilación también tienen la carpeta completa.

### D4 — La consulta, con el `curl` del sistema

- En Windows, `%SystemRoot%\System32\curl.exe`; si no está, `curl` del `PATH`.
  En macOS y Linux, `curl` del `PATH`. Sin `curl`, la fila queda `unchecked` con
  «no está curl» y la página de releases.
- Siempre `--fail --silent --show-error --location --proto =https
  --proto-redir =https --max-time`. Consulta: 20 s. Descarga: 10 min.
- IDE: `<base>/latest/download/release-manifest.json`; se lee `version` y `tag`.
  Todo lo que se descarga después usa ese `tag`
  (`<base>/download/<tag>/...`), para que una release que se publica en medio
  no mezcle archivos de dos versiones.
- CLI de Diagrams: `<registro>/@meltemi/diagrams-cli/latest`; se lee `version`.
- `<base>` es `https://github.com/askenaz-dev/meltemi/releases`, o
  `MELTEMI_BASE_URL`, la misma variable que ya aceptan `install.ps1` e
  `install.sh` para un espejo. `<registro>` es `https://registry.npmjs.org`, o
  `MELTEMI_NPM_REGISTRY`. Solo cuando una de esas variables empieza por
  `file://` se admite ese protocolo: es lo que usan las pruebas para no tocar la
  red.
- No viaja ningún identificador: ni versión instalada, ni máquina, ni usuario,
  ni cabeceras propias. El agente de usuario es el que `curl` pone por defecto.

### D5 — Cuándo se consulta

- **El escritorio**, al abrir, si la consulta automática está encendida y la
  última tiene más de 24 horas. Si es más reciente, usa la caché, comparada con
  lo instalado ahora: después de actualizar, el aviso no reaparece.
- **La caché** es `<datos>/updates.json`: la hora de la última consulta, las
  últimas versiones vistas y las versiones que el usuario descartó con «Ahora
  no». El aviso vuelve solo cuando aparece una versión distinta de la descartada.
- **El interruptor**: `updatesEnabled` en el estado del escritorio (ausente es
  encendido, como `noticesEnabled`) y `[updates] check = false` en
  `config.toml`, que gana sobre el interruptor y lo muestra apagado con la razón.
  Encendido por defecto: es lo que pidió el propietario el 2026-12-04, no envía
  nada del usuario y la documentación lo dice (§9).
- **La consulta a pedido** (el botón de Ajustes y `meltemi update`) siempre se
  hace, aunque la automática esté apagada: es el gesto del usuario.

### D6 — Descarga y verificación

- Se descarga a `<datos>/updates/<tag>/`. La carpeta de una release anterior se
  borra en la siguiente consulta.
- Se compara con la línea del `SHA256SUMS` de ese mismo `tag`. Si no coincide,
  el archivo se borra y se dice; nunca se abre.
- Si `gh` está en el `PATH`, se descarga `attestation.sigstore.json` del mismo
  `tag` y se corre `gh attestation verify <archivo> --bundle <atestación>
  --repo askenaz-dev/meltemi --signer-workflow
  askenaz-dev/meltemi/.github/workflows/release.yml`, con 90 s de plazo. Si
  falla, se rechaza como un checksum que no coincide. Sin `gh`, el resultado
  dice «atestación sin comprobar: gh no está instalado».
- npm verifica la integridad de su propio paquete; Meltemi no descarga el
  tarball.

### D7 — Aplicar según el canal

| Canal | Qué hace «Actualizar» |
| --- | --- |
| `archive` | ver abajo |
| `msi` | descarga y verifica el MSI, lanza `msiexec /i <msi>` y cierra la app |
| `macApp` | descarga y verifica el DMG, lo abre con `open` y cierra la app |
| `deb` | descarga y verifica el deb, y muestra `sudo apt install <ruta>` |
| `npm` | corre `npm install --global @meltemi/diagrams-cli@<versión>` (10 min de plazo) y muestra el final de su salida |
| gestores | muestra el comando y no toca nada |
| `forgeBundle`, `source` | nada: lo dicen |
| `unknown` | muestra la página de releases |

**El núcleo en su carpeta** (`archive`):

1. Descarga y verifica el archivo de la plataforma (`meltemi-Windows.zip`,
   `meltemi-macOS.tar.gz`, `meltemi-Linux.tar.gz`).
2. Lo extrae con el `tar` del sistema (en Windows, `System32\tar.exe`, que lee
   zip) a una carpeta temporal dentro de la carpeta de instalación, y exige los
   cuatro binarios.
3. Pregunta al daemon local por las sesiones vivas (`session/list`). Si hay, las
   nombra y espera confirmación: detener el daemon las termina.
4. Detiene el daemon (`shutdown`) y espera a que el endpoint deje de responder.
5. Reemplaza cada binario: en Windows renombra el actual a `<nombre>.old` y
   mueve el nuevo, porque un ejecutable en uso no se puede sobrescribir pero sí
   renombrar; en macOS y Linux, `rename` atómico. Si un paso falla, deshace los
   anteriores y lo dice. Los `.old` se borran en la siguiente consulta.
6. El daemon nuevo arranca con el siguiente uso, por el arranque bajo demanda de
   siempre: la CLI lo pide al terminar y el escritorio al reconectar.

### D8 — La orden de la CLI

```
meltemi update --check     # lista; no descarga nada
meltemi update [--yes]     # lista, pide confirmación y aplica
```

- `--check` sale con **16** si alguna pieza tiene versión nueva, 0 si no. Es un
  resultado, no un error, como el 14 de las validaciones.
- `update` sin `--yes` pregunta en la terminal. Sin terminal y sin `--yes`, o si
  el usuario no confirma, no aplica nada y sale con 13 (cancelado).
- Con `--yes` y sesiones vivas, el núcleo no se reemplaza: la orden lo dice y
  sale con 13. Terminar sesiones exige la confirmación de una persona.
- `--json` imprime el informe de D1 y, al aplicar, el resultado de cada pieza.

### D9 — El escritorio

- **Comandos Tauri**: `updates_state` (interruptor, razón si `config.toml` lo
  apaga, informe de la caché), `updates_check { force }`, `updates_apply {
  piece }`, `updates_dismiss` y `open_release_notes { url }`, que solo abre URLs
  que empiezan por `https://github.com/askenaz-dev/` con el abridor del sistema.
  La webview sigue sin red: todo pasa por el lado Rust.
- **El aviso** es una tarjeta flotante en la esquina inferior derecha, encima de
  la barra de estado, fuera del flujo del documento: no desplaza nada. Lleva
  «Hay versiones nuevas», una línea por pieza (`Escritorio 0.2.35 → 0.2.38`),
  «Actualizar», «Novedades» y «Ahora no». Solo nombra piezas con acción
  `apply`.
- **Ajustes › Información** gana «Actualizaciones»: el interruptor «Buscar
  versiones nuevas al abrir», «Consultar ahora», la hora de la última consulta y
  la lista completa, con el comando copiable de las que lo tienen y lo que se
  actualiza solo.

### D10 — El escritorio sin instalador en la release

En el trabajo de empaquetado del escritorio en Windows, después de
`tauri build`, `target/release/meltemi-desktop.exe` se comprime en
`meltemi-desktop-Windows.zip`, que entra al `SHA256SUMS` y a la atestación como
los demás. Se añade a `REQUIRED_ASSETS` de `scripts/automatic-release.mjs`, al
build de integración y a sus pruebas. No pasa por el presupuesto de los
instaladores: no es un instalador. El paquete de Forge lo usa; la página de
descargas no lo anuncia.

## Risks / Trade-offs

- **Un MSI o DMG sin firma de plataforma** puede despertar la advertencia del
  sistema al abrirse. Es la misma que al descargarlo a mano.
- **Reemplazar el núcleo termina las sesiones vivas.** Por eso se nombran y se
  pide confirmación, y `--yes` no basta.
- **`curl` puede faltar en un Linux mínimo.** Se dice y se muestra la página.
- **`gh` roto** bloquea la descarga en vez de dejarla pasar sin atestación. Es lo
  conservador; el mensaje dice qué contestó `gh`.
- **Avisos frecuentes**, porque cada push publica. La consulta automática es
  diaria y el aviso agrupa todo.
