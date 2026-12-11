# calle-lista-para-trabajar

> Vía completa: el daemon ejecuta algo que un repositorio declara, y eso pide
> un modelo de confianza escrito antes de una línea de código. Nace de la
> segunda lectura de Orca (`docs/research/comparativo-orca-2026-12-11.md`,
> brecha WT-1). Paraguas: `segunda-lectura-de-orca`.

## Why

Un worktree recién creado está desnudo: sin dependencias instaladas, sin el
`.env` local, sin los artefactos que el proyecto necesita para compilar. El
agente que cae ahí falla en su primer comando, gasta el turno en adivinar la
instalación, o instala algo distinto de lo que el proyecto usa. En una carrera
de tres calles, eso ocurre tres veces.

Orca lo resuelve con un script de preparación, directorios compartidos y una
lista de archivos sin seguimiento que se copian. La idea es buena; su modelo
de confianza no sirve aquí. Meltemi ya escribió la regla, dos veces, en
`via-ssh-del-cliente` y en `maquinas-remotas`: **un repositorio capaz de fijar
un comando ejecutaría algo en tu máquina por el hecho de abrirlo.**

## What Changes

- **El proyecto declara su preparación**: un comando y una lista de archivos
  sin seguimiento que cada calle nueva debe recibir, en la configuración del
  proyecto.
- **Confianza explícita antes de ejecutar**: la primera vez, y cada vez que el
  comando o la lista cambian, Meltemi muestra exactamente qué correría y qué
  copiaría, y espera un sí. La confianza se guarda en el ámbito del usuario,
  ligada al proyecto y al contenido; nunca se hereda de un repositorio. Sin
  confianza, la calle nace como hoy y lo dice.
- **Corre antes del primer turno**: la preparación termina, o falla con su
  salida a la vista, antes de que el agente reciba su instrucción. Su
  ejecución queda en el registro de la sesión como cualquier otro efecto.
- **Copia acotada**: la lista tiene tope de tamaño y de cantidad; lo que lo
  excede se rehúsa con el número delante. Los archivos se copian, no se
  enlazan.
- **Paridad**: el diálogo de confianza y el progreso en el escritorio y en la
  TUI; en el CLI, un verbo que muestra, confía y prepara. Sin terminal y sin
  confianza previa, no ejecuta nada y sale con su código.

## Diseño

- El diálogo de confianza muestra el comando entero, en monoespaciada y sin
  truncar; la acción de confiar no es la que tiene el foco por defecto.
- Confiar y no confiar están separados; lo que se confía se puede revocar
  desde Ajustes, donde se ve la lista.
- El progreso de una preparación larga dice su etapa, no solo gira.
- Un fallo se queda a la vista con su salida y su remedio hasta que se
  resuelve.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `worktree-orchestration`: + requisito «La calle nace preparada, con
  confianza explícita».
- `gui-shell`, `tui-shell` y `cli-contract`: + el diálogo, el progreso y el
  verbo.

## Impact

- Archivos: `core/meltemid/` (creación de worktrees y configuración),
  `proto/schemas/v1`, `tui/`, `desktop/ui/src/lib/views/{Review,
  Settings}.svelte`, `docs/`.
- Cero dependencias nuevas.
- Riesgo: que la confianza se vuelva un clic automático. Se pide solo cuando
  algo cambió, y enseña la diferencia con lo ya confiado.
- Riesgo: secretos copiados a una calle. La lista es del proyecto y el usuario
  la ve antes; la guía dice que una calle es tan privada como el árbol del que
  sale.

## Fuera de alcance

- Inyectar secretos desde un gestor (llavero, bóveda en la nube).
- Directorios compartidos por enlace entre calles: rompen el aislamiento que
  la constitución pide (§3).
- Máquinas virtuales o contenedores por calle.
- Limpieza automática de calles por reglas: el aterrizaje sigue siendo una
  decisión explícita.
