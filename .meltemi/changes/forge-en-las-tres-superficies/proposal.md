# forge-en-las-tres-superficies

> Vía completa: lleva a la TUI, al CLI y al compañero lo que hoy solo el
> escritorio sabe hacer con un perfil de Forge. Paraguas:
> `la-familia-como-plataforma` (F3). Depende de `forge-con-contrato`.

## Why

La constitución (§4) prohíbe añadir al daemon una capacidad accesible desde
una sola superficie. Los métodos `forge/*` rozan esa línea:

- **Escritorio**: chip de perfil en el compositor y un panel en la sesión.
- **CLI**: `meltemi forge …` imprime el JSON crudo de Forge, y no hay bandera
  para el dibujo de entrada.
- **TUI**: `forge` figura en la paleta como reservado: anunciado, sin uso.
- **Compañero**: nada. Quien aprueba un permiso desde el teléfono no sabe con
  qué perfil corre la sesión que está aprobando.

Y el propio escritorio se queda corto: el dibujo de entrada se escribe en dos
campos de texto, la lista de sesiones no dice qué perfil corrió cada una, y no
hay dónde ver si Forge está sano en un proyecto.

## What Changes

- **TUI**: elegir perfil al abrir una sesión, con la misma lista filtrada por
  agente; ver el perfil de una sesión —nombre, versión, huella— y la
  referencia de sus dibujos; y abrir un dibujo con lo del usuario.
- **CLI**: `meltemi forge …` con salida legible por defecto y `--json` para lo
  crudo; `--forge-drawing` en `session`, con archivo, diagrama y revisión.
- **Escritorio**: selector de archivo para el dibujo de entrada, acotado al
  proyecto; el perfil como columna y como filtro en Sesiones; y el estado de
  Forge del proyecto —instalación, perfil por defecto, destino de Diagrams, lo
  que diga su `doctor`— donde se ven los ajustes del proyecto.
- **Compañero**: en la sesión, su perfil y la imagen del último dibujo
  capturado, de solo lectura. Es monitorear y revisar; no se elige perfil ni
  se captura.
- **Sin Forge, se dice**: donde no está instalado o no alcanza el piso, cada
  superficie lo explica con su remedio en vez de ocultar el control.

## Diseño

- El selector de perfil es una lista con etiqueta visible; cada fila dice
  perfil, versión y destino, y la elección se anuncia.
- En el compañero, la imagen del dibujo se ajusta al ancho, admite zoom con
  los gestos del sistema y tiene texto alternativo con el nombre del diagrama
  y su revisión; ningún control queda bajo la barra de gestos.
- La huella se muestra abreviada con el valor completo alcanzable por teclado
  y por toque, no solo al pasar el ratón.
- El filtro por perfil conserva su estado al volver a la lista.
- En la TUI, cada dato lleva su gemelo ASCII.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `forge-sessions`: + la paridad en las cuatro superficies.
- `tui-shell`, `cli-contract`, `gui-shell` y `mobile-companion`: + lo que cada
  una muestra.

## Impact

- Archivos: `tui/src/{cli,run}.rs`, `tui/src/shell/`,
  `desktop/ui/src/lib/views/{Home,Sessions,SessionDetail,Project}.svelte`,
  `components/ForgeSession.svelte`, las vistas del compañero,
  `docs/paridad-nucleo.md`.
- Cero dependencias nuevas; cero RPC nuevos si `forge-con-contrato` ya tipó
  los cuatro.
- Riesgo: una imagen de dibujo pesada por un túnel lento. Se pide a demanda,
  con su esqueleto, y se puede cancelar.

## Fuera de alcance

- Elegir perfil o capturar desde el teléfono.
- El perfil en proponer, planificar e implementar: `perfil-en-todo-el-metodo`.
- Ver un `.meltemi` cualquiera del proyecto: `diagramas-a-la-vista`.
- Las tarjetas de calidad de skills que Forge está construyendo: quedan
  nombradas como `tarjetas-de-skills`, sin abrir.
