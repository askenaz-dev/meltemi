# Research interno: la ventana emergente de avisos

> **Documento de investigación interna** para `avisos-que-se-van` (tarea 3.1). Dice
> qué permite cada plataforma a una ventana de Tauri que avisa sin quitar el foco.
> Windows está **medido** en una máquina, el 2026-12-24. macOS y Linux están
> **leídos** en el código de Tauri y en la documentación de cada plataforma: nadie
> los midió todavía. Cada dato dice a cuál de los dos grupos pertenece.

## Qué se quería saber

El diseño (D6) pide una ventana pequeña que:

1. no tome el foco de la aplicación en que la persona escribe;
2. quede siempre encima;
3. no aparezca en la barra de tareas;
4. se coloque en una esquina del área de trabajo del monitor, sin tapar la barra de
   tareas ni el Dock;
5. se pueda ocultar y volver a mostrar con otro tamaño sin tomar el foco.

Además: si se puede leer que el sistema está en presentación, en pantalla completa o
en horas de silencio, y si la notificación del sistema entrega la pulsación.

## Con qué

Versiones fijadas en `Cargo.lock`: `tauri` 2.11.5, `tauri-runtime-wry` 2.11.4,
`tao` 0.35.3, `wry` 0.55.1, `tauri-plugin-notification` 2.3.3.

Tauri ofrece las cuatro palabras que hacen falta en `WebviewWindowBuilder`:
`focused(false)`, `focusable(false)`, `always_on_top(true)` y `skip_taskbar(true)`.
El área de trabajo sale de `Monitor::work_area()`.

## Windows: medido

**Máquina**: Windows 11 Pro 10.0.26300, un monitor de 3840 × 2160 a 250 %
(240 ppp), barra de tareas abajo. No había un segundo monitor.

**Método**: un binario de prueba del crate `desktop` que usa `desktop/src/popup.rs`
tal como queda en el producto, con una hoja de avisos propia, sin puente y sin
daemon. Un guion de PowerShell lo lanza, lee qué ventana tiene el primer plano
antes y durante, los estilos de la ventana, su rectángulo y los botones de la barra
de tareas. La ventana se crea desde fuera del hilo principal, como lo hace un
comando asíncrono. Ni el binario ni el guion quedan en el repositorio.

Hubo que compilar el binario con la característica `custom-protocol` de `tauri`. Sin
ella, un `cargo build` normal produce un binario de desarrollo que carga sus páginas
de `devUrl`, y la ventana emergente se queda en blanco.

| Pregunta | Resultado | Cómo se midió |
|---|---|---|
| ¿Toma el foco al mostrarse? | **No**. La ventana en primer plano fue la misma antes y durante | `GetForegroundWindow` antes y 4 s después |
| ¿Y al ocultarse y volver a mostrarse con otro tamaño? | **No** | Lo mismo, tras `hide`, `set_size`, `set_position` y `show` |
| ¿Queda encima? | **Sí**: lleva `WS_EX_TOPMOST` | `GetWindowLongPtr(GWL_EXSTYLE)` = `0x08040118` |
| ¿Se puede activar con un clic? | **No**: lleva `WS_EX_NOACTIVATE` | El mismo estilo. No se pulsó con una persona |
| ¿Aparece en la barra de tareas? | **No**. Ningún botón de la barra la nombra | UI Automation sobre `Shell_TrayWnd`, 28 elementos |
| ¿El área de trabajo es la del sistema? | **Sí**: `(0, 0, 3840, 2040)` en los dos | `Monitor::work_area()` contra `SPI_GETWORKAREA` |
| ¿Queda dentro del área de trabajo? | **Sí**, en las dos esquinas, a 27 px físicos de cada borde | `DWMWA_EXTENDED_FRAME_BOUNDS` |
| ¿Crear la ventana desde un comando bloquea? | **No**, si el comando es asíncrono | La ventana se creó y se mostró |

**El marco invisible.** Una ventana sin decoración de 900 × 330 px físicos dice
ocupar 932 × 349. Lo que dibuja empieza 16 px dentro por la izquierda, 16 por la
derecha y por abajo, y 3 por arriba. Colocar el rectángulo exterior en el margen
deja el aviso fuera de sitio, y por una cantidad distinta a cada escala.
`popup::origin` resta ese marco a partir de lo que Tauri dice del tamaño interior y
del exterior. Donde los dos coinciden, el marco es cero y no cambia nada.

**Una esquina compartida.** En una de las medidas, la notificación de otra
aplicación ocupaba la esquina inferior derecha y tapaba la ventana emergente. Las
notificaciones de Windows salen en esa misma esquina y por encima de las ventanas
que quedan siempre encima. Es una razón para elegir «arriba a la derecha».

**Lo que no se midió en Windows**

- Pulsar la ventana con una persona. Hace falta para saber si `set_focus` trae la
  ventana principal al frente desde minimizada: Windows solo deja pasar al primer
  plano a quien recibió la última entrada del usuario, y una prueba sin clic no la
  recibe.
