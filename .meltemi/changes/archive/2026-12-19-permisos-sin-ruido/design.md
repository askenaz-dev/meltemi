# Design — permisos-sin-ruido

Maqueta: `docs/ux/mockups/permisos-sin-ruido.html`.

## Decisiones del mantenedor

Guillmar Ortiz aprobó el diseño el 19 de diciembre de 2026, con las cuatro
recomendaciones. Son las que asumen las specs.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Una regla tuya vale también en Semi y Autónomo? | **Sí** (D3). Sin esto, «permitir siempre» deja de funcionar al subir la autonomía |
| P2 | ¿Leer y buscar dentro del proyecto deja de preguntar? | **Sí**, salvo en manual y salvo archivos de secretos (D4) |
| P3 | ¿«Siempre en esta sesión» con un gesto y «en el proyecto» con confirmación? | **Sí** (D5) |
| P4 | ¿La autonomía se puede cambiar con la sesión abierta? | **Sí**. Deroga el D8 de `modos-de-autonomia` (D7) |

## D1 — La pregunta doble se corrige en el adaptador

El gancho y la herramienta de permisos del CLI llegan al adaptador por el mismo
canal privado. Hoy el adaptador no distingue quién pregunta. La petición gana su
origen, y el adaptador recuerda, durante el turno, lo que el gancho concedió:
el id de la llamada, la herramienta, los argumentos y la respuesta.

Cuando la herramienta de permisos pregunta por la misma llamada, contesta con esa
respuesta y la olvida. Las condiciones son estrictas: mismo id, misma herramienta
y los mismos argumentos. Si falta el id o algo difiere, pregunta.

No se pierde la protección del CLI: la persona ya vio esa llamada exacta y la
decidió. Y no se debilita la compuerta, porque el gancho sigue corriendo siempre.

**Alternativa descartada**: que el gancho no conteste y solo pregunte la
herramienta. En los modos permisivos del CLI esa herramienta no se consulta, y
habría llamadas sin decisión.

**Las preguntas del agente.** `AskUserQuestion` tiene el mismo defecto y otro
peor: el gancho traduce la respuesta de la persona a un «permitido» a secas y la
pierde. La documentación pide devolver los argumentos con la respuesta. El gancho
los devolverá, con `answers` como la documentación lo describe. Se comprueba con
el CLI real, porque el simulado lo escribimos nosotros.

## D2 — Cerrar los huecos va primero

Entrega 1, antes de tocar ninguna superficie.

**Contención real.** Una ruta está dentro del árbol cuando su forma resuelta
(`..`, enlaces simbólicos y uniones) lo está. Para un archivo que aún no existe
se resuelve su carpeta existente más cercana. Si no se puede resolver, no está
dentro.

**Lo desconocido pregunta.** Un modo concede por lista, no por descarte: lectura,
búsqueda y edición contenidas; y en autónomo, además, borrar y mover contenidos
cuando la sesión tiene punto de restauración. Una herramienta sin clase conocida
pregunta siempre.

**Rutas que gobiernan.** Son archivos del proyecto cuyo contenido se ejecuta
después o cambia lo que el agente puede hacer:

- carpetas `.git`, `.claude`, `.codex`, `.cursor`, `.gemini`, `.vscode`, `.idea`,
  `.husky`, `.cargo`, `.devcontainer`;
- archivos `.mcp.json`, `.npmrc`, `.envrc`, `.gitmodules`,
  `.pre-commit-config.yaml` y `lefthook.yml`;
- en `.meltemi/`: `permissions.toml`, `config.toml`, `constitution.md` y
  `harness/`.

Ningún modo las concede, y una regla amplia tampoco: hace falta una regla cuyo
prefijo de ruta llegue hasta dentro de ellas. `permissions.toml` y `config.toml`
de Meltemi no los concede ninguna regla. Los artefactos del método
(`changes/`, `specs/`) son trabajo normal y no están en la lista.

La comparación usa la ruta **relativa al árbol**. Un worktree puede vivir bajo
`.claude/worktrees/`, y ahí todo el proyecto parecería protegido.

