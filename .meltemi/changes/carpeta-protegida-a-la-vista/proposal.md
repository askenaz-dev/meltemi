# carpeta-protegida-a-la-vista

> Vía rápida: los cuatro artefactos de una vez. No cambia lo que se concede ni toca
> credenciales: añade una lectura del sistema y tres sitios donde se dice. Nace de
> `docs/research/replanteo-sesiones-y-flota-2026-12-18.md` (1.6, tabla de la
> sección 4 y sección 7), que la dejó «por verificar». Esa condición quedó resuelta
> el 2026-12-19. Roza `conversacion-que-continua`, dueña de la causa real del
> fallo de una sesión: aquí solo se explica el fallo de una escritura.

## Why

En el video del 18 de diciembre, el agente intenta crear tres archivos y los tres
fallan con `ENOENT … mkdir`. En el mismo momento, Windows muestra «Controlled
folder access blocked claude.exe». El proyecto estaba en Documentos.

Meltemi mostró el error del agente y nada más. `ENOENT` dice que una carpeta no
existe. No dice que Windows impidió crearla. Quien lo lee busca un fallo en el
agente o en Meltemi, y el remedio está en un ajuste de seguridad de Windows.

El análisis propuso avisarlo y lo dejó pendiente de una duda: si ese ajuste se
puede leer sin ser administrador. **Se puede.** El 19 de diciembre, en el equipo
del mantenedor y desde un proceso sin elevar, se leyó el valor
`EnableControlledFolderAccess` de la clave
`HKLM\SOFTWARE\Microsoft\Windows Defender\Windows Defender Exploit Guard\Controlled Folder Access`,
y `Get-MpPreference` devolvió el estado, las aplicaciones permitidas y las
carpetas protegidas añadidas.

Lo que sigue sin probarse es que la protección explique por sí sola el `ENOENT`.
La coincidencia en el tiempo es clara; la causa no se reprodujo. Por eso la
primera tarea es reproducirlo, y por eso el texto dice «causa probable».

## What Changes

- **Se lee el ajuste, del registro de Windows y sin lanzar nada.** Lo lee una
  función compartida por el daemon y los clientes. En macOS y Linux la
  comprobación no existe y no se muestra nada.
- **`meltemi doctor` lo dice en una fila**: si la protección está activa, qué
  agentes detectados no están entre las aplicaciones permitidas, y qué hacer.
- **El listado de proyectos dice cuál está en una carpeta protegida**, y las
  superficies avisan al abrirlo cuando hay un agente que no está permitido.
- **Junto a una escritura que falla en esa carpeta, se dice la causa probable.**
  Lo anota el daemon en el registro de la sesión, así que lo dicen las cuatro
  superficies.
- **Dos remedios, siempre los mismos**: permitir el ejecutable del CLI en
  Seguridad de Windows, o mover el proyecto a una carpeta sin protección.
- **Meltemi no cambia la protección ni se añade a la lista de permitidos.** Nunca,
  ni con un botón. Es un ajuste de seguridad del sistema y lo hace la persona.
  Tampoco recomienda desactivarla.

## Capabilities

### New Capabilities

Ninguna.

### Modified Capabilities

- `cli-contract`: una fila más en `doctor`.
- `project-registry`: el listado dice si la carpeta del proyecto está protegida.
- `acp-session`: el registro anota la causa probable junto a la escritura que
  falló.
- `gui-shell`, `tui-shell`, `mobile-companion`: dónde y con qué palabras se dice.

## Impact

- `core/meltemi-client/src/` (la lectura y `doctor.rs`),
  `core/meltemid/src/{projects,acp}.rs`, `proto/`, `tui/`, `desktop/ui/`
  (escritorio y Android), `docs/`.
- Una característica más de una dependencia ya fijada: `Win32_System_Registry`
  de `windows-sys`. Ningún crate nuevo (§10).
- Sin red y sin procesos nuevos. La constitución no cambia.
- Dos entregas: la fila de `doctor`, y lo demás.

## Fuera de alcance

- **Cambiar el ajuste desde Meltemi**, o pedir elevación para hacerlo. Es la
  frontera del cambio, no un pendiente.
- **Afirmar el bloqueo en vez de suponerlo.** Windows anota cada bloqueo en su
  registro de eventos. Leerlo permitiría decir «Windows bloqueó» en lugar de
  «causa probable». No se sabe si se puede leer sin elevar. Queda como propuesta
  futura, `bloqueo-comprobado`.
- **Otros antivirus** y otras protecciones contra ransomware. Solo se lee la de
  Windows.
- **Los comandos que el agente ejecuta.** Un comando que falla al escribir no
  recibe la explicación: Meltemi no sabe qué escribe un comando.
- **La causa de que una sesión no arranque** es de `conversacion-que-continua`.
