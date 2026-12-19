<!-- SPDX-License-Identifier: Apache-2.0 -->
# Smoke conducido — pulido-de-la-sesion y aviso-de-version-en-calma (2026-12-18)

Windows 11, binario de depuración (`tauri build --debug --no-bundle`) con puerto de
depuración, extremo, datos y configuración propios. El agente es un guion ACP que
repite el orden de la sesión que grabó el propietario: pensamientos vacíos, un
mensaje con un salto de línea suelto y cinco herramientas con permiso.

## Antes y después

«Antes» es la grabación del propietario sobre v0.2.57 y su registro. «Después» es
este binario, medido.

| | v0.2.57 | esta tanda |
| --- | --- | --- |
| el permiso que espera, a la vista | desaparece medio segundo cada dos | 902 cuadros en 15 s, ninguno sin él |
| avisos tras los permisos | uno fijo por petición y otro por decisión | ninguno, tras cinco |
| JSON del protocolo en la conversación | una línea por pensamiento vacío | ninguna |
| la herramienta y su permiso | dos bloques | una fila |
| opciones | «Allow once», «Reject» | «Permitir una vez», «Rechazar» |
| Enter en los compositores | nada | envía; con un turno en curso, encola sin interrumpir |
| ancho de la barra lateral | fijo | 218 → 338 px arrastrando, y lo recuerda al recargar |
| «Actualizaciones» en la franja superior | siempre | no existe |

## Lo demás que se miró

- **Se mata el daemon y se levanta otro**: el banner aparece, se va solo y la barra
  vuelve a poblarse.
- **Versión nueva simulada** en la respuesta del host: la tarjeta nombra las dos
  piezas, «Más tarde» la guarda, la barra de estado dice «Versión nueva 0.2.58» y al
  pulsarla vuelve.
- **La tarjeta sobre un permiso que espera**: termina en 259 px y el compositor
  empieza en 510, a 1280 × 800.
- **Tema claro**: la píldora y las teclas se leen.

## Encontrado y corregido al mirar

- La tarjeta salía sobre el botón de enviar y las opciones del permiso. Al abrir la
  aplicación daba igual; a mitad de un turno, no. Cambió de esquina.
- El campo decía «Enter envía» también con un turno en curso, donde encola, y con una
  pregunta abierta, donde contesta.

## El compañero Android

El propietario preguntó por el teléfono antes de fusionar, y la revisión encontró que
tenía el mismo defecto, más visible. `npm run test:mobile-ui` monta el compañero real
sobre un canal simulado:

- con el almacén de conexión anterior falla: la sesión abierta se vacía con cada
  estado del puente; con el nuevo, diez estados seguidos no cambian nada en pantalla ni
  vuelven a leer la lista o el registro;
- un cambio de estado, una sesión abierta desde otro cliente y un permiso resuelto en
  otro sitio llegan sin sondeo;
- la navegación dice «1 waiting» con un permiso pendiente;
- un turno con solo pensamientos no dibuja una tarjeta, y los finales se leen con
  palabras.

Las tres pantallas se miraron a 390 × 844 en tema oscuro. Al retirar el sondeo
accidental se vio que el daemon no avisaba cuando una petición vencida sale de la cola:
corregido en el daemon, con prueba.

## Puertas

`cargo fmt --check`, `clippy --workspace --all-targets -D warnings` y `cargo test
--workspace` en Windows. En `desktop/ui`: `check`, `lint:i18n`, `check:forms`, 173
pruebas y los cuatro escenarios de navegador.
`test:polish-ui` falla al retirar la corrección del enlace o la del fragmento vacío.

## Declarado

- No se ejercitó con Claude Code real: los permisos los pidió un guion.
- No se probó un método de entrada IME real, ni la app en macOS, Linux o un teléfono
  físico.
- La consulta de cada hora se probó por su módulo y su cableado, no esperando una hora.
- Una misma llamada de Claude Code pregunta a veces dos veces. Sigue igual; es de
  `permisos-sin-ruido`.