**Un prefijo termina donde termina una palabra.** Hoy la regla `npm run test`
alcanza `npm run test-deploy`, y `/repo/src/a` alcanza `/repo/src/abc.rs`. Una
regla `allow` casará solo si lo que sigue empieza en un límite: un espacio en un
comando, un separador en una ruta. Un `deny` conserva su alcance. Alguna regla
`allow` escrita a mano dejará de casar y volverá a preguntar, que es el lado
seguro.

**Una carpeta es todo lo que contiene.** Editar `tmp/permissions.toml` y mover
`tmp` a `.meltemi` es escribir las reglas en dos pasos. Para lo que no es lectura
se mira qué hay dentro de una carpeta, hasta 5.000 entradas; más allá, pregunta.

**Dos nombres.** Una ruta se juzga por el nombre que se pidió y por el que resulta
de seguir los enlaces. Queda un límite: un enlace anidado cuyo destino se nombra
directamente, sin pasar por él, no se reconoce. En la raíz sí.

**Ubicar no contacta a nadie.** Resolver `\\equipo\recurso` en Windows inicia
sesión en ese equipo antes de que la persona decida. Una ruta de red ajena al
proyecto no se ubica y pregunta. Vale también para el prefijo de una regla, que
puede venir en un repositorio clonado.

**Cuenta lo que la petición trae.** Una edición con un comando es un comando. Un
`diff` sobre otro archivo cuenta como ese archivo. Un paréntesis encadena:
PowerShell ejecuta `(…)` dentro de un argumento.

**Límite declarado.** Un comando puede escribir en esas rutas. Meltemi no
interpreta el shell: por eso el comando pregunta o necesita su propia regla.

## D3 — El orden en que se decide

Una función, un solo sitio, en este orden:

1. Las reglas escritas resuelven en `deny`, con la precedencia de siempre: se deniega.
2. Archivo de reglas o de configuración de Meltemi: pregunta.
3. Manual: pregunta.
4. `allow` de sesión, de proyecto o global, con D2: concede.
5. Lo que el modo concede por lista (D2).
6. Lectura o búsqueda contenida (D4).
7. Pregunta.

| Petición | Manual | Tus reglas | Edita solo | Autónomo |
|---|---|---|---|---|
| Leer o buscar en el proyecto | pregunta | **pasa** | pasa | pasa |
| Editar en el proyecto | pregunta | pregunta | pasa | pasa |
| Borrar o mover en el proyecto, con punto de restauración | pregunta | pregunta | pregunta | pasa |
| Comando, red o MCP **con** regla tuya | pregunta | pasa | **pasa** | **pasa** |
| Comando, red o MCP sin regla | pregunta | pregunta | pregunta | pregunta |
| Fuera del proyecto, sin regla | pregunta | pregunta | pregunta | **pregunta** |
| Rutas que gobiernan, sin regla que las nombre | pregunta | pregunta | **pregunta** | **pregunta** |

En negrita, lo que cambia.

**Por qué la regla pasa en los modos.** §3 pide aprobación explícita para lo
irreversible. Una regla que la persona confirmó, con el comando a la vista, es una
aprobación explícita de ese comando. El requisito vigente la descartaba; se
enmienda con esta razón escrita.

**Qué no promete.** «Autónomo» seguirá preguntando por cada comando nuevo. La
diferencia grande no la hace el modo, sino las reglas de sesión: el primer
`npm test` pregunta y los demás no. Quien quiera cero preguntas necesita
`modo-sin-preguntas` y su enmienda.

**Un `deny` escrito no se pisa.** Una regla de sesión amplia (`git`) no concede lo
que el proyecto deniega (`git push`).

Los flujos con postura fija —explorar y la autoría del método— no reciben reglas
vivas ni modo.

## D4 — Leer dentro del proyecto no pregunta

Leer no tiene efecto externo, y el CLI ya lo permite por su cuenta dentro del
directorio de trabajo. Cada lectura preguntada gasta la atención que hace falta
para el comando que sí importa.

