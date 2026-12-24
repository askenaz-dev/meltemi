# Design — entrar-desde-la-flota

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

La P1 pide una firma. Se aplica con sus cuatro límites y queda marcada como
pendiente de la firma expresa del mantenedor, que es gate de archivo de esta change,
como las enmiendas anteriores del repositorio.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Firmas la enmienda de «El login compuesto, jamás ejecutado» (spec `fleet-catalog`; `vincular-suscripciones`, D4 y D5)? | **Sí**, con cuatro límites: lo pide una persona, corre el CLI oficial en una terminal suya, el daemon no ejecuta ningún inicio de sesión y nadie lee la carpeta (D1) |
| P2 | ¿El daemon puede preguntar el estado al CLI y leer solo su código de salida? | **Sí**. Es la señal que `vincular-suscripciones` puso como condición (D3) |
| P3 | ¿El enlace de inicio de sesión puede pasar por un lanzador de Meltemi para abrirse en ventana privada? | **Sí**. El enlace no es la credencial, y el lanzador no lo guarda ni lo registra (D5) |
| P4 | Si el CLI no deja elegir navegador, ¿Meltemi lee su salida para tomar el enlace? | **No**. La persona lo pega una vez. Se revisa con `terminal-en-el-panel` (D5) |
| P5 | ¿El estado se pregunta al abrir la Flota, o solo cuando la persona lo pide? | **Al abrir la Flota y tras cada inicio de sesión**; nunca en segundo plano. Si la medición dice que es lento o que sale a la red, solo a petición (D3) |
| P6 | ¿Se ofrece «Cerrar sesión»? La maqueta del análisis lo pintaba | **No en este cambio**. Destruye una credencial, y `vincular-suscripciones` (D4) dijo que no son nuestras «ni para destruirlas» |

## D1 — Qué se enmienda y qué se conserva

| Escrito hoy | Queda |
|---|---|
| «El daemon MUST NOT ejecutar login alguno» | **Igual.** El daemon no lo ejecuta |
| El gesto se entrega «como datos para que el humano lo ejecute» | Igual, y con forma exacta: programa, argumentos y variable. **Nuevo**: una superficie puede lanzarlo cuando la persona lo pide |
| «MUST NOT leer ni listar el contenido del directorio de contexto» | **Igual** |
| Desvincular «MUST NOT borrar ese directorio» | **Igual** |
| Verificar un login quedó fuera: «exigiría mirar donde viven credenciales» | **Cambia.** El daemon pregunta al CLI con su verbo de estado y lee su código de salida. No mira la carpeta |

Cabe en §2: ejecuta el binario oficial, la autenticación la gestiona el agente, y
Meltemi no lee, no guarda y no reutiliza nada. Los límites:

- **Lo pide una persona**, con un gesto en una superficie. Nunca arranca solo, ni por
  lo que diga un agente, ni por un archivo de un repositorio.
- **Corre en una terminal de la persona.** La entrada y la salida del CLI son las de
  esa terminal. Meltemi no las canaliza: por ahí pasa el código que la persona pega.
- **Solo configuraciones del usuario.** Una que declara un proyecto no lo ofrece: su
  carpeta la eligió el repositorio (`core/meltemid/src/config.rs:508-538`), y la
  credencial quedaría donde él dijo.
- **El nombre libre no entra en ninguna línea de comandos.** Solo el identificador,
  que tiene letras, cifras y guiones.

**Alternativa descartada**: que lo lance el daemon. No tiene consola
(`core/meltemi-client/src/bootstrap.rs:150-171`), puede estar en otro equipo, y la
frase «el daemon no ejecuta ningún login» dejaría de ser cierta.
**Alternativa descartada**: un proceso oculto, con la salida canalizada para pintar
el progreso. Meltemi quedaría en medio del flujo donde se pega el código.

## D2 — Una sola implementación: `meltemi login`

El precedente es `identity-link --exec`: el daemon compone el vector de argumentos y
el cliente lo ejecuta con la entrada y la salida heredadas
(`tui/src/run.rs:1942-1984`).

`meltemi login <configuración>` hace cuatro cosas:

1. Pide a `subscription/login-command` el programa (la ruta detectada del CLI
   oficial), los argumentos y la variable de contexto con su valor. El daemon no
   devuelve nada más del entorno del perfil: ahí puede haber referencias a secretos.
