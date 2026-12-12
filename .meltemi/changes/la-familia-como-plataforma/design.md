# Design — la-familia-como-plataforma

## Context

Inventario del 2026-12-11, leído en los tres repositorios (`C:\meltemi\ide` @
55a313e, `C:\meltemi\forge`, `C:\meltemi\diagrams`). Nada se ejecutó.

| Pieza | Qué es | Qué publica | Qué sabe de las otras |
| --- | --- | --- | --- |
| **Meltemi Diagrams** | Diseño como código: un `.meltemi` que se escribe, se ajusta en un lienzo y se revisa en git | CLI `mdg`, extensión de VS Code, app alojada, servidor MCP (alojado y local por carpeta), skill para agentes, bibliotecas de visor y lienzo | Nada del IDE ni de Forge; comparte la identidad de la familia |
| **Meltemi Forge** | Gestor de perfiles para harnesses: skills, reglas, hooks y agentes de un equipo, versionados y con huella | CLI `meltemi-forge` (rueda de Python), panel local de solo lectura, el paquete de Windows que trae el IDE y el runtime de Diagrams | Llama a `mdg`; prueba contra `meltemid`; no llama al IDE |
| **Meltemi IDE** | La sesión gobernada: proxy de permisos, registro apend-only, punto de restauración, método spec-first | Daemon, CLI y TUI, escritorio, compañero Android | Llama a `meltemi-forge`; a `mdg` solo desde el actualizador |

Cómo se conectan hoy, pieza por pieza:

| Conexión | Estado |
| --- | --- |
| IDE → Forge, en el daemon | `forge/profiles`, `forge/session`, `forge/capture` y `forge/drawing`; `session/start` acepta perfil, instalación y dibujo de entrada. **Sin JSON Schema** para los cuatro métodos |
| IDE → Forge, agentes | Solo Claude Code, por el adaptador propio. Cualquier otro agente se rehúsa si se pide perfil |
| IDE → Forge, superficies | Escritorio: chip de perfil en el compositor libre y panel de la sesión. CLI: JSON crudo, sin bandera para el dibujo de entrada. TUI: reservado. Compañero: nada |
| IDE → Forge, registro | Un marcador junto al log y los datos en la base de Forge. El perfil **no es un evento** del registro del IDE. Leer una sesión sin marcador puede escribir en Forge |
| IDE → Diagrams | Solo a través de un perfil de Forge, que añade el servidor MCP a la sesión. Sin perfil no hay Diagrams. La instantánea de un dibujo se ve como imagen; un `.meltemi` del proyecto no se abre |
| Forge → Diagrams | `mdg mcp --folder` local y sin cuenta, o el servicio alojado con cuenta. Congela el dibujo de entrada y captura el de salida con su hash |
| La change del IDE | `perfiles-forge-por-sesion`: 8 de 8 tareas, sin verificar, sin archivar, sin fila en el plan; su spec `forge-sessions` no está en la verdad viva |
| El harness | El IDE proyecta reglas en cuatro ámbitos; Forge entrega los cuatro pilares como plugin por sesión. Nadie dice cuál manda |

Cuatro hechos condicionan el diseño:

1. **El daemon no tiene red** (§3). Todo lo que pide cuenta —el servicio
   alojado de Diagrams, sus versiones privadas— lo hacen `mdg` y Forge con la
   sesión del usuario, nunca el daemon.
2. **El visor y el lienzo de Diagrams pesan unos 21 MB** (5,8 de JavaScript,
   13 de iconos, 2,4 de WASM). El instalador del escritorio pesa 4,9 MB y
   tiene presupuesto de huella.
3. **El perfil de Forge es hoy un plugin de Claude Code.** El lema dice
   muchas velas (§5).
4. **El compañero reutiliza el frontend del escritorio** y está limitado a
   cuatro verbos.

## Goals / Non-Goals

**Goals**: que el bucle de la familia —diseñar, equipar, trabajar gobernado,
volver al resultado— se pueda recorrer entero desde cualquier superficie del
IDE; que cada sesión diga con qué diseño empezó, con qué perfil corrió y qué
dejó; que haya un solo dueño por pilar del harness; que el contrato entre las
piezas esté escrito y versionado.