Excepciones que preguntan: modo manual, fuera del árbol, y archivos que suelen
guardar secretos (`.env` y `.env.*`, `.npmrc`, `.netrc`, `.pypirc`, `*.pem`, `*.key`,
`id_rsa*`, `id_ed25519*`, `id_ecdsa*`). Una búsqueda por el árbol puede pasar por
ellos: la excepción es para quien los nombra.
`[permissions] project-reads = "ask"` restaura lo anterior. Basta con que lo pida uno
de los dos archivos, el del usuario o el del proyecto.

`Glob` y `Grep` sin ruta buscan en el directorio de trabajo, y el adaptador lo
dirá así. `PowerShell` pasará a ser un comando y no «otra operación».

## D5 — Permitir siempre

**Una sola fábrica de reglas, en el daemon.** `regla-precisa-en-la-bandeja`
proponía una por lenguaje con una prueba de paridad. El daemon conoce la raíz, el
worktree y los hechos de la petición, así que la oferta viaja hecha en cada
entrada de la cola y cuatro superficies la muestran. La del CLI se retira.

| Petición | Oferta para la sesión | Oferta para el proyecto |
|---|---|---|
| Comando | ese comando | ese comando |
| Comando de la lista, ampliable | sus dos primeras palabras, si la persona lo elige | igual |
| Editar un archivo | su carpeta | ese archivo; su carpeta si la persona lo elige |
| Sin comando ni ruta, o pregunta del agente | ninguna, con su razón | ninguna |
| Cualquier ruta dentro de `.meltemi/` | ninguna | ninguna |
| En un worktree de tarea | igual | ninguna: se perdería con él |

La carpeta del proyecto entera nunca se ofrece: para eso está «Edita solo».

**Un comando es ese comando.** La regla que se ofrece primero lleva `exact`: no
admite una palabra más. Sin eso, permitir `rm build` permitiría `rm build /home`.
El campo estrecha `command-prefix` en vez de sustituirlo, para que una versión
anterior que comparta el archivo lea una regla sobre ese comando, y no una sin
condiciones.

Ampliar a dos palabras se ofrece por lista: `cargo`, `git`, `npm`, `pnpm`, `yarn`,
`go`, `dotnet` y `ruff`, cada uno con los verbos que dicen lo que hacen, y
`npm run <guion>`. La lista vive en `offers.rs`. De cualquier otro programa no se
sabe si su segunda palabra ejecuta lo que se le pase, borra o alcanza otro equipo.
Tampoco se ofrece si el comando encadena, redirige o sustituye. Un comando que
invoca a `meltemi`, o que tiene varias líneas o más de 300 caracteres, no recibe
oferta. Tampoco una sesión en manual: ahí ninguna regla concede, y ofrecerla sería
mentir. Ni una herramienta sin clase (`other`, que es toda herramienta MCP): la
regla no distingue una de otra.

La raíz de una carpeta que gobierna (`.claude/`) no se ofrece como carpeta, porque
contiene la configuración que ejecuta comandos; `.claude/agents/` sí. De `.git/`
solo se ofrece el archivo.

**Sesión con un gesto, proyecto con dos.** La regla de sesión vive en la memoria
del daemon y muere con la sesión; el botón ya dice qué permite. La del proyecto
escribe un archivo del repositorio, que comparte el equipo, y por eso muestra el
archivo y pide confirmar.

**Rige de inmediato.** La regla entra en las sesiones vivas a las que alcanza, y
las peticiones en espera que casan se resuelven con ella. Entra la regla
decidida; el archivo no se vuelve a leer a mitad de sesión, porque un agente pudo
haberlo editado.

**Las memorias del agente.** Codex ofrece «permitir durante la sesión», que lo
hace dejar de preguntar. Meltemi no vería nada de lo que siga. Esa opción se
conserva dentro de «Siempre…», con su consecuencia escrita.

`suggestedRule` se conserva en el contrato y pasa a ser la oferta de sesión.

## D6 — Todo rastro

- Evento `permission_rule_added`: la regla, su ámbito, el archivo si lo hay y la
  petición que la originó. Evento `permission_rule_removed` al retirarla.
- `permission/decide` dice si la regla se guardó. Si no se pudo escribir, la
  petición se decide igual y la superficie lo dice.
- `permission/rules` lista lo que rige una sesión, y `permission/forget` retira
  una regla de sesión. Las de archivo se editan en su archivo, que se nombra.

