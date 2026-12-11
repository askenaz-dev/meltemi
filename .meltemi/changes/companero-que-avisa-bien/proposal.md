# companero-que-avisa-bien

> Vía completa: pule el compañero móvil **dentro de sus cuatro verbos**
> —monitorear, aprobar, revisar, dirigir—, por decisión del propietario del
> 2026-12-11. No hay enmienda fundacional. Nace de la segunda lectura de Orca
> (`docs/research/comparativo-orca-2026-12-11.md`, brechas MB-1 y MB-2).
> Paraguas: `segunda-lectura-de-orca`. Depende de `visto-y-pendiente`,
> `conexion-en-calma` y `apk-en-la-release`.

## Why

El compañero conecta, lista, aprueba y deja dirigir. Es correcto y es seco, y
en un teléfono lo seco cuesta:

- **Denegar es un callejón.** Se deniega y el agente se queda sin saber qué
  hacer en su lugar; hay que salir de la tarjeta, abrir la sesión y escribir.
  Orca ofrece «denegar y decirle qué hacer», en un gesto.
- **El aviso no lleva a ninguna parte.** Llega «una sesión te espera», se toca
  y se abre la app en la lista. Hay que buscar cuál.
- **Aprobar es un toque.** En el bolsillo, eso es un riesgo: la aprobación de
  una acción con efectos externos merece saber que es la persona quien toca.
  Orca no lo hace; Meltemi tiene razones constitucionales para hacerlo (§3).
- **En una tableta o un plegable es un teléfono estirado.**
- **No responde al tacto.** Aprobar y denegar no se distinguen en la mano.

Orca hace mucho más en el teléfono —empezar trabajo, adjuntar fotos, terminal,
archivos—, y eso queda fuera a propósito.

## What Changes

- **Denegar con instrucción**: la tarjeta de permiso ofrece denegar a secas o
  denegar y escribir qué hacer en su lugar; la instrucción viaja como una
  dirección, en el mismo gesto. Es aprobar más dirigir, no un verbo nuevo. El
  escritorio y la TUI ganan lo mismo.
- **El aviso lleva a su sesión**: el comando de aviso del usuario recibe un
  enlace opaco a la sesión que espera, y la app lo abre en la pantalla
  correcta; si la sesión ya no espera, lo dice. El contrato publicado del
  contenido del aviso (§9) se enmienda **con** la change, antes de existir.
- **Confirmación biométrica opcional**: antes de aprobar, el teléfono pide
  huella o rostro, con la clave que ya está sellada en el almacén de Android.
  El ajuste elige entre nunca, siempre, o solo para lo que no se puede
  deshacer.
- **Disposición ancha**: por encima de un ancho, lista y detalle lado a lado,
  con la misma navegación de cuatro destinos.
- **Háptica de confirmación**: una respuesta al aprobar y otra distinta al
  denegar; nada más vibra.
- **La cuenta de espera** en la navegación y, donde Android lo permita, en el
  icono.
- **La lista de entrega del compañero, en verde**: objetivos de 48 dp, zonas
  seguras, texto al máximo, apaisado, volver sin perder el sitio.

## Diseño

- Denegar nunca ocupa el sitio del pulgar; aprobar tampoco se dispara al
  rozar: los dos objetivos están separados al menos 8 dp y la acción
  irreversible pide confirmación.
- El campo de la instrucción lleva etiqueta visible, conserva lo escrito si el
  envío falla, y es el **único** campo de texto de esa pantalla, como hoy.
- La navegación inferior sigue en cuatro destinos con icono y etiqueta; la
  insignia se usa solo para lo que espera a una persona.
- Tocar el aviso con la app cerrada, en segundo plano o con la conexión caída
  termina en la misma pantalla, pasando por «reconectando» si hace falta.
- La háptica respeta el ajuste del sistema; con movimiento reducido las
  transiciones cambian en seco.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `mobile-companion`: + denegar con instrucción, enlace desde el aviso,
  confirmación biométrica, disposición ancha y háptica.
- `remote-access`: MODIFIED «Emisor del aviso de espera en el cliente» (el
  enlace opaco en el contrato del contenido).
- `gui-shell` y `tui-shell`: + denegar con instrucción.

## Impact

- Archivos: `mobile/src/`, `mobile/plugins/vault/` (biometría),
  `desktop/ui/src/lib/{mobile-nav,mobile-pair}.ts` y las vistas del compañero,
  `views/Permissions.svelte`, `tui/src/shell/`, `docs/acceso-remoto.md`.
- Dependencias: ninguna prevista; la biometría usa la API del sistema desde el
  plugin Kotlin que ya existe. Se confirma en el design contra el techo de
  25 MB del APK.
- Riesgo: que el enlace del aviso filtre algo. Es opaco: un identificador de
  sesión que solo resuelve el daemon del usuario.
- Riesgo: que la biometría estorbe y se apague. Por eso el valor intermedio:
  solo para lo que no se puede deshacer.

## Fuera de alcance

- Empezar una sesión desde el teléfono, adjuntar fotos, terminal, explorador
  de archivos, edición: exigen enmienda fundacional, y el propietario decidió
  que no.
- iOS.
- Un servicio de push propio o un relé: el aviso sigue siendo el comando del
  usuario.
- Que el host sirva la interfaz de la app: la interfaz viaja en el APK
  firmado.
