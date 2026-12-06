<!-- SPDX-License-Identifier: Apache-2.0 -->
# Prueba en Windows — actualizar-desde-el-cliente (2026-12-05)

Windows 11, binarios de depuración de la rama y la release publicada **v0.2.38**
como destino real. Todo corrió en un entorno aislado: pipe, datos y configuración
propios, nada del daemon ni de las instalaciones del propietario. Capturas y el
JSON de la actualización real en `C:/meltemi/artifacts/ide-actualizar-desde-el-cliente/`.

## El núcleo, instalado como lo deja el script

Una carpeta con `meltemi`, `meltemid` y los dos adaptadores de la rama (versión
`0.2.0`), su daemon en un pipe propio y una sesión en curso con un agente de prueba.

| Paso | Resultado |
| --- | --- |
| `meltemi update --check` | `↑ core 0.2.0 → 0.2.38 (installed by script)`, con el enlace a las novedades; salida **16** |
| `meltemi update --yes` con la sesión viva | no detiene nada: nombra la sesión por su título (`Long stream (09af185a)`) y sale con **13**; la sesión sigue activa y los binarios no cambian |
| `meltemi update --yes` desde un espejo `file://` con el checksum alterado | rechazado: dice el hash esperado y el obtenido, borra el archivo, no abre nada y sale con **1**; el daemon sigue respondiendo |
| `meltemi update --yes` contra GitHub, sin sesiones | descarga `meltemi-Windows.zip` de `v0.2.38`, **checksum y atestación verificados** con `gh`, detiene el daemon y reemplaza los cuatro binarios en su carpeta; `meltemi --version` dice `0.2.38` |
| El siguiente uso | arranca el daemon nuevo: `daemon 0.2.38` |

Los binarios anteriores quedan al lado como `.old`, porque Windows no deja
sobrescribir un ejecutable en uso. Los borra la siguiente consulta de una versión
que ya traiga el actualizador; la v0.2.38 instalada todavía no lo trae.

## El escritorio

El ejecutable de la rama se copió a una ruta con la forma de una instalación por
MSI, para que el aviso lo ofrezca. Nunca se pulsó «Actualizar».

- **Al abrir** consultó a GitHub y mostró el aviso flotante: «Hay versiones nuevas ·
  Escritorio 0.2.0 → 0.2.38 · Novedades · Actualizar · Ahora no», en 1200 y 900 px,
  sobre la esquina y encima de la barra de estado.
- **No mueve la vista**: el aviso es `position: fixed`, y las cajas de la vista
  principal, la barra lateral y el pie miden lo mismo con el aviso y sin él.
- **«Ahora no»** guardó `desktop@0.2.38` en `updates.json`. Al reabrir el mismo día
  no hubo petición (la hora de la consulta no cambió) ni aviso.
- **Ajustes › Información › Actualizaciones**: el interruptor, «Consultar ahora»
  (consulta aunque ya lo hiciera ese día), la lista con el escritorio («hay 0.2.38»)
  y el núcleo («compilado desde el código»), y lo que se actualiza solo.
- **Con `[updates] check = false`** en `config.toml`: al abrir no hubo petición
  (`updates.json` ni siquiera se creó), no hubo aviso y Ajustes mostró el
  interruptor apagado y deshabilitado, con la razón.

## Encontrado y corregido

- **Una sesión viva no frenaba el núcleo.** La primera pasada reemplazó los
  binarios y la sesión quedó interrumpida. La conexión del actualizador soltaba el
  canal por el que el daemon empuja avisos, y el daemon empuja el estado de cada
  sesión al inicializar, así que la conexión dejaba de leer y la lista volvía
  vacía. Ahora el canal vive con la conexión, las sesiones vivas salen de `status`
  y un daemon que responde pero no da su lista no se detiene. Una prueba nueva
  (`core/meltemid/tests/e2e_actualizar.rs`) sirve el protocolo real y falla con el
  código anterior.
- **Ajustes decía «hay 0.2.38 · Novedades»** para un núcleo compilado desde el
  código, que no se ofrece. Esas filas dicen ahora solo cómo se actualizan.

## Declarado

- **No se probó**: el MSI, el DMG y el deb abiertos de verdad, npm instalando el
  CLI de Diagrams (no está instalado en esta máquina) y macOS y Linux. Están
  cubiertos por pruebas unitarias del reparto por canal, no por esta pasada.
- El barrido de los `.old` y de las descargas anteriores se probó en pruebas
  unitarias; aquí no, por lo dicho arriba.
