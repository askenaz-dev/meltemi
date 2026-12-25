<!-- SPDX-License-Identifier: Apache-2.0 -->
# Medida antes de prometer: la terminal del panel

> **Nota de investigación interna** de `terminal-en-el-panel`, tarea 1.1. Fecha:
> 2026-12-24. Mide las dos dependencias que el design D3 propone contra las
> auditorías del repositorio y prueba un prototipo desechable en Windows. Lo que
> dice de macOS y Linux está **leído y no medido**, y así se marca.

## Resultado en una línea

Las dos dependencias pasan las auditorías sin ninguna excepción nueva, y el
prototipo abre el shell, lee el eco, cambia el tamaño y cierra el árbol en
Windows. Dos cosas que el design no decía obligan a la implementación: ConPTY
pregunta por el cursor al arrancar y espera la respuesta, y `portable-pty` carga
`conpty.dll` por nombre, lo que incluye la carpeta actual del proceso.

## Versiones fijadas

| Paquete | Versión | Publicada | Licencia | Dónde |
|---|---|---|---|---|
| `portable-pty` (crates.io) | `=0.9.0` | 2025-02-11 | MIT | `desktop/Cargo.toml`, solo el crate del escritorio |
| `@xterm/xterm` (npm) | `6.0.0` | 2025-12-22 | MIT | `desktop/ui/package.json`, `dependencies` |
| `@xterm/addon-fit` (npm) | `0.11.0` | 2025-12-22 | MIT | `desktop/ui/package.json`, `dependencies` |

Las tres son la última versión estable el 2026-12-24 (`max_stable_version` de
crates.io; `dist-tags.latest` de npm). Se fijan exactas, como el resto del
espacio de trabajo: `=` en Cargo y la versión sin rango en npm.

`@xterm/xterm` 6 es una versión mayor; D3 nombraba «xterm.js» sin versión. La
tarea 2.3 escribe contra la API de la 6.

## Licencias de lo que entra

### Rust

`portable-pty` trae ocho crates que el `Cargo.lock` no tenía:

| Crate | Versión | Licencia |
|---|---|---|
| `portable-pty` | 0.9.0 | MIT |
| `filedescriptor` | 0.8.3 | MIT |
| `nix` | 0.28.0 | MIT |
| `cfg_aliases` | 0.1.1 | MIT |
| `downcast-rs` | 1.2.1 | MIT/Apache-2.0 |
| `serial2` | 0.2.41 | BSD-2-Clause OR Apache-2.0 |
| `shared_library` | 0.1.9 | Apache-2.0/MIT |
| `winreg` | 0.10.1 | MIT |

El resto de su árbol ya estaba en el lockfile: `anyhow`, `bitflags` 1 y 2,
`lazy_static`, `libc`, `log`, `shell-words`, `thiserror` 1, `winapi` 0.3 y sus
dos crates de plataforma, `windows-sys`, `serde_derive`. Todas las licencias
están en la lista permitida de `deny.toml`.

### npm

`@xterm/xterm` 6.0.0 y `@xterm/addon-fit` 0.11.0 declaran MIT en su
`package.json` y en su `LICENSE`, y **no tienen dependencias ni dependencias
pares**: el lockfile gana exactamente dos entradas.

## Lo que dijeron las auditorías

| Auditoría | Antes | Después |
|---|---|---|
| `cargo deny check` (licencias, avisos, fuentes, prohibiciones; base de avisos descargada el 2026-12-24) | `advisories ok, bans ok, licenses ok, sources ok`; 56 avisos de duplicado | `advisories ok, bans ok, licenses ok, sources ok`; 59 avisos de duplicado |
| `npm audit --audit-level=high` en `desktop/ui` | 0 vulnerabilidades, 77 paquetes | 0 vulnerabilidades, 79 paquetes |

Los tres duplicados nuevos son advertencias (`multiple-versions = "warn"`), no
fallos: `nix` 0.28 junto a la 0.31 que ya estaba, `winreg` 0.10 junto a la 0.55,
y `cfg_aliases` 0.1 junto a la 0.2. Ninguno es un aviso de seguridad. **No se
añadió ninguna excepción a `deny.toml`.**

`npm audit` no mira licencias y el repositorio no tiene otra auditoría de
licencias para npm; la de esta nota se hizo a mano, sobre los dos paquetes, que
son todo lo que entra.

## El prototipo

Un binario desechable fuera del repositorio
(`%TEMP%\claude\…\scratchpad\pty-proto`), con `portable-pty =0.9.0` y el crate
`meltemi-process` del propio repositorio por ruta. Máquina: Windows 11 Pro
10.0.26300, x86_64, toolchain 1.97.0. El shell corrió solo comandos `echo` y
`exit`, con `-NoProfile` para que no se ejecutara ningún perfil de la persona.

Qué hizo, y qué midió en cinco corridas:

1. **Elegir el shell como dice D4**: `pwsh.exe` estaba en el `PATH`, así que fue
   `C:\Program Files\PowerShell\7\pwsh.exe`.