2. Si el daemon está en otro equipo, no ejecuta nada (D7).
3. Ejecuta el CLI oficial con la terminal heredada y espera.
4. Pide el estado (D3), lo imprime y termina con 0 solo si hay sesión iniciada.

Con `--print` imprime la línea y no ejecuta. Con `--check` solo pregunta el estado.

| Superficie | Cómo lo abre |
|---|---|
| CLI | En la terminal donde se escribió |
| TUI | La paleta ofrece `login <configuración>`. El shell suelta la pantalla, corre lo mismo y vuelve |
| Escritorio, Windows | Una consola nueva con `meltemi login …` |
| Escritorio, macOS | Terminal, con un guion temporal que lleva solo esa línea |
| Escritorio, Linux | La primera que exista: `$TERMINAL`, `x-terminal-emulator`, `gnome-terminal`, `konsole`, `xterm` |

La ventana espera una tecla antes de cerrarse, para que el resultado se lea. La
terminal se puede fijar en Ajustes, «Terminal para comandos». Es la misma plantilla
que `abrir-con-lo-tuyo` propone para «Abrir terminal aquí»: la trae el primero que
llegue. Sin terminal conocida, el botón muestra el comando con «Copiar».

`subscription/login-command` rehúsa, con su motivo como dato: una configuración
declarada por un proyecto; una escrita a mano que no fija la variable declarada; un
agente cuyo registro no dice cómo se inicia sesión; y un CLI ausente o que solo
existe como guion no lanzable.

## D3 — El estado lo responde el CLI, por su código de salida

`subscription/status` es del daemon, para que lo vean las tres superficies. Por cada
configuración pedida ejecuta el verbo de estado que declara el registro, con la
variable de contexto de esa configuración, sin entrada, **con la salida descartada**,
sin ventana y con 10 s de plazo. Lee el código de salida y nada más: la salida puede
nombrar a la persona o a su organización.

| Código | Estado | En pantalla |
|---|---|---|
| 0 | `signed_in` | ● Sesión iniciada |
| El que el registro declara | `signed_out` | ○ Falta iniciar sesión |
| Otro, plazo vencido o CLI ausente | `unknown`, con su motivo | – Sin comprobar |

La respuesta vive en la memoria del daemon, con su hora, y no se escribe en disco.
`fleet/list` la repite sin ejecutar nada: la detección sigue siendo pasiva.

Se pregunta cuando una superficie lo pide: al abrir la Flota si la última respuesta
tiene más de cinco minutos, al terminar un inicio de sesión y con «Comprobar». Nunca
por temporizador. Dos procesos a la vez como mucho.

«Sesión iniciada» es lo que dijo el CLI en ese momento. No promete que la sesión de
trabajo arranque: por eso lleva su hora.

Un agente sin verbo de estado declarado no muestra estado. Ocho filas con «Sin
comprobar» serían el «no detectado» de hoy con otro nombre.

**Alternativa descartada**: mirar si la carpeta tiene un archivo de credenciales. Es
lo que §2 prohíbe. **Alternativa descartada**: leer la salida del verbo de estado.
Trae datos de la cuenta y su formato cambia con cada versión.

## D4 — Lo que es de cada proveedor sigue en el registro

Claves nuevas y opcionales por entrada, junto a `auth-context-var` y `login-hint`:

| Clave | Para qué | Lo que hoy se sabe |
|---|---|---|
| `login-args` | Los argumentos del inicio de sesión | Claude Code: `auth login --claudeai`, que ya es su `login-hint`. Codex: `login` |
| `auth-status-args` | El verbo de estado | La ayuda trae `claude auth status` y `codex login status` |
| `auth-status-signed-out-exit` | El código que significa «sin sesión» | Sin medir |
| `login-browser-var` | La variable con que el CLI deja elegir navegador, por plataforma | Sin medir |

Lo que no se mida no entra. El código no conoce proveedores por su nombre.

## D5 — La ventana privada

La ayuda de `claude auth login` no trae opción de navegador, y ninguna de las dos
ayudas nombra `BROWSER`. Qué se puede prometer depende de la tarea 1.1.

