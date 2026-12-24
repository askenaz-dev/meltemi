# entrar-desde-la-flota

> Vía completa: toca el borde de las credenciales, cambia el contrato y las tres
> superficies, y **enmienda una decisión escrita**: «El login compuesto, jamás
> ejecutado» (spec viva `fleet-catalog`; `vincular-suscripciones`, design D4 y D5).
> Nace del análisis `docs/research/replanteo-sesiones-y-flota-2026-12-18.md`
> (secciones 1.2, 1.7 y 5.1). Depende de `flota-en-arbol`, que da el árbol y el
> nombre. **La firma del mantenedor es condición para escribir código.**

## Why

El mantenedor lo pidió de viva voz: al vincular una cuenta, que se abra el navegador
en una ventana privada, «sin copiar nada a mano», para enlazar varias cuentas del
mismo proveedor.

**1. Hoy se copian dos líneas.** Al crear una configuración, el daemon crea una
carpeta vacía y un perfil (`core/meltemid/src/server.rs:3062-3074`) y contesta con
dos líneas de comando (`:3093-3121`). La interfaz las muestra, una para PowerShell y
otra para POSIX (`desktop/ui/src/lib/views/Fleet.svelte:203-219`). Nadie abre nada.

**2. Meltemi no sabe si hay sesión iniciada.** Una configuración recién creada y una
que lleva meses en uso se ven igual. `vincular-suscripciones` lo dejó escrito: el
estado «vinculada pero sin autenticar» existe y es invisible por diseño.

**3. La frontera está escrita.** El requisito vivo dice que el daemon «MUST NOT
ejecutar login alguno». Su design dice que ejecutarlo «sería piloteo de credenciales
ajeno a §2; y "verificarlo" después, peor», porque comprobarlo «exigiría mirar donde
viven credenciales». El mismo design dejó una puerta: el estado sería visible «solo
si algún proveedor expone una señal que no exija leer su contexto (p. ej. un exit
code de `login status`)».

**4. Esa señal existe.** Leída la ayuda de los CLI instalados (Claude Code 2.1.336,
codex-cli 0.77.0): `claude auth` trae `login`, `logout` y `status`; `codex login`
trae `status`. `claude auth login` acepta `--claudeai`, `--console`, `--email` y
`--sso`, y ninguna opción de navegador. `codex login` acepta `--with-api-key` y
`--device-auth`. Ninguna ayuda nombra la variable `BROWSER`.

**5. El producto ya lanza un binario del usuario a petición.** `meltemi
identity-link --exec` ejecuta el cliente de malla «con la entrada y la salida
heredadas» (`tui/src/run.rs:1942-1984`; `cli-contract`, «Verbos de identidad»).

## What Changes

- **Un botón «Iniciar sesión» en cada configuración de tipo cuenta.** Abre una
  terminal de la persona donde corre el inicio de sesión del CLI oficial, en la
  carpeta de esa configuración.
- **«En ventana privada».** Si el CLI deja elegir navegador, lo abre él en una
  ventana privada. Si no, Meltemi abre una ventana privada vacía y la persona pega
  el enlace que el CLI muestra. La primera tarea mide cuál toca en cada plataforma.
- **El estado, a la vista**: «Sesión iniciada», «Falta iniciar sesión» o «Sin
  comprobar». Lo responde el CLI; el daemon solo lee su código de salida.
- **«Crear e iniciar sesión»** en el formulario de una configuración nueva.
- **El daemon sigue sin ejecutar ningún inicio de sesión.** Lo compone como datos, y
  lo lanza la superficie, por un gesto de la persona.
- **`meltemi login`** hace lo mismo en el CLI, y la TUI lo ofrece desde su paleta.
- **En otro equipo no hay botón**: se muestra el comando para ejecutarlo allí.
- **El registro declara** cómo se inicia sesión y cómo se pregunta el estado de cada
  agente. El código sigue sin conocer proveedores.
- **Enmienda.** «El login compuesto, jamás ejecutado» se retira. Lo que protegía se
  conserva en requisitos nuevos: nadie lee, lista ni borra la carpeta.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `fleet-catalog`: el inicio de sesión como datos, el estado por código de salida,
  los datos del registro y la carpeta que no se toca.
- `gui-shell`: el botón, la ventana privada, el estado y el caso de otro equipo.
- `tui-shell`, `cli-contract`: el verbo `login`.

## Impact

- `core/meltemid/src/{fleet,server}.rs`, `core/meltemid/data/fleet-registry.toml`,
  `proto/`, `tui/src/{cli,run}.rs`, `tui/src/shell/`, `desktop/src/` (abrir una
  terminal), `desktop/ui/src/lib/views/{Fleet,Settings}.svelte`, `docs/`.
- Sin dependencias nuevas. El daemon sigue sin red propia: quien habla con el
  proveedor es su CLI.
- La constitución no cambia. §2 es el marco: por eso hay una revisión independiente
  antes de ofrecerlo.
- Android no cambia (design D9).
- Cinco entregas. La primera mide con los CLI reales y no promete nada antes.

## Fuera de alcance

- **«Cerrar sesión» desde Meltemi.** Destruye una credencial que no es nuestra.
  Propuesta futura: `salir-desde-la-flota`, con su propia pregunta al mantenedor.
- **Las claves de API.** `claude auth login --console` y `codex login
  --with-api-key` son de `configuracion-con-lo-suyo`. La segunda lee la clave por la
  entrada estándar: Meltemi nunca será quien la escriba.
- **Leer la salida del CLI para tomar el enlace**, y abrir el inicio de sesión en una
  terminal dentro de la ventana. Se decide con `terminal-en-el-panel` (design P4).
- **Rellenar el correo con `--email`.** Propuesta futura: `correo-al-iniciar-sesion`.
- **Iniciar sesión desde el teléfono.** El navegador y el CLI están en el equipo.
- **Comprobar el estado en segundo plano**, o avisar cuando una sesión caduca.
- **Cambiar de cuenta al llegar al límite.** Rechazado en
  `comparativo-orca-2026-12-11.md` §6.
- **Agentes cuyo registro no declara cómo se inicia sesión.** Entran como datos
  cuando se verifiquen, por `flota-ampliada`.
- **Cómo se muestra un aviso** (`avisos-que-se-van`) y **el armazón**
  (`barra-de-trabajo`).