## D7 — La autonomía en la sesión abierta

`modos-de-autonomia` D8 la fijó al arrancar para que el registro no tuviera que
explicar cuál regía en cada turno. El registro ya anota el modo en cada decisión,
así que falta un evento: `autonomy_changed`, con el anterior, el nuevo y el
cliente.

Verbo nuevo `session/set-autonomy`. Rige desde la siguiente petición. Al subir,
las peticiones en espera que el modo concede se resuelven con su procedencia: la
persona acaba de decirlo. Al bajar, lo concedido no se deshace.

El modo sigue siendo de la sesión y no se recuerda entre sesiones. Continuar una
conversación sí lo conservará: hoy se pierde, y una sesión en manual se reanuda
menos estricta de lo que era.

Los nombres en pantalla dicen lo que hacen: «Pregunta todo», «Según tus reglas»,
«Edita solo» y «Autónomo». El contrato conserva `manual`, `semi` y `autonomous`.

**El ofrecimiento.** Cuando la persona concede tres peticiones que un modo habría
concedido, el daemon lo dice en la siguiente y la superficie ofrece pasar a él,
en una línea. Se descarta una vez por sesión. Nunca cambia solo.

Un trabajador delegado conserva su modo manual.

## D8 — Ver lo que se aprueba

La petición de escritura viaja hoy como un texto JSON. El adaptador la enviará
como el `diff` de ACP, que es el formato estándar para esto, y la cola llevará un
extracto acotado a 40 líneas y 4 KB, con cuántas faltan. Sin el extracto, quien
aprueba desde el teléfono lo hace a ciegas.

Una ruta que gobierna lleva una línea que lo dice: «Este archivo cambia lo que el
agente puede hacer».

## D9 — Un solo lugar para decidir

En la conversación, la llamada queda en su fila con «espera tu decisión», y la
pregunta vive en el compositor. Desaparece la tarjeta intermedia que solo enviaba
al compositor; se conserva cuando la llamada no está a la vista. La bandeja sigue
para quien lleva varias sesiones, y ofrece lo mismo.

El orden es fijo: **1** una vez, **2** esta sesión, **3** siempre…, **4**
rechazar, y al final la salida de texto. Una petición que llega no toma el foco; la
flecha arriba, desde el campo vacío, lleva a ella, y allí los números responden.
Solo allí: fuera de la pregunta los números cambian de vista, y una tecla pensada
para navegar no puede permitir un comando. Lo pulsado en el primer medio segundo no
decide, como ya hace el CLI.

«Siempre…» cambia las opciones en el mismo hueco, por un gesto de la persona.
Nada se mueve por la llegada de otra petición.

## La revisión independiente

Antes de cerrar, otra sesión atacó el motor sin ver este razonamiento. Encontró once
fallos, diez comprobados ejecutándolos, y al corregirlos apareció el de `exact`. Seis
ya estaban publicados. Todos tienen prueba, y las decisiones que cambiaron están en
D2, D4 y D5. Lo que se miró y resultó correcto: `..`, mayúsculas, puntos finales,
flujos alternos sobre archivos existentes, uniones que salen del árbol, la respuesta
única del adaptador, la decisión doble y las reglas de otra sesión.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| El adaptador contesta por la persona algo que no vio | Mismo id, herramienta y argumentos; un solo uso; pruebas de cada diferencia |
| Una regla de sesión demasiado amplia | El botón la nombra; sin oferta para intérpretes; se retira desde el compositor |
| Reglas `allow` escritas a mano dejan de casar | Vuelven a preguntar; se dice en las notas |
| La lista de rutas queda corta | Vive en un sitio, con prueba; se amplía sin cambiar el contrato |
| La respuesta a `AskUserQuestion` cambia con el CLI | Prueba con el CLI real y la conformidad de versión vigente |

## Entregas

1. Huecos y límites (D2). 2. Una pregunta por llamada (D1). 3. Reglas vivas
(D3, D5, D6). 4. Autonomía y lecturas (D4, D7). 5. Superficies (D8, D9).
6. Documentación y prueba con una sesión real.