**Si el CLI abre el navegador que se le indica** (`login-browser-var` declarada para
esa plataforma): Meltemi pone ahí su lanzador, `meltemi open-private`. El CLI le pasa
el enlace como argumento, y el lanzador abre con él una ventana privada. No se copia
nada. El lanzador solo acepta una dirección `https`, no la guarda y no la escribe en
ningún registro. El enlace es la página donde la persona se identifica; la
credencial vuelve del navegador al CLI sin pasar por Meltemi.

**Si no** (plan B): el CLI abre el navegador predeterminado, que no se puede evitar.
Meltemi abre además una ventana privada vacía y lo dice: la persona copia el enlace
que el CLI muestra en la terminal y lo pega allí. Es un pegado, y la pantalla no
promete otra cosa.

**Cómo se abre una ventana privada.** Con una plantilla de ámbito usuario,
`{url}` incluida, que se edita en Ajustes («Navegador privado») o con
`MELTEMI_PRIVATE_BROWSER`, como `MELTEMI_OPEN_WITH` (`desktop/src/fsops.rs:154`). El
valor por defecto sale del navegador predeterminado, si es uno de tres: Chrome
(`--incognito`), Edge (`--inprivate`) o Firefox (`--private-window`). Con otro, como
Safari, la opción dice que no sabe y lleva a Ajustes.

**Alternativa descartada**: correr el CLI en un pseudoterminal y buscar el enlace en
su salida. Meltemi tendría que reenviar también lo que la persona teclea, y ahí va el
código. Cuando exista `terminal-en-el-panel`, sus enlaces ya se abren con un gesto;
ofrecer «en ventana privada» ahí no trata el inicio de sesión como caso aparte.

## D6 — «Iniciar sesión» es la del proveedor

En Meltemi «sesión» es la de trabajo, y la Flota tenía un botón «Iniciar sesión de
trabajo» (`desktop/ui/src/lib/messages.ts:757`). `flota-en-arbol` lo renombra a
«Usar». Así, en la Flota, «Iniciar sesión» y «Sesión iniciada» hablan solo de la
cuenta del proveedor. En inglés: «Sign in», «Signed in», «Not signed in».

## D7 — En otro equipo no hay botón

La carpeta está donde corre el daemon. Si la superficie llega a él por un comando
(`desktop/ui/src/lib/via.ts`), lanzar el CLI en este equipo iniciaría sesión en el
sitio equivocado. Se muestra la línea para ejecutar allí, con «Copiar», y
«Comprobar», que sí funciona a distancia.

## D8 — macOS y Linux

Lo mismo, con dos diferencias. Abrir una terminal no tiene una sola forma (D2). Y en
macOS el CLI puede guardar la credencial en el llavero del sistema. El registro
anota una comprobación del 2026-08-08: una carpeta vacía responde «sin sesión»
mientras la predeterminada sigue iniciada (`fleet-registry.toml:154-155`). No dice
en qué plataforma. En macOS se mide antes de ofrecerlo.

## D9 — Android no cambia

El compañero no tiene destino de flota y su spec lo limita a cuatro verbos. El
navegador y el CLI están en el equipo. `Mobile.svelte` no lee el estado nuevo; una
tarea comprueba que sigue compilando y pasando sus pruebas.

## Pantallas

**1. La fila de una configuración** (celda «Estado» de `flota-en-arbol`).

| Estado | Acciones |
|---|---|
| Cuenta · ● Sesión iniciada | «Usar» |
| Cuenta · ○ Falta iniciar sesión | «Iniciar sesión», con menú: «En ventana privada» |
| Cuenta · ◌ Comprobando… | |
| Cuenta · – Sin comprobar | «Comprobar» |
| Cuenta (agente sin verbo de estado) | «Usar» |

**2. Panel, sección «Acceso».** «Cuenta · Sesión iniciada · comprobado hace 2 min».
Debajo: «Lo dice el propio CLI. Meltemi no lee ni guarda la credencial.» Acciones:
«Volver a iniciar sesión», «En ventana privada» y «Comprobar». Plegado, «Ver el
comando», con «Copiar».

Sin datos en el registro: «{Agente} no declara cómo se inicia sesión. Hazlo con su
CLI.» Declarada por el proyecto: «La declara este proyecto. Meltemi no inicia sesión
en una carpeta que eligió un repositorio.»

