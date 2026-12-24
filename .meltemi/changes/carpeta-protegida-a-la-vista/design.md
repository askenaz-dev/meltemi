# Design — carpeta-protegida-a-la-vista

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | El encargo dice que lo lee el daemon. La spec viva `cli-contract`, «Diagnóstico local con doctor», dice que `doctor` se compone en el cliente, sin RPC nuevo y sin arrancar un daemon. ¿`doctor` lo lee por su cuenta? | **Sí** (D1). Una sola función, en la biblioteca que comparten daemon y clientes. `doctor` la llama en el cliente; el daemon, para el proyecto y la sesión |
| P2 | ¿Se dice aunque no esté probado que la protección cause el `ENOENT`? | **Sí, como «causa probable»** (D4). La tarea 1.1 lo reproduce antes de escribir código. Si no se reproduce, el cambio vuelve a diseño |
| P3 | ¿Avisar al abrir el proyecto en cada arranque, mientras dure la situación? | **Sí**, una vez por proyecto y arranque. Se calla sola cuando la persona permite el ejecutable o mueve el proyecto |
| P4 | ¿Un gesto que abra Seguridad de Windows en la página del ajuste? | **Sí, solo abrir**, si existe una forma documentada (por medir). Abrir una página no cambia nada |

## D1 — Lo lee una función compartida, del registro y sin lanzar nada

Una función en `meltemi-client`, la biblioteca que ya comparten el daemon, la CLI,
la TUI y el escritorio. Devuelve el estado de la protección, las carpetas
protegidas y las aplicaciones permitidas. En macOS y Linux devuelve «no aplica»,
y ninguna superficie muestra nada.

Lee dos claves de `HKLM`, en este orden:

1. `SOFTWARE\Policies\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access`,
   la de directivas, si existe.
2. `SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access`,
   la del equipo: el valor `EnableControlledFolderAccess` y las subclaves
   `AllowedApplications` y `ProtectedFolders`.

A las carpetas añadidas se suman las que Windows protege por defecto. Según la
documentación de Microsoft son las carpetas conocidas del usuario: Documentos,
Imágenes, Vídeos, Música, Favoritos y Escritorio. **A comprobar en la tarea 1.1**,
como los valores del ajuste: se toma `1` por «bloquea» porque es lo que tenía el
equipo donde Windows bloqueó; `0`, `2` y los demás se miden antes de fiarse.
Esas carpetas se resuelven preguntando al sistema, no componiendo la ruta: pueden
estar redirigidas.

**Lo que no se sabe no se da por bueno.** Si una clave no se puede leer, o el
valor no es uno conocido, el resultado es «sin comprobar», nunca «bien».

**Se lee cada vez.** No se guarda. La persona cambia el ajuste en Windows y la
siguiente consulta lo refleja.

**Dependencias.** Leer el registro pide la característica `Win32_System_Registry`
de `windows-sys`, que ya está fijada en el workspace (`Cargo.toml:125-135`). No
entra ningún crate.

**`doctor` no pasa por el daemon** (P1). Sus hechos locales se reúnen en el
cliente y el informe sale entero aunque nada responda
(`core/meltemi-client/src/doctor.rs:6-15`). La ruta de cada agente sí la toma de
`fleet/list`, que ya pregunta (`doctor.rs:281-336`).

**Alternativa descartada**: `Get-MpPreference`. Lanza PowerShell en cada consulta,
depende de un módulo que puede faltar y tarda. `doctor` exige que cada paso tenga
tope, y el daemon lo consultaría en cada listado de proyectos.

## D2 — Qué cuenta como «protegida» y como «no permitido»

- Un proyecto está en una carpeta protegida cuando la protección bloquea y su raíz
  resuelta, con enlaces y uniones seguidos, queda dentro de una carpeta protegida.
- Un agente no está permitido cuando la ruta de su ejecutable no figura en
  `AllowedApplications`. La ruta es la que la flota ya detecta
  (`proto/meltemi-proto/src/lib.rs:1326-1328`).
