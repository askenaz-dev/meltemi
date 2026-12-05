<!-- SPDX-License-Identifier: Apache-2.0 -->
# Smoke conducido — pantalla-quieta (2026-12-04)

La misma sonda sobre el binario de `main` (`0e0125b`) y sobre el de esta change,
en Windows 11 y con el entorno aislado. Nadie toca la pantalla mientras se mide.

## Montaje

- `cargo build -p meltemid -p meltemi -p mock-agent` y `tauri build --debug
  --no-bundle` con una configuración superpuesta por `--config`, que solo añade
  `--remote-debugging-port=9377` a `additionalBrowserArgs`.
- Las cinco variables de aislamiento y un `WEBVIEW2_USER_DATA_FOLDER` propio.
- El agente es un guion ACP de prueba que emite 300 fragmentos numerados, uno
  cada 40 ms: `mock-agent` emite uno solo y no sirve para ver un flujo.
- Un registro plantado de 815 líneas y 60 turnos en el directorio de datos
  desechable. El daemon lista las sesiones que reconstruye de sus registros.
- `node desktop/ui/scripts/probe-session.mjs <id> --park 0.5 --seconds 20`.

## En reposo: una sesión terminada, con el lector a la mitad

| 20 segundos a 1200 px | antes | después |
| --- | --- | --- |
| lecturas del registro | 14 | 0 |
| desplazamiento del transcript | 1979 px, hasta el final | 0 px |
| turnos a la vista, de 60 | 16 | 60 |
| alto de la cabecera a 900 px | 78 px, dos filas | 39 px, una fila |

## En vivo: 300 fragmentos en 15 segundos

| | resultado |
| --- | --- |
| palabras recibidas | 300, en orden, sin huecos ni repetidas |
| lecturas del registro | unas 7 por segundo |
| lector al final | siempre al final |
| lector a 60 px del comienzo | siempre a 60 px, con «↓ 153» a la vista |
| alto de la cabecera | el mismo en las 60 muestras |

**Arrancar una sesión desde el compositor.** Antes de que llegue su ficha:
cabecera 39, transcript 509, compositor 99. Después: 39, 509 y 99. Los tres
altos se registraron fotograma a fotograma.

**Un corte a mitad del turno.** Se mató el daemon y se volvió a levantar: 108
líneas en el archivo, 108 eventos en pantalla, una marca de corte en su sitio y
ninguna palabra repetida.

## La cabecera más cargada

Claude Code con su binario, perfil, chip de perfiles de Forge y «esperando
instrucción», en español. Las piezas que el agente de prueba no tiene se
pusieron en el documento para medirlas. Una fila y sin solapes a 900, 1000, 1200
y 1600 px. La primera versión se solapaba 72 px a 900 px; de ahí salió lo que
cede en el ancho mínimo.

## Declarado

- Un registro de **20 255 líneas** abre la conversación en 1,5 s, y pasar al
  registro crudo tarda 2,8 s porque se crean todas las filas. Con el binario de
  depuración.
- No se midió en macOS ni en Linux. El compañero móvil reutiliza la vista y no se
  probó en un teléfono.
- El texto en vivo aparece en grupos de unas décimas de segundo.

Los procesos del smoke se cerraron por su ruta. Ningún archivo del repositorio se
modificó para medir.
