# Design — actualizacion-de-la-familia

## Context

Inventario del 2026-12-05, leído en los cuatro repositorios.

| Pieza que se instala | Dónde se publica | Cómo se sabe su última versión | Cómo se actualiza hoy |
| --- | --- | --- | --- |
| Escritorio del IDE (MSI, DMG, deb) | release del IDE | `releases/latest/download/release-manifest.json` | se descarga de nuevo a mano |
| Núcleo del IDE (`meltemi`, `meltemid`, adaptadores) | release del IDE, `install.ps1` / `install.sh` | el mismo manifiesto | se vuelve a correr el script |
| Paquete de Forge (zip con el IDE, el runtime de Diagrams y la rueda de Forge) | release de `meltemi-forge`, **repositorio privado** | no hay manifiesto: lo dicen las notas | a mano; el lanzador nunca reinstala la rueda |
| Perfiles y skills de Forge | dentro de la rueda de Forge | versión del perfil y huella (`lock`) | no se pueden adoptar en un proyecto que ya los tiene |
| CLI de Diagrams (`mdg`) | npm, `latest` | etiqueta `latest` de npm | `npm i -g` a mano |
| Skill de Diagrams copiado a un proyecto | `mdg skill install` | `metadata.version` en su cabecera | `--force`, que pisa lo que haya |
| Extensión de VS Code, plugins de las tiendas de agentes | Marketplace, Open VSX, tiendas | la tienda | se actualizan solos |
| Web, documentación, MCP alojado | Cloudflare | — | se despliegan solos |

Tres hechos condicionan el diseño:

1. **El paquete de Forge no sale de releases.** Lleva una compilación local del
   IDE, un runtime de Diagrams armado a mano (`runtime.json` sin script que lo
   genere) y la rueda de Forge. Su contenido no se puede reproducir ni verificar.
2. **El estado de Forge guarda rutas absolutas**: el proyecto, los dibujos, la
   clave del proyecto en el IDE y el nombre del pipe del daemon dependen de la
   carpeta del paquete. Una actualización tiene que hacerse en la misma carpeta.
3. **`deny.toml` prohíbe todo cliente HTTP y toda pila TLS en el workspace**, y
   el daemon no abre red (§3).

## Goals / Non-Goals

**Goals**: que el usuario sepa, sin buscarlo, qué pieza instalada tiene versión
nueva; que la aplique con un gesto y verificada; que nada de lo suyo se pierda.

**Non-Goals**: actualizar en silencio; red en el daemon; bajar de versión;
reemplazar a las tiendas que ya actualizan solas.

## Decisions

### D1 — Un actualizador en el cliente, nunca en el daemon

Un módulo del crate cliente (`meltemi-client`), usado por el CLI y por el lado
Rust del escritorio. El webview sigue sin red (`gui-shell`, «Cliente fino»).

- `meltemi update --check` dice qué hay de nuevo; `meltemi update` lo aplica.
- El escritorio consulta al abrir y como mucho una vez al día, y dice «Hay
  versiones nuevas» con la lista. Nada se descarga ni se instala hasta que el
  usuario lo pide.
- Ajustes tiene un interruptor y la configuración una clave para apagarlo.

Paridad: es lógica del cliente sobre su propia instalación; el daemon no gana
capacidad. Las dos superficies la tienen igual, como en `abrir-con-lo-tuyo`.

### D2 — La red sale del programa del sistema, no de una dependencia nueva

El actualizador descarga con el programa que el sistema ya trae: `curl.exe` en
Windows 10 1803 y posteriores, `curl` en macOS y en Linux. `deny.toml` no
cambia: ningún cliente HTTP ni pila TLS entra al workspace, y los bytes de red
salen de un binario del sistema, el mismo criterio que ya rige para los agentes.

La alternativa es una excepción en `deny.toml` para un cliente HTTP solo en el
crate del escritorio. Es más código propio sobre TLS y abre la puerta que el
archivo cierra a propósito. Se descarta mientras `curl` alcance.

### D3 — Qué se consulta, y qué no se envía

Por cada pieza instalada, una sola petición sin autenticar al redirector de la
última release, que no gasta la cuota de la API:

- IDE: `github.com/askenaz-dev/meltemi/releases/latest/download/release-manifest.json`
- Forge: el manifiesto del paquete (D5), en su release pública.
- CLI de Diagrams: `registry.npmjs.org/@meltemi/diagrams-cli/latest`.

No se envía ningún identificador. La documentación dice exactamente qué se
consulta y cómo apagarlo (§9).

### D4 — Cómo se aplica depende de cómo se instaló

El cliente sabe cómo se instaló por su propia ruta, con la función que ya
diseñó `distribucion-y-actualizacion` (D4), ampliada:

| Instalación | Qué hace «Actualizar» |
| --- | --- |
| Paquete de Forge | actualiza el paquete entero en su carpeta (D5); nunca una pieza suelta |
| Escritorio por MSI | descarga el MSI, verifica, lo abre y cierra la app |
| Escritorio por DMG | descarga, verifica y abre el DMG |
| Escritorio por deb | descarga y verifica; enseña el comando, que necesita permisos de administrador |
| Núcleo por script | detiene el daemon, reemplaza los binarios en su carpeta y lo vuelve a arrancar |
| Homebrew, Scoop, winget | enseña el comando del gestor y no toca nada |
| CLI de Diagrams por npm | ejecuta `npm install --global @meltemi/diagrams-cli@<versión>` y muestra el resultado |
| Lo que se actualiza solo | lo nombra como al día |

