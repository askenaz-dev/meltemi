# actualizacion-de-la-familia

> Vía completa (proposal → design → specs → tasks): una change paraguas, como
> `entrega-sin-huecos`, que diseña cómo se entera el usuario de una versión
> nueva de cualquier pieza de Meltemi instalada en su máquina y cómo la aplica,
> y ordena las changes de cada repositorio que lo hacen posible. Sustituye a la
> fila `aviso-de-version` de la tanda de la pantalla de sesión, y enmienda la
> decisión D5 de `distribucion-y-actualizacion`.

## Decisiones del propietario

- **2026-12-04.** El escritorio consulta a GitHub la última release, avisa y
  ofrece actualizar. El daemon sigue sin red. Esto revierte, solo para el
  cliente, el «ninguna comprobación de versión por red» de
  `distribucion-y-actualizacion`.
- **2026-12-05.** Adelantarla en la tanda, y que cubra **todo lo que Meltemi
  instala**: el paquete de Forge, sus skills y lo demás, no solo el instalador
  del escritorio. La web ya se actualiza sola; lo que falta son los paquetes que
  se instalan.

## Why

Hoy nada de lo que Meltemi instala sabe que existe una versión nueva:

- El escritorio, el CLI y el daemon se actualizan descargando de nuevo desde la
  página de releases. Cada push a `main` publica una, así que se quedan atrás en
  horas.
- El paquete de Forge, que es la aplicación que el propietario usa a diario, se
  arma a mano con binarios locales del IDE y un runtime de Diagrams montado sin
  script. Su repositorio es privado, así que nadie puede descargarlo sin un
  token, y su lanzador nunca reinstala una rueda más nueva.
- Los perfiles de Forge, con sus skills, no se pueden adoptar en una versión
  nueva en un proyecto que ya los tiene.
- El CLI de Diagrams se actualiza con npm a mano, y el skill de Diagrams
  copiado a un proyecto no tiene forma de saber que quedó viejo.

## What Changes

- **Un actualizador del lado del cliente**, en el CLI (`meltemi update`) y en el
  escritorio, que consulta la última release de cada pieza instalada, dice qué
  hay de nuevo y la aplica solo cuando el usuario lo pide.
- **Una forma de aplicar por cada manera de instalar**: el paquete de Forge en
  su carpeta, el instalador del escritorio, el núcleo instalado por script, los
  gestores de paquetes y el CLI de Diagrams por npm. Las piezas que ya se
  actualizan solas (la web, el MCP alojado, la extensión de VS Code, los plugins
  de las tiendas de agentes) solo se nombran.
- **Un paquete de Forge que se puede actualizar**: construido en CI a partir de
  releases publicadas, descargable sin token, con un manifiesto de lo que lleva
  y un paso de actualización que conserva los datos del usuario.
- **Skills al día con permiso**: los perfiles de Forge y el skill de Diagrams
  dicen cuándo hay una versión nueva y se adoptan por proyecto, sin pisar lo que
  el usuario cambió.
- **Las changes de cada repositorio** que hacen falta, en el orden del design.

## Capabilities

### New Capabilities

- `update-channel`: cómo el cliente se entera de una versión nueva de cada pieza
  instalada, qué consulta, cuándo, con qué consentimiento y cómo aplica según la
  forma de instalación. La crea la change hija `actualizar-desde-el-cliente`, que
  lleva los requisitos del IDE; este paraguas conserva los del paquete de Forge y
  los skills.

### Modified Capabilities

- `release-distribution`: la actualización deja de ser solo del gestor de
  paquetes; la decisión D5 de `distribucion-y-actualizacion` se enmienda.
- `gui-shell` y `cli-contract`: el aviso, la lista de lo actualizable y la orden
  de actualizar. Sus requisitos están en `actualizar-desde-el-cliente`.

## Impact

- IDE: un módulo de actualización en el cliente, la vista y el CLI; un recurso
  nuevo por release (el escritorio sin instalador, para el paquete de Forge).
- Forge: build en CI, descarga pública, manifiesto del paquete, actualización en
  su carpeta y adopción de perfiles. Lo hace una change en ese repositorio.
- Diagrams: un runtime portátil publicado con cada release y la huella de los
  skills instalados. Lo hace una change en ese repositorio.
- Ninguna red en el daemon. La consulta sale del cliente y se puede apagar.

## Fuera de alcance

- Actualizar sin que el usuario lo pida.
- Firmas de plataforma: siguen en `firma-de-plataforma`. Hasta entonces el
  sistema puede advertir al abrir un instalador nuevo.
- Bajar de versión.