**Non-Goals**: que el IDE dependa de Forge o de Diagrams para funcionar;
editar diagramas dentro del IDE; cuentas o red en el daemon; un marketplace;
reescribir Forge o Diagrams desde aquí.

## Decisions

### D1 — El bucle y los papeles

| Paso | Pieza dueña | Lo que el IDE hace |
| --- | --- | --- |
| Diseñar | Diagrams: la fuente y su dibujo | lo muestra, lo liga a la change y a la sesión, lo abre en Diagrams para editar |
| Equipar | Forge: el perfil verificado y su vínculo con la sesión | lo deja elegir, lo aplica al lanzar, lo registra |
| Trabajar gobernado | IDE: el ciclo de la sesión, el harness en marcha, los permisos | lo de siempre |
| Volver al resultado | los tres | desde la sesión, el perfil y las revisiones del dibujo; desde el dibujo, las sesiones que lo tocaron |

Los papeles son los que Forge ya escribió en su hoja de ruta; este paraguas
los adopta en vez de inventar otros.

### D2 — Cada pieza sirve sola; la integración se anuncia por capacidad

El IDE sin Forge y sin Diagrams es el de hoy. Cada integración se ofrece solo
cuando la pieza está instalada y cumple el piso de versión, y cuando no, la
superficie lo dice con su remedio en lugar de esconder el control. El daemon
encuentra `meltemi-forge` y `mdg` por variable de entorno o por `PATH`, o
dentro del paquete de Forge, y **nunca descarga nada**.

*Por qué*: §5 (agnosticismo) y la regla del proyecto de que un destino no
disponible se explica.

### D3 — Un solo dueño por pilar del harness

- **Forge** es el dueño de los cuatro pilares cuando viajan como **perfil**:
  la selección versionada, con su huella, aplicada a una sesión.
- **El harness del IDE** se queda con lo que ya tiene y es suyo: las reglas
  de usuario y de proyecto, en sus cuatro ámbitos, proyectadas al bloque
  gestionado.
- `harness-skills`, `harness-hooks` y `harness-subagentes`, nombradas sin
  abrir, **se retiran**: lo que iban a hacer lo hace un perfil.
- Las reglas del harness y las del perfil **se suman**; ninguna reescribe a
  la otra. La vista efectiva del harness dice de dónde vino cada pieza,
  incluido el perfil. Qué prevalece cuando dos reglas se contradicen lo fija
  `un-solo-dueno-del-harness`, con la dirección que ya rige: lo específico
  pisa lo general.

*Alternativa descartada por el propietario*: que el IDE proyecte los cuatro
pilares y Forge solo distribuya.

*Por qué*: dos formas de darle skills a un agente es una pregunta sin
respuesta cada vez que algo no carga. Forge ya tiene resolución, huella y
vínculo con la sesión.

### D4 — Diagrams en el IDE: ver y revisar, con el `mdg` instalado

- El IDE **no embebe** ni el visor ni el lienzo. Para dibujar llama al `mdg`
  del usuario y muestra el SVG que este produce, como ya hace con la
  instantánea de una sesión.
- Lo llama **el daemon**, no el cliente: así el dibujo llega también por
  túnel y al teléfono, y la lectura queda acotada a las raíces registradas.
- Por defecto, modo carpeta: local, sin cuenta, sin red.
- **Editar se hace en Diagrams**, a un gesto: la plantilla de apertura de
  `abrir-con-lo-tuyo` lleva al editor de Diagrams que el usuario tenga.
- En Revisión, un `.meltemi` que cambia se compara **como diagrama**: el antes
  y el después dibujados y la lista de cambios por identificador, que `mdg`
  ya sabe producir.

*Alternativa descartada por el propietario*: embeber el lienzo.

### D5 — El contrato se escribe y se versiona

- Los cuatro métodos `forge/*` ganan su JSON Schema en `proto/`, como todo el
  contrato. Lo que el daemon devuelve de Forge deja de ser un valor opaco.
- El IDE fija un **piso de versión** para `meltemi-forge` y para `mdg`, lo
  comprueba y rehúsa con remedio. `meltemi doctor` gana sus dos filas.