Toda descarga se verifica contra el `SHA256SUMS` o el manifiesto de su release
antes de abrirse, y se rechaza si no coincide. Si `gh` está instalado, también
se verifica la atestación. Sin `gh`, la verificación es la del checksum servido
por GitHub, la misma que hacen hoy `install.ps1` e `install.sh`.

Una actualización que reemplaza binarios espera a que ninguna sesión esté
trabajando, o pide detenerlas: reemplazar el daemon termina sus sesiones.

### D5 — El paquete de Forge se construye en CI y se actualiza en su carpeta

Lo hace una change en `meltemi-forge`:

- **Se construye en CI** a partir de piezas publicadas: el núcleo y el
  escritorio de una release del IDE, el runtime portátil de una release de
  Diagrams y la rueda de Forge del mismo commit. Nada local.
- **Lleva un manifiesto**, `bundle.json`: la versión del paquete, la de cada
  pieza con su release de origen y los checksums. Es lo que consulta D3.
- **Se descarga sin token.** Hoy el repositorio es privado (decisión del
  propietario, abajo).
- **Se actualiza en su carpeta**, con un guion que viaja dentro del paquete:
  1. detiene el escritorio y el daemon de ese paquete (`meltemi stop` con su
     propio endpoint);
  2. reemplaza `bin\`, `diagrams\`, `wheels\` y los guiones, guardando la
     versión anterior al lado;
  3. reinstala la rueda en el entorno de Python existente;
  4. arranca, y si no arranca vuelve a la versión guardada.

  Nunca toca `local\`: el estado, las sesiones, los proyectos y las huellas de
  los perfiles se quedan donde están.
- **Se actualiza entero.** Dentro de un paquete, el escritorio no se actualiza
  por su cuenta: la combinación de versiones es la que el paquete probó.

Hacen falta dos piezas nuevas en las releases:

- IDE: el escritorio sin instalador como recurso de cada release
  (`meltemi-desktop-Windows.zip`), porque el paquete no puede sacarlo del MSI.
- Diagrams: el runtime portátil para Windows, con su `runtime.json` generado en
  CI, como recurso de cada release.

### D6 — Los skills se adoptan por proyecto, sin pisar cambios

- **Perfiles de Forge.** La versión nueva llega con la rueda. En cada proyecto
  que usa un perfil, el cliente dice «hay una versión nueva de este perfil» y lo
  adopta solo si el usuario acepta: una huella nueva para las sesiones nuevas.
  Las sesiones viejas siguen con su huella, que es lo que les permite
  reanudarse. Forge gana la orden de adoptar (`init --profile <id> --upgrade`).
- **Skill de Diagrams.** `mdg skill install` deja una marca con la versión y la
  huella del contenido. El cliente compara con la versión del CLI instalado; si
  hay una nueva, la ofrece. Solo se reemplaza una copia que el usuario no
  cambió; una copia cambiada se nombra y se deja.
- **Contexto proyectado del IDE.** Después de una actualización del IDE, si el
  bloque gestionado de `AGENTS.md` o `CLAUDE.md` cambiaría, se ofrece
  regenerarlo. Nunca se reescribe solo.

### D7 — El orden

| Orden | Repositorio | Change | Entrega |
| --- | --- | --- | --- |
| 1º | IDE | `actualizar-desde-el-cliente` | consulta, aviso, `meltemi update`; aplica escritorio, núcleo y CLI de Diagrams |
| 2º | IDE | dentro de la 1ª | el escritorio sin instalador como recurso de la release |
| 3º | Diagrams | `runtime-portatil-y-skills-al-dia` | runtime portátil en la release; marca y actualización del skill instalado |
| 4º | Forge | `paquete-que-se-actualiza` | build en CI, `bundle.json`, descarga pública, actualización en su carpeta, adopción de perfiles |
| 5º | IDE | dentro de la 1ª, tras la 4ª | el cliente reconoce el paquete de Forge y lo actualiza entero |

La 1ª ya sirve a quien instaló el IDE por su instalador o por script. El paquete
de Forge se actualiza desde la 5ª.

## Preguntas para el propietario

1. **La descarga del paquete de Forge.** El repositorio es privado. Las salidas:
   hacer público el repositorio de Forge; publicar sus releases en un
   repositorio público aparte (solo releases, sin código); o servirlas desde
   meltemi.dev. La recomendación es el repositorio público aparte: no cambia la
   visibilidad del código y deja el mismo redirector `releases/latest`.
2. **La adopción de perfiles.** La recomendación es preguntar por proyecto
   (D6). La alternativa es adoptar sola la versión nueva en las sesiones nuevas,
   que cambia lo que se le dice al agente sin que nadie lo decida.
3. **El programa de red (D2).** La recomendación es `curl` del sistema. Si se
   prefiere una dependencia, hay que escribir la excepción de `deny.toml`.

## Risks / Trade-offs

- **Sin firma de plataforma**, Windows puede advertir al abrir un MSI nuevo, y
  macOS al abrir un DMG. Es lo mismo que pasa hoy al descargar a mano.
- **`curl` en Linux** puede faltar en una instalación mínima. Si falta, el
  cliente lo dice y enseña la página de releases.
- **Una release por push** significa avisos frecuentes. El aviso aparece como
  mucho una vez al día y agrupa todas las piezas.
- **Un paquete de Forge en CI** depende de que IDE y Diagrams publiquen sus
  piezas portátiles. Hasta entonces, el paquete sigue armándose a mano y no se
  ofrece actualizarlo.