2. **Abrirlo** en un pseudoterminal de 24×80, en una carpeta temporal, con el
   entorno del proceso menos toda variable que empieza por `MELTEMI_`, y con
   `TERM=xterm-256color` y `TERM_PROGRAM=meltemi`. El shell entró en el *job
   object* de `meltemi_process::Scope` nada más nacer. Primera salida: 45 a 69 ms
   después de `openpty`.
3. **Escribir `echo hello` y leerlo**: el texto volvió dos veces (lo tecleado y
   lo impreso) entre 81 y 102 ms después de escribir, con sondeo de 20 ms.
4. **Comprobar lo que el shell ve**: `$PWD` era la carpeta pedida; una variable
   `MELTEMI_PROTO_MARKER` puesta en el proceso del prototipo llegó vacía al
   shell; `TERM` y `TERM_PROGRAM` llegaron con su valor.
5. **Cambiar el tamaño**: el shell decía `80x24` antes y `120x40` después de
   `resize`; la llamada tardó entre 10 y 26 µs.
6. **Cerrar terminando el ámbito** (`Scope::end`): el shell salió en 118 a 156 µs
   con código 1; el sistema ya no lo encontraba; soltar el escritor y el maestro
   (`ClosePseudoConsole`) tardó menos de 30 µs; el hilo lector llegó a fin de
   archivo en unos 20 ms; el `conhost.exe` de la pseudoconsola desapareció en
   menos de 410 ms (cota superior: incluye lo que tarda la consulta de procesos).
7. **Cerrar porque la persona escribe `exit`**: código 0 en 81 a 158 ms.
8. **Soltar el ámbito sin terminarlo**, que es lo que pasa si el escritorio cae:
   el shell salió en 154 a 198 µs. Es la garantía del núcleo que
   `meltemi-process` ya da a los agentes.
9. **Cerrar la pseudoconsola con el shell vivo**: el shell salió solo en unos
   20 ms.

Al final de cada corrida, el único hijo del prototipo era la consulta de
procesos que lo comprobaba: ni shells ni `conhost.exe` huérfanos.

Lo que el prototipo **no** midió, por correr solo `echo` y `exit`: un nieto (un
programa lanzado desde el shell) que sobreviva o no al cierre. Lo cubre la
prueba de la tarea 2.1, que lanza uno inocuo desde el shell y comprueba que el
cierre se lo lleva.

## Lo que contradice o precisa el design

### 1. ConPTY pregunta por el cursor y espera

`portable-pty` crea la pseudoconsola con `PSEUDOCONSOLE_INHERIT_CURSOR`. Con esa
marca, lo primero que emite es `ESC [ 6 n` (DSR, «¿dónde está el cursor?») y no
deja salir nada más hasta que la terminal responde `ESC [ fila ; columna R`. En
la primera corrida, sin respuesta, el shell no imprimió nada en diez segundos.
Con la respuesta, todo lo demás funcionó.

Consecuencias para la implementación:

- `@xterm/xterm` responde a DSR por sí mismo (`deviceStatus`, CPR) y esa
  respuesta sale por su evento de datos. El lado Rust la escribe al
  pseudoterminal como cualquier tecla, sin filtrarla.
- La salida no se puede retener hasta «más tarde»: si nadie la lee y responde,
  el shell espera.
- **Cerrar la pseudoconsola no basta para terminar el shell.** En la corrida
  sin respuesta, el shell siguió vivo diez segundos después de
  `ClosePseudoConsole`. El cierre termina primero el ámbito y después suelta la
  pseudoconsola: el orden de D2 y D5 no es opcional.

Tras la respuesta, ConPTY emite también `ESC [ ? 9001 h` (modo de entrada
win32) y `ESC [ ? 1004 h` (eventos de foco). El código de xterm.js 6 atiende
el modo 1004 y no tiene caso para el 9001, que por tanto ignora; las teclas
viajan como secuencias VT, que ConPTY acepta. Leído, no medido con el emulador
(tareas 2.3 y 2.4).

### 2. `conpty.dll` se busca también en la carpeta actual

`portable-pty` usa la API de ConPTY de `kernel32.dll`, pero antes intenta cargar
una `conpty.dll` «de acompañamiento» con `LoadLibraryW("conpty.dll")`, por
nombre y sin ruta (`shared_library` 0.1.9). El orden de búsqueda por defecto de
Windows incluye la carpeta actual del proceso. Medido:

- con una copia de `version.dll` de System32 renombrada a `conpty.dll` en la
  carpeta actual, `LoadLibraryW("conpty.dll")` la cargó **desde esa carpeta**;
- tras `SetDllDirectoryW("")`, que quita la carpeta actual del orden de
  búsqueda, la misma llamada falló con el error 126 (módulo no encontrado), y
  la pseudoconsola funcionó después con la API de `kernel32.dll`.

La carpeta actual del escritorio puede ser la de un proyecto
(`project_root` devuelve `current_dir()`), y un repositorio clonado puede traer
una `conpty.dll`. Cargarla ejecuta su código dentro del proceso del escritorio
la primera vez que se abre una terminal. **La tarea 2.1 quita la carpeta actual
del orden de búsqueda antes de abrir el primer pseudoterminal.** Las carpetas
del `PATH` siguen en el orden; quien puede escribir en ellas ya ejecuta código
como la persona.

