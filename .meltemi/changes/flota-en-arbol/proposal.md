# flota-en-arbol

> Vía completa: cambia el contrato, las tres superficies y el compañero Android, y
> pone un solo nombre donde hoy hay tres. Nace del análisis
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (secciones 1.2, 1.7 y 4).
> Continúa `flota-por-suscripcion` y responde la pregunta que dejó abierta sobre
> plegar. Va delante de `entrar-desde-la-flota`, que pone el inicio de sesión en el
> árbol, y de `configuracion-con-lo-suyo`, que llena lo que cuelga de cada nodo.

## Why

El mantenedor pidió la flota como un plegable: «abrir un agente y añadirle cuentas:
la propia, la del trabajo, una clave de API, otra». Y pidió mejorar cómo se
presenta el adaptador en el panel. Leído el código, hay cinco causas.

**1. Una cosa con tres nombres.** «Cuenta», «perfil» y «suscripción» son el mismo
registro, el perfil de lanzamiento (`core/meltemid/src/config.rs:50-72`). El botón
dice «Añadir cuenta» o «Añadir perfil» según un dato del registro, y los dos llaman
a la misma función (`desktop/ui/src/lib/views/Fleet.svelte:111-115, 302`). La fila
creada dice «suscripción de…» y su origen, «perfil».

**2. El nombre es un identificador.** «Test» se rehúsa: solo valen minúsculas,
cifras y guiones, porque el nombre es también el de una carpeta
(`subscriptions.rs:37-45`, `server.rs:3014-3019`). El rehúso sale en inglés, arriba
de todas las vistas, y no junto al campo (`Fleet.svelte:148-152`, `App.svelte:721`).

**3. La lista no se pliega ni se ordena por lo que importa.** El registro trae diez
agentes (`core/meltemid/data/fleet-registry.toml`). En el equipo del mantenedor,
ocho dicen «no detectado», cada uno con los mismos dos botones
(`Fleet.svelte:299-312`). `flota-ampliada` propone sumar una docena de entradas más.

**4. Las rutas se parten letra a letra.** El panel mide 268 px y la ruta del
binario va en una columna estrecha que corta en cualquier carácter
(`Fleet.svelte:369-370, 595, 605-607`; `Drawer.svelte:51`). Las capas, el nivel, el
origen y el identificador ocupan el panel antes que lo que la persona vino a hacer.

**5. El terminal dice menos.** La vista Flota de la TUI lista las configuraciones
al final, sin decir de qué agente son (`tui/src/shell/render.rs:395-558`). El CLI
sí lo dice (`tui/src/run.rs:2611-2613`).

## What Changes

- **La flota es un árbol.** Cada agente instalado es un nodo; debajo, sus
  configuraciones. Se pliega y se recorre con las flechas, con el patrón `treegrid`
  de WAI-ARIA. Lo que la persona plegó se recuerda.
- **Un solo nombre: «configuración».** Sustituye a cuenta, perfil, suscripción y
  vínculo en todas las vistas y en las cuatro superficies. El contrato no cambia de
  nombres.
- **«Predeterminada» es la primera configuración de cada agente**: la carpeta que
  el CLI usa cuando no se le indica otra.
- **El nombre es libre.** «Test» y «Cuenta del trabajo» valen. El identificador se
  deriva en el daemon, se muestra antes de crear y no cambia al renombrar.
- **El error va junto a su campo, en el idioma de la interfaz.** El daemon dice el
  motivo como dato. Lo escrito no se pierde.
- **Lo no instalado va a un grupo plegado**, con su cuenta. Se despliega solo
  cuando no hay ningún agente instalado.
- **Las capas son detalle técnico.** El panel dice en una frase cómo maneja Meltemi
  al agente. Las rutas se leen enteras y se cortan solo en sus separadores.
- **Cada estado vacío trae su mensaje y su acción.**
- **La TUI y el CLI muestran el mismo árbol, en texto.**
- **Android**: el compañero nombra la configuración de una sesión por su nombre.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `fleet-catalog`: nombre libre e identificador derivado, renombrar, motivo del
  rehúso como dato, origen de cada configuración y la Flota de la TUI en árbol.
- `gui-shell`: el árbol, su teclado, el formulario, el panel de detalle y los
  estados vacíos.
- `tui-shell`, `cli-contract`: nombre libre, renombrar y el listado agrupado.
- `mobile-companion`: el nombre de la configuración en una sesión.

## Impact

- `core/meltemid/src/{subscriptions,config,fleet,server}.rs`, `proto/`,
  `desktop/ui/src/lib/{views/Fleet.svelte,fleet-groups.ts,messages.ts,stores.ts,
  ui-state.ts}`, `desktop/ui/src/Mobile.svelte`, `desktop/src/uistate.rs`,
  `tui/src/{cli,run}.rs`, `tui/src/shell/`, `docs/`.
- Sin dependencias nuevas y sin red. La constitución no cambia.
- Aditivo en el contrato: un cliente anterior sigue leyendo `fleet/list` y creando
  con `name`.
- Cuatro entregas, cada una publicable por separado.

## Fuera de alcance

- **Lanzar el inicio de sesión y decir si hay sesión iniciada**:
  `entrar-desde-la-flota`. Aquí, crear una configuración sigue mostrando el comando
  para copiar.
- **El harness, los valores por defecto y el acceso por clave de API de cada
  configuración**: `configuracion-con-lo-suyo`. Este cambio deja el sitio (design D8).
- **Dónde y cuánto dura un aviso**: `avisos-que-se-van`.
- **El armazón de la ventana y el destino «Flota» en el riel**: `barra-de-trabajo`.
- **Más agentes en el registro**: `flota-ampliada`, que este cambio hace viable.
- **Declarar agentes propios desde la interfaz**: `registro-agentes-en-superficie`.
- **Buscar o filtrar dentro del árbol.** Con diez agentes no hace falta. Propuesta
  futura si `flota-ampliada` lo pide.
- **Mostrar la versión del CLI en la fila.** La detección no ejecuta nada
  (`fleet-catalog`, «Detección local pasiva de binarios»). Propuesta futura:
  `version-del-cli-a-la-vista`.
- **Renombrar los verbos `link` y `unlink` y los métodos `subscription/*`.** Son
  contrato, y hay guiones que los usan.
