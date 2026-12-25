<!-- SPDX-License-Identifier: Apache-2.0 -->
# Medida — conversacion-que-continua (2026-12-24)

Windows 11, Claude Code 2.1.336 con la sesión ya iniciada de su CLI. Cubre la tarea 1.1.
Se midió el CLI oficial solo, sin Meltemi en medio: lo que se quería saber es qué
conserva el CLI, que es el supuesto del design D1. Siete llamadas cortas con `-p`, sin
herramientas y sin servidores MCP, en una carpeta de prueba.

## Lo que se midió

| Caso | Carga | Recuerda | Modelo al retomar | Tardó |
| --- | --- | --- | --- | --- |
| Tras un turno que terminó bien, sin decir modelo | sí | sí | el del primer turno (`haiku`) | 6,3 s |
| Lo mismo, pidiendo otro esfuerzo al retomar | sí | sí | el del primer turno | 6,5 s |
| Tras matar el proceso a mitad de turno | sí | la instrucción sí, la respuesta a medias no | **el predeterminado del CLI**, no `haiku` | 4,2 s |
| Tras mover la carpeta del proyecto | sí | sí | el del primer turno | 6,4 s |
| Tras devolverla a su sitio | sí | sí | el del primer turno | 6,6 s |

El tiempo es el de la llamada entera, del arranque del proceso a su salida. De eso, la
respuesta del modelo fue entre 1,8 y 2,7 s.

## Lo que dice de los supuestos del diseño

- **D1 se sostiene.** El CLI conserva una conversación cuyo proceso murió a mitad de
  turno, y la carga por su id. Guardar el id al abrir, y no al terminar, es lo que hace
  falta para poder pedirla.
- **Lo que se pierde es la respuesta a medias.** El proceso llevaba 91 líneas de
  respuesta cuando se mató. Al retomar, el agente recordaba la instrucción y dijo que no
  había escrito ningún número. El turno cortado se retoma desde su instrucción.
- **El modelo no se hereda tras un corte.** La sesión cortada había arrancado con
  `haiku` y, al retomarla sin decir modelo, el CLI usó su modelo predeterminado. Tras un
  turno que terminó bien sí lo conserva. Por eso el tramo nuevo tiene que pedir el
  modelo y el esfuerzo confirmados, como dice D8, y no fiarse de lo que el CLI recuerde.
- **Mover la carpeta no rompió la carga** en esta versión. El design no lo daba por
  hecho. No se midió si el CLI guarda la conversación en el sitio nuevo ni qué pasa si
  en el sitio viejo queda otra carpeta.

## Lo que anuncian los demás agentes

Leído del código, no medido:

- El adaptador de Claude anuncia carga de sesiones.
- El adaptador de Codex no la anuncia. Sus conversaciones continúan con el informe de
  traspaso hasta que llegue `codex-reanudar-y-mcp`.
- OpenCode y los demás agentes del catálogo: sin medir.

## Lo que no se midió

- Un turno fallido por el proveedor. No hubo forma de forzarlo sin tocar la red.
- Reiniciar el daemon. El CLI no depende del daemon para guardar; lo que cambia con el
  reinicio es lo que Meltemi recuerda, y eso lo cubren las pruebas de este cambio.
- El esfuerzo que rige tras retomar: la salida del CLI no lo dice.
- Codex con el CLI real: el instalado es el 0.77.0 y el adaptador admite desde el
  0.156.1.
- macOS y Linux.