Medido durante la tarea 2.1, con un segundo binario desechable: el ajuste
**no se hereda**. Un proceso hijo lanzado después de `SetDllDirectoryW("")`, con
la misma `conpty.dll` en su carpeta actual, la cargó desde allí. El ajuste
protege al escritorio y no cambia nada para los programas que la persona corre
en su terminal.

### 3. Sin ConPTY, `portable-pty` aborta en vez de fallar

Si `kernel32.dll` no exporta `CreatePseudoConsole`, `portable-pty` hace `expect`
y entra en pánico dentro de su inicialización perezosa. El mínimo que Meltemi
declara (Windows 10 1809) la tiene, así que no se alcanza; aun así, la tarea
2.1 convierte un pánico al abrir en una negativa con su motivo.

### 4. El shell hereda el testigo del escritorio

El shell del prototipo se tituló «Administrator: …» porque la sesión que lo
lanzó estaba elevada. La terminal corre con la identidad y los privilegios del
escritorio, que es lo que dice «corre como la persona»; si alguien lanza
Meltemi elevado, su terminal también lo está.

### 5. Mantenimiento

La última versión de `portable-pty` es de febrero de 2025. El repositorio de
WezTerm sigue activo, pero el crate publica poco, y arrastra `winapi` 0.3 (sin
versiones nuevas, sin aviso de seguridad) y `serial2` (puertos serie, que se
compila aunque no se use). D3 lo llama «mantenido»; es más exacto decir
«estable y poco publicado». La mitigación del design se mantiene: está aislado
en un módulo del escritorio y el daemon no lo enlaza.

### 6. Portapapeles por secuencias de escape

El núcleo de xterm.js 6 registra manejadores OSC para 0, 1, 2, 4, 8, 10, 11, 12,
104, 110, 111 y 112, y **ninguno para 52**, la secuencia con que un programa
escribe en el portapapeles. Esa capacidad vive en un complemento aparte
(`@xterm/addon-clipboard`) que este cambio no añade. La regla de D5 se cumple
por no instalarlo; la tarea 2.5 lo fija con su prueba. Leído en el código del
paquete, no medido.

### 7. Peso

`@xterm/xterm` 6.0.0 trae `lib/xterm.mjs` de 345 KB, ya minificado. Entra en el
paquete de la interfaz cuando la tarea 2.3 lo importe; hasta entonces el
paquete no cambia.

## macOS y Linux: leído, no medido

Del código de `portable-pty` 0.9.0 (`src/unix.rs`, `src/lib.rs`):

- **Abrir**: `openpty(3)` con el tamaño pedido; los dos descriptores con
  `FD_CLOEXEC`. El hijo, antes de `exec`, restablece las señales, se hace líder
  de sesión con `setsid()`, toma el esclavo como terminal de control con
  `TIOCSCTTY` y cierra todo descriptor por encima de 2 (`/dev/fd`), para no
  heredar los que el proceso gráfico tenga abiertos.
- **Tamaño**: `TIOCSWINSZ`, que el núcleo convierte en `SIGWINCH` para el grupo
  en primer plano; `get_size` lee `TIOCGWINSZ`.
- **Leer**: un `EIO` del maestro, que es lo que da el núcleo cuando el esclavo
  se cierra, se trata como fin de archivo.
- **Cerrar**: `kill` del hijo manda `SIGHUP` al shell, espera hasta 200 ms y,
  si sigue vivo, `SIGKILL`. Cerrar el maestro cuelga la terminal: el núcleo
  manda `SIGHUP` al proceso de control (el shell) y al grupo en primer plano, y
  bash y zsh interactivos reenvían `SIGHUP` a sus trabajos antes de salir. Lo
  que se lanzó con `nohup` o se desligó con `disown` sobrevive, como en
  cualquier terminal.
- **`meltemi-process` es inerte allí** (`core/meltemi-process/src/inert.rs`):
  el árbol termina por el cuelgue de la terminal y la señal al shell, no por un
  ámbito del núcleo. Es lo que el crate ya decidió para los agentes, por la
  misma razón.
- **El shell por defecto** sale de `SHELL`. En macOS, una aplicación abierta
  desde el Finder o el Dock la recibe de `launchd` con el shell de la cuenta;
  si faltara, D4 cae a `/bin/sh`.

## Lo que queda para las tareas siguientes

- 2.1 (hecho): quitar la carpeta actual del orden de búsqueda de DLL antes del
  primer pseudoterminal; terminar el ámbito antes de soltar la pseudoconsola; no
  filtrar la respuesta a DSR; probar el nieto en Windows.
- 2.3: escribir contra `@xterm/xterm` 6 y su opción `windowsPty`.
- 2.5: fijar con una prueba que no se instala el complemento de portapapeles.
- 2.6: saber si hay algo corriendo. En Windows, todo lo que el shell lanza cae
  en su *job object*; contar sus procesos es una vía, por medir.