- Cuando lo detectado es un lanzador y no el programa —un `.cmd` o un `.ps1`,
  que la flota ya marca (`lib.rs:1329-1332`)—, quien escribe es otro proceso. El
  resultado es «no se puede saber», y se dice así.

**No figurar en la lista no prueba el bloqueo.** Windows deja pasar por su cuenta
las aplicaciones que considera de confianza, y esa decisión no se lee en el
registro. Por eso todo texto dice «puede» o «causa probable». En el video,
`claude.exe` no figuraba y fue bloqueado.

De las listas solo sale lo necesario: la carpeta protegida que contiene al
proyecto y, de cada agente, si está permitido. Las listas enteras no viajan por el
contrato ni entran en el informe de `doctor`, que la persona puede pegar en un
issue.

## D3 — Tres momentos

**En `doctor`.** Una fila nueva, `folder-protection`, solo en Windows. Nunca es
«falla»: la protección activa no es un defecto de Meltemi, y el código de salida
no cambia.

| Lo que hay | Estado |
|---|---|
| La protección no bloquea | bien |
| Bloquea, y todo agente detectado está permitido | bien |
| Bloquea, y algún agente no figura como permitido | aviso |
| Bloquea, y de algún agente no se puede saber | sin comprobar |
| No se pudo leer, o el daemon no dio las rutas de los agentes | sin comprobar |

**Al abrir un proyecto.** `project/list` dice, de cada proyecto en una carpeta
protegida, cuál es esa carpeta y qué agentes detectados no están permitidos o no
se pueden comprobar. Con eso, la superficie avisa al abrirlo (P3). Cómo se muestra
el aviso es de `avisos-que-se-van`. Un proyecto fuera de esas carpetas no lleva el
campo.

**Junto a la escritura que falla.** El daemon ve pasar cada actualización del
agente (`core/meltemid/src/acp.rs:1126-1171`) y conoce la clase y las rutas de
cada llamada por la petición de permiso que decidió con el mismo id
(`acp.rs:1191-1192`). Cuando una llamada de edición, borrado o traslado termina
en fallo, su ruta está en una carpeta protegida y el ejecutable del agente no
está permitido o no se puede saber, el daemon lee el ajuste en ese momento y anota
en el registro un evento `folder_protection_suspected`, con el id de la llamada,
la carpeta y el ejecutable.

El evento queda en el registro: quien lea la conversación mañana, con el ajuste ya
corregido, sigue viendo por qué falló ayer.

**Alternativa descartada**: que cada superficie cruce el fallo con el listado de
proyectos. Cuatro implementaciones, y la CLI que sigue una sesión tendría que
pedir además los proyectos.

## D4 — Qué se dice

Siempre lo mismo, en este orden: qué pasa, por qué es probable, y los dos
remedios. El primero nombra el ejecutable con su ruta entera, que es lo que
Windows pide. El segundo no depende de Windows.

Ningún texto recomienda desactivar la protección.

## D5 — Lo que Meltemi no hace nunca

No escribe esas claves. No ejecuta `Set-MpPreference` ni `Add-MpPreference`. No
pide elevación. No ofrece un botón que permita la aplicación por la persona, ni
aunque ella lo pida desde Meltemi. Sí ofrece copiar la ruta del ejecutable y, si
P4 se aprueba y se puede, abrir la página del ajuste.

## Pantallas

**`meltemi doctor`**, la fila en sus tres estados, en español:

```
!  aviso          Acceso controlado a carpetas de Windows
                  Activo. No figura como permitido: Claude Code
                  (C:\Users\ana\.local\bin\claude.exe)
                  → Sus escrituras pueden fallar en proyectos dentro de Documentos,
                    Escritorio y las demás carpetas protegidas. Permite ese
                    ejecutable en Seguridad de Windows, Protección contra
                    ransomware, o trabaja en una carpeta sin protección. Meltemi
                    no cambia este ajuste.
✓  bien           Acceso controlado a carpetas de Windows
                  No está activo.
○  sin comprobar  Acceso controlado a carpetas de Windows
                  Activo. Claude Code se lanza con claude.cmd: no se puede saber
                  qué programa escribe.
```