- Forge y Diagrams publican la forma de su salida JSON con un número de
  versión (bloques 10 y 11 de las tareas).

### D6 — El bucle queda en el registro del IDE

Hoy el vínculo entre una sesión y su perfil vive en la base de Forge y en un
marcador. El registro apend-only del IDE gana los eventos: perfil vinculado
(nombre, versión, huella), dibujo de entrada congelado, dibujo de salida
capturado. Sin contenido del dibujo: su referencia y su hash.

Y una lectura no escribe: consultar una sesión antigua no registra nada en
Forge sin que alguien lo pida.

*Por qué*: §8. El registro del IDE es lo que se audita y lo que se exporta;
el recibo de la sesión (`turno-que-se-resume`) sale de ahí.

### D7 — Paridad (§4)

| Capacidad del daemon | Escritorio | TUI | CLI | Compañero |
| --- | --- | --- | --- | --- |
| Listar y elegir perfil | hoy: sí, solo sesión libre → todo verbo | hoy: no → sí | hoy: bandera → igual | no elige (no abre sesiones) |
| Ver el perfil de una sesión | hoy: sí | hoy: no → sí | hoy: JSON crudo → legible | solo lectura |
| Dibujo de entrada | hoy: dos campos de texto → selector | no → sí | sin bandera → bandera | — |
| Ver un dibujo | hoy: instantánea → cualquier `.meltemi` | referencia, validación y abrir con lo del usuario | exportar a un archivo | imagen, solo lectura |
| Comparar un diagrama | no → sí | lista de cambios | lista de cambios | imagen, en Revisar |
| Capturar el resultado | hoy: a mano → al terminar | — | hoy: sí | — |

### D8 — El compañero, dentro de sus cuatro verbos

En el teléfono el perfil y el dibujo de una sesión se **leen**: es monitorear
y revisar. No se elige perfil, porque el compañero no abre sesiones, y no se
captura. No hay enmienda de `mobile-companion`.

### D9 — La enmienda fundacional

Texto que se añade a `.meltemi/rumbo/product.md`, tras «Qué es Meltemi»:

> **La familia**: Meltemi es tres productos que sirven solos y cierran un
> bucle juntos. **Meltemi Diagrams** es el diseño como código; **Meltemi
> Forge** es el perfil versionado con que un equipo equipa a sus agentes; el
> **IDE** es la sesión gobernada. Diseñar, equipar, trabajar gobernado y
> volver al resultado: cada sesión puede decir con qué diseño empezó, con qué
> perfil corrió y qué dejó. El IDE nunca exige a los otros dos: sin ellos
> sigue completo, y lo que se integra se anuncia por capacidad.

`meltemi.md` pasa a v1.6 con una subsección «La familia» al final de la
sección 3, con el mismo contenido y los papeles de D1.

La enmienda queda **aplicada y marcada pendiente**, como las anteriores. La
firma del mantenedor fundador es **gate de archivo** de este paraguas. No
toca la constitución ni la lista «Qué NO es».

### D10 — El orden

La tanda de la familia va **segunda** en el orden de
`segunda-lectura-de-orca`; sus tandas 2 a 5 pasan a ser 3 a 6 sin cambiar por
dentro, salvo `diff-que-se-deja-leer`, que se adelanta porque
`revisar-el-diagrama` la necesita.

| Orden | Change | Vía | Por qué aquí | Depende de |
| --- | --- | --- | --- | --- |
| F1 | `forge-con-contrato` | completa | cierra lo ya construido: schemas, eventos en el registro, verificar y archivar `perfiles-forge-por-sesion` | — |
| F2 | `un-solo-dueno-del-harness` | rápida | la postura de D3, antes de que nadie construya sobre el solape | F1 |
| F3 | `forge-en-las-tres-superficies` | completa | la paridad que §4 exige: TUI, CLI legible, compañero | F1 |
| F4 | `diagramas-a-la-vista` | completa | un `.meltemi` se ve en el IDE, y Diagrams se alcanza sin perfil | — |
| F5 | `diff-que-se-deja-leer` (de la segunda lectura) | rápida | los mandos de lectura del diff | — |
| F6 | `revisar-el-diagrama` | completa | el antes y el después de un diagrama en Revisión | F4, F5 |
| F7 | `perfil-en-todo-el-metodo` | completa | el perfil y el dibujo de entrada en proponer, planificar, implementar, despachar y en cada calle | F1, F3 |
| F8 | `del-diseno-al-resultado` | completa | captura al terminar y la ida y vuelta entre sesión, change y diagrama | F4, F7 |
| F9 | `forge-para-mas-agentes` | completa | Codex y OpenCode, cuando Forge entregue sus perfiles | F1; Forge |