- Las escalas de 100 %, 150 % y 200 %, y un segundo monitor. `popup::origin` tiene
  pruebas con esos números; la máquina solo tenía 250 % y un monitor.
- Una aplicación en pantalla completa exclusiva.

## El estado del sistema

En Windows, `SHQueryUserNotificationState` respondió `5`
(`QUNS_ACCEPTS_NOTIFICATIONS`) desde PowerShell. Esa función distingue
presentación, pantalla completa de Direct3D, «ocupado» y horas de silencio, así que
**se puede leer**. Tauri no la expone. Llamarla desde el escritorio pide la crate
`windows` como dependencia directa, o una declaración `unsafe` propia. El diseño no
nombra ninguna de las dos, y por eso la tarea 3.5 queda sin hacer.

En macOS y en Linux no se midió. Leído: macOS no da el estado de «Concentración»
a una aplicación sin una autorización de la persona. En Linux no hay una interfaz
común: algunos servidores de notificaciones publican si están inhibidos y otros no.

## La notificación del sistema y su pulsación

Leído en `tauri-plugin-notification` 2.3.3. En escritorio, `show()` entrega la
notificación a `notify-rust` y vuelve: no espera ninguna respuesta. El evento
`actionPerformed`, que es el que oye `onAction`, solo lo emiten las
implementaciones de Android y de iOS. **En escritorio el complemento no entrega la
pulsación.** Quien elija «Notificación del sistema» recibe el aviso, pero pulsarlo
no abre la sesión que espera.

## macOS: leído, no medido

Fuente: `tao` 0.35.3 (`src/platform_impl/macos/window.rs`), `tauri-runtime-wry`
2.11.4 (`src/monitor/macos.rs`) y los comentarios de `tauri` 2.11.5.

| Pregunta | Qué dice el código |
|---|---|
| Foco | `focusable(false)` hace que `canBecomeKeyWindow` responda que no. `focused(false)` muestra con `orderFront` y no con `makeKeyAndOrderFront` |
| Encima | `always_on_top` pone la ventana en `NSFloatingWindowLevel` |
| Barra de tareas | `skip_taskbar` dice «macOS: Unsupported». El Dock lista aplicaciones y no ventanas, así que no añade nada |
| Área de trabajo | `work_area()` es `NSScreen.visibleFrame`, que descuenta el Dock y la barra de menús |

Dudas que solo una medida resuelve: si mostrar la ventana activa la aplicación
aunque la ventana no sea la principal, y si se ve sobre una aplicación en pantalla
completa, que vive en otro espacio. Tauri tiene `visible_on_all_workspaces` para lo
segundo; no se usa hasta medirlo.

## Linux: leído, no medido

Fuente: `tao` 0.35.3 (`src/platform_impl/linux/window.rs`) y `tauri-runtime-wry`
2.11.4 (`src/monitor/linux.rs`).

| Pregunta | X11 | Wayland |
|---|---|---|
| Foco | La ventana se crea con `accept_focus(false)` | Igual |
| Encima | `set_keep_above(true)`. Es una petición al gestor de ventanas | El compositor la ignora |
| Barra de tareas | `set_skip_taskbar_hint` | Depende del compositor |
| Colocación | `window.move_(x, y)`. Los gestores de X11 la respetan | **No existe**: un cliente de Wayland no elige dónde va su ventana |
| Área de trabajo | `gdk_monitor.workarea()` | La misma llamada |

En Wayland la ventana se abriría donde el compositor quiera, y no encima. Por eso
ahí la salida es la notificación del sistema (D6). `popup::can_place` lo decide por
el entorno: `WAYLAND_DISPLAY` con valor, o `XDG_SESSION_TYPE=wayland`, salvo que
`GDK_BACKEND` empiece por `x11`. Esa regla tiene pruebas, y nadie la ejecutó en un
escritorio Wayland.

## Qué se hizo con esto

- La ventana emergente se implementó como la midió Windows: `desktop/src/popup.rs`.
- Su creación es un comando asíncrono. En Windows, crear una ventana desde un
  comando síncrono bloquea la aplicación.
- La colocación resta el marco invisible.
- Donde `popup::can_place` dice que no, se usa la notificación del sistema y Ajustes
  lo dice.
- La tarea 3.5 no se hizo. Falta decidir cómo llamar a la función del sistema.

## Qué falta medir

| Qué | Hace falta |
|---|---|
| La ventana emergente en macOS: foco, nivel, pantalla completa | Una máquina con macOS |
| La ventana emergente en Linux con X11, y la salida en Wayland | Una máquina con Linux, en las dos sesiones |
| Colocación a 100 %, 150 % y 200 %, y con dos monitores | Otra pantalla o cambiar la escala |
| Pulsar la ventana con la principal minimizada | Una persona |
| La pausa al pasar el puntero, de extremo a extremo | Una persona |