El diagnóstico de Ajustes y el de la paleta de la TUI muestran la misma fila. En
el escritorio, la ruta lleva «Copiar la ruta».

**El aviso al abrir el proyecto** (escritorio y TUI):

> **Windows protege la carpeta de Scheduled.** Claude Code no figura entre las
> aplicaciones permitidas, y sus escrituras pueden fallar. · Ver qué hacer

«Ver qué hacer» lleva al diagnóstico, con la fila a la vista. En la CLI,
`meltemi projects` añade bajo el proyecto:

```
  ! in a folder Windows protects (Documents) · Claude Code is not allowed · meltemi doctor
```

**Junto a la escritura que falló**, en la conversación de las cuatro superficies:

> ✕ Write `.claude/agents/planner.md` · falló: ENOENT: no such file or directory, mkdir …
> Causa probable: Windows protege esta carpeta (Documentos) y `claude.exe` no
> figura entre las aplicaciones permitidas. · Ver qué hacer

Cuando no se puede saber, la segunda línea es: «Puede ser Windows: esta carpeta
(Documentos) está protegida.» En el teléfono no hay «Ver qué hacer»: termina en
«Se arregla en el equipo.»

Los rótulos de Seguridad de Windows se copian del sistema en español y en inglés
en la tarea 1.1. Los de arriba son provisionales.

De la barra lateral y de la franja este cambio no necesita nada.

## Lo que no se verificó

- **Que la protección explique por sí sola el `ENOENT`.** Coinciden en el tiempo.
  No se reprodujo.
- **La clave de directivas.** En el equipo del mantenedor no existe. No se sabe
  qué forma tiene ni si se lee sin elevar.
- **Las carpetas protegidas por defecto** y los valores del ajuste distintos de
  `1`. Salen de la documentación de Microsoft, no de una prueba.
- **La forma de una entrada** de `AllowedApplications` y de `ProtectedFolders`.
  Al redactar esto se vio, desde un proceso elevado, que las dos subclaves existen
  y están vacías en ese equipo, igual que dice `Get-MpPreference`. Eso no añade
  nada sobre el caso sin elevar, y sin entradas no se ve cómo se escriben.
- **Qué programa señala Windows** cuando el CLI se instaló como paquete de Node, y
  si bloquea también los comandos que el agente lanza por un shell.
- **Si Windows bloquea a `meltemid.exe` y a `git.exe`** en esas carpetas. De ser
  así, fallarían también las reglas de proyecto y los worktrees. La tarea 1.1 lo
  mira; arreglarlo sería otro cambio.
- Si el ajuste dice algo cuando el antivirus activo no es el de Windows.
- Si existe una forma documentada de abrir la página del ajuste (P4).
- `doctor` describe el equipo donde corre. Con un daemon en otro equipo, la fila
  habla del equipo equivocado; no se diseñó ese caso.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Se culpa a Windows de un fallo que tiene otra causa | «Causa probable»; solo en escrituras dentro de la carpeta protegida; el error del agente sigue a la vista |
| Se calla un bloqueo real porque no se pudo leer | «Sin comprobar» se muestra como tal, nunca como «bien» |
| El aviso cansa a quien decide convivir con ello | Una vez por proyecto y arranque; se calla al permitir el ejecutable |
| Las listas de seguridad de la persona acaban en un issue | Solo salen la carpeta que contiene al proyecto y el estado de cada agente |
| Alguien pide «que Meltemi lo arregle» | D5, y un requisito que lo prohíbe |

## Entregas

1. La medida, la lectura y la fila de `doctor` (grupo 1). Sirve sola.
2. El proyecto, la escritura que falla y las superficies (grupo 2).