**3. Tras pulsar.** La fila dice «Inicio de sesión abierto en una terminal. Termínalo
allí.», con «Comprobar». Al volver el foco a la ventana se comprueba solo. Si pasa a
iniciada, avisa: «Sesión iniciada en «Trabajo»».

**4. La terminal.** La salida de `meltemi login` sigue en inglés, como el resto del
CLI:

```
Signing in to "Trabajo" (claude-code) with the official CLI.
Meltemi does not read or store the credential.

  … lo que escriba el CLI oficial …

Signed in. Press Enter to close.
```

Si no queda iniciada: `Not signed in. Run it again, or press Enter to close.`

**5. Ventana privada, plan B.** Junto a la fila: «El CLI de {agente} abre tu
navegador predeterminado y no deja elegir otro. Meltemi abrió una ventana privada:
copia el enlace que el CLI muestra en la terminal y pégalo en ella. Si se abrió
también una pestaña normal, ciérrala.» Con un navegador que Meltemi no conoce:
«Meltemi no sabe abrir una ventana privada de tu navegador. Ábrela tú, o escribe el
comando en Ajustes, "Navegador privado".»

**6. Nueva configuración.** El botón principal pasa a «Crear e iniciar sesión»; el
segundo, «Solo crear». Casilla «En ventana privada», con «Para entrar con una cuenta
distinta de la que tu navegador ya tiene abierta».

**7. Otro equipo.** «Esta flota es de otro equipo ({cómo se llega}). La sesión se
inicia allí:», la línea `meltemi login trabajo`, «Copiar» y «Comprobar».

**8. TUI.** Cada configuración lleva su estado con glifo y palabra, y gemelo ASCII:
`├ Trabajo (trabajo)   cuenta · ○ falta iniciar sesión`. La paleta ofrece
`login <configuración>`, `login-private <configuración>` y `login-check`.

**9. CLI.** `meltemi login trabajo [--private] [--print] [--check]`. `meltemi fleet`
añade el último estado conocido a cada configuración.

## Lo que no se verificó

Solo se leyó la ayuda local. No se ejecutó ningún inicio de sesión, ningún cierre ni
ningún verbo de estado.

- Que `claude auth login` o `codex login` respeten `BROWSER`, en cada plataforma, y
  si admiten un programa con argumentos.
- Que cada CLI muestre el enlace en la terminal cuando abre el navegador.
- Qué hace `codex login --device-auth`. La ayuda no lo describe.
- Los códigos de salida de `claude auth status` y `codex login status`, cuánto
  tardan, si salen a la red y si escriben en la carpeta.
- Que `claude auth login` funcione en una carpeta vacía y con una terminal que abrió
  otro programa.
- En macOS, que dos carpetas mantengan dos sesiones, por el llavero.
- Que la consola nueva de Windows se abra en la terminal predeterminada de la
  persona, y la forma de abrir Terminal en macOS con un guion.
- Las banderas de ventana privada de Chrome, Edge y Firefox en cada plataforma, y
  cómo se lee cuál es el navegador predeterminado.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| La sesión queda iniciada con la cuenta equivocada | La ventana privada; el nombre de la configuración en la primera línea de la terminal |
| El plan B decepciona: hay que pegar un enlace | La pantalla lo dice antes; la tarea 1.1 decide qué se promete en cada plataforma |
| El verbo de estado cambia de código con una versión del CLI | Es dato del registro con su fecha; un código desconocido da «Sin comprobar», nunca «iniciada» |
| Preguntar el estado tarda o toca la red | Plazo de 10 s, dos a la vez, nunca por temporizador; si mide mal, solo a petición (P5) |
| Un repositorio declara una configuración para atraer una credencial | No se ofrece iniciar sesión en ella (D1) |
| El lanzador se usa para abrir cualquier cosa | Solo `https`, un argumento, sin intérprete de comandos |

## Entregas

1. Medir (tarea 1.1), con el mantenedor: son inicios de sesión reales. 2. Registro,
contrato y daemon (D3, D4). 3. `meltemi login`, TUI y lanzador (D2, D5).
4. Escritorio (D2, D5, D6, D7). 5. Revisión independiente, documentación y prueba
con dos cuentas reales.