Lo que la familia le da a las changes de la segunda lectura, como dato para
su design y sin cambiarles el alcance:

| Change | Lo que debe contemplar |
| --- | --- |
| `turno-que-se-resume` | el recibo de la sesión dice el perfil y las revisiones del dibujo |
| `bifurcar-y-traspasar` | al traspasar a otro agente, el perfil se vuelve a preparar para él o se dice que no se puede |
| `calle-lista-para-trabajar` | una calle nueva recibe la instalación de Forge del proyecto |
| `delegacion-gobernada` | cada trabajador corre con un perfil, heredado o elegido |
| `companero-que-avisa-bien` | el perfil y el dibujo, de solo lectura |
| `orientarse-en-el-transcript` | saltar a la vista previa de un diagrama dentro de la conversación |

Paralelizable: F4 no depende de F1 a F3.

### D11 — Lo que Forge y Diagrams tienen que ofrecer

Se nombra aquí; cada repositorio abre y aprueba su change.

- **Forge**: la forma de su salida JSON con número de versión; una lectura de
  sesión que no escriba; perfiles para Codex y para OpenCode con la prueba de
  aislamiento por sesión; preparar un perfil para un worktree; avisar cuándo
  el agente dejó una revisión lista para capturar.
- **Diagrams**: la forma de la salida JSON de `mdg export`, `mdg validate` y
  `mdg review` con número de versión, y su piso; un dibujo que no necesite un
  navegador instalado (el SVG ya no lo necesita; PNG y PDF sí, y el IDE no los
  pide).

### D12 — Dependencias (§10)

Ninguna. `meltemi-forge` y `mdg` son herramientas que el usuario instaló o
que viajan en el paquete de Forge; el IDE las ejecuta, no las enlaza ni las
descarga.

## Risks / Trade-offs

- **[Acoplamiento]** El IDE empieza a parecer el cliente de dos productos. →
  D2: completo sin ellos, y cada control se anuncia por capacidad.
- **[Solo Claude]** La plataforma queda atada a un proveedor. → F9 está en el
  orden; mientras tanto el selector dice para qué agentes hay perfil.
- **[Dos procesos externos en el camino de una sesión]** `meltemi-forge` y
  `mdg` pueden tardar o fallar. → Tiempos acotados, error con remedio, y la
  sesión sin perfil sigue disponible.
- **[Contenido privado]** Un dibujo de una cuenta privada no debe quedar en
  el registro. → D6: referencia y hash, nunca el contenido.
- **[Plan aún más largo]** Ocho changes sobre cincuenta y cuatro abiertas. →
  Solo propuestas; F1 y F2 son cortas y ordenan lo demás.

## Migration Plan

`un-solo-dueno-del-harness` retira del plan tres nombres que nunca se
abrieron: no hay datos que migrar. `forge-con-contrato` añade eventos al
registro; las sesiones anteriores conservan su marcador y se leen como hoy.

## Open Questions

- ¿Qué prevalece cuando una regla del harness del IDE y una del perfil se
  contradicen? Lo fija F2.
- ¿Puede Codex demostrar aislamiento por sesión para un perfil? Lo responde
  Forge; F9 espera a eso.
- ¿`mdg review` alcanza para comparar contra el punto de partida de una
  calle, o hace falta pedirle una base distinta de una revisión de git? Lo
  mide F6.
- ¿La instalación de Forge de un proyecto sirve tal cual en un worktree, o
  hay que prepararla por calle? Lo mide F7, con `calle-lista-para-trabajar`.
