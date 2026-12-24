# Design — configuracion-con-lo-suyo

Maqueta: `docs/ux/mockups/meltemi-completo.html`.

## Decisiones del mantenedor

Aprobadas por el mantenedor el 2026-12-24, con las recomendaciones de la tabla: pidió
implementar «todos los features y las mejoras visuales que nos faltan», sin detenerse
en cada pregunta.

La P1 pide una firma y la P3 enmienda `rumbo/structure.md`. Las dos se aplican y
quedan marcadas como pendientes de la firma expresa del mantenedor, que es gate de
archivo de esta change, como las enmiendas anteriores del repositorio.

| | Pregunta | Recomendación |
|---|---|---|
| P1 | ¿Se enmienda la guarda D4 de `adaptadores-propios-acp`, y con ella el requisito vivo de `own-adapters` «Sesión headless de eventos JSON como sesión ACP», para que una configuración que declara «clave de API» arranque con una? Lo pidió de viva voz; la firma es suya | **Sí.** La guarda pasa a «solo el acceso declarado» y protege igual a la configuración de cuenta (D5) |
| P2 | ¿La nota legal de Claude Code cambia al texto de D6? | **Sí.** La vigente dice «never a mode that demands an API key» y dejaría de ser cierta |
| P3 | ¿El harness gana un quinto ámbito, usuario × configuración? `rumbo/structure.md` y `agent-harness` dicen cuatro | **Sí**, solo en la raíz del usuario; el orden entre usuario y proyecto no cambia (D1) |
| P4 | ¿Meltemi escribe su bloque de reglas en la carpeta de una cuenta vinculada? `fleet-catalog` dice que el daemon no lee ni lista esa carpeta | **Sí**, un solo archivo: el de instrucciones que el proveedor documenta, con consentimiento por destino (D2) |
| P5 | ¿Con el consentimiento dado, el bloque se pone al día al arrancar cada sesión? Hoy solo se escribe con `meltemi project` | **Sí.** Sin esto, una regla nueva no llega hasta que alguien se acuerda (D3) |
| P6 | ¿Una configuración declara una autonomía por defecto? `modos-de-autonomia` D7 y `permisos-sin-ruido` D7 dicen que el modo es de la sesión y no se guarda | **Sí**, hasta «Autónomo», a la vista en el compositor antes de enviar y solo desde el ámbito de usuario (D4) |

## D1 — El harness de una configuración es un directorio del usuario

```
<config>/harness/rules/<regla>/RULE.md                           (1) usuario
<config>/harness/per-agent/<agente>/rules/<regla>/RULE.md         (2) usuario × agente
<config>/harness/per-configuration/<id>/rules/<regla>/RULE.md     (3) usuario × configuración
<repo>/.meltemi/harness/rules/<regla>/RULE.md                     (4) proyecto
<repo>/.meltemi/harness/per-agent/<agente>/rules/<regla>/RULE.md  (5) proyecto × agente
```

Precedencia 1 < 2 < 3 < 4 < 5. Lo que ya regía no cambia de orden: lo específico
pisa lo general y el proyecto pisa al usuario. Una configuración es de la persona,
así que su capa es de usuario.

`<id>` es el identificador que deriva `flota-en-arbol`. Hoy es el nombre del perfil,
que ya es un componente seguro de ruta (`subscriptions.rs:37-45`). La configuración
predeterminada de un agente usa el id del agente, que ningún nombre de configuración
puede repetir (`server.rs:3042`). Un directorio con un id desconocido se lista como
desconocido y no se entrega, igual que un agente desconocido.

**La frontera no se relaja.** La capa nueva responde «sí» a `Layer::is_user_scope`
(`harness.rs:68-70`), que es lo que lee la guarda de proyección. Ninguna regla de
una configuración entra a un archivo del repositorio, y una prueba lo intenta.

**Se filtra antes de resolver.** Hoy se resuelve por nombre entre todas las capas y
después se descartan las de otros agentes (`harness.rs:201-219, 343-347`;
`user_scope.rs:190-198`). Con dos configuraciones del mismo agente el defecto sería
diario. La resolución recibe el destinatario y solo compara las capas que le tocan.

**Alternativa descartada**: `<repo>/.meltemi/harness/per-configuration/`. Un
repositorio nombraría la cuenta de una persona, y esos nombres viajarían en los
commits. **Alternativa descartada**: un campo `configurations:` en la regla. Un campo
es semántica que el daemon no interpreta (`harness-global-y-por-agente` D1).

## D2 — El destino se calcula con el entorno de la configuración

El archivo de instrucciones de usuario de una configuración se resuelve con el
entorno con que se lanza: el del daemon, el del registro y la sobrecapa de la
configuración (`levels.rs:276-298`). Si ese entorno fija la variable de contexto del
agente, el archivo está dentro de esa carpeta. Hoy solo cuenta el entorno del daemon
(`user_scope.rs:141-154`).

- **Qué se escribe**: el bloque gestionado, con las reglas de las capas 1, 2 y 3 que
  tocan a esa configuración, ya resueltas. Lo de fuera del bloque no se toca.
- **Consentimiento por destino.** Cada carpeta es un archivo distinto.
  `harness-consent.toml` gana la lista de configuraciones; el consentimiento dado a
  un agente sigue valiendo solo para su carpeta predeterminada.
- **Qué toca Meltemi en esa carpeta**: ese archivo. No lee ni lista nada más, y
  desvincular no lo borra.
- **Qué no llega**: los ajustes, las instrucciones propias y las skills de la
  carpeta predeterminada. El nodo lo dice con palabras.

Verbo nuevo `harness/deliver`: escribe el bloque de un destino y devuelve la ruta y
el estado.

**Alternativa descartada**: pasar las reglas con `--append-system-prompt`. La ayuda
del CLI dice que el prompt se registra en la primera petición y se reenvía tal cual
al retomar, «even when a later launch passes different text». Una regla corregida no
llegaría a una conversación que continúa, y la bandera solo existe en un CLI.

## D3 — El bloque se pone al día al arrancar

Al arrancar o retomar una sesión, el daemon compila las reglas de su configuración.
Con consentimiento, reescribe el bloque si cambió. El registro gana
`harness_delivered` (ruta, número de reglas, `written` o `unchanged`) y
`harness_not_delivered` (la razón). Sin consentimiento no se escribe nada.

Solo el destino de usuario. Los archivos del repositorio se siguen escribiendo con
`meltemi project`: arrancar una sesión no ensucia el árbol de trabajo.

## D4 — Valores por defecto: heredados a la vista, y solo del usuario

Campos: `model`, `effort`, `autonomy`, `mcp-off` y `forge-profile`. Viven donde vive
la configuración: el almacén del daemon para las vinculadas, que hoy descarta modelo
y esfuerzo (`subscriptions.rs:68-98`), y `config.toml` para las escritas a mano, que
se leen en las superficies y se editan en su archivo.

**Precedencia**: lo que declara la sesión, después la configuración, después nada.

**Autonomía.** Ausente es «Según tus reglas». Admite `manual`, `semi` y `autonomous`.
`full` se rehúsa al escribirlo y al leerlo, con su razón. El D7 de
`modos-de-autonomia` temía «una preferencia que se olvida encendida». Aquí el valor
aparece en la ficha de autonomía del compositor antes de enviar, con su origen, y se
cambia con un gesto; el registro anota que vino de la configuración. Una
conversación que continúa conserva su modo, no el de la configuración.

**`mcp-off`**: los servidores declarados por el usuario que esta configuración no
entrega por defecto. Ausente, los entrega todos, como hoy. **Alternativa
descartada**: una lista de encendidos. Un servidor declarado después no llegaría a
ninguna configuración con lista, y el escenario vivo «Servidor declarado una vez»
dejaría de cumplirse sin que nadie tocara nada.

**`forge-profile`**: el perfil preferido. Se usa cuando el proyecto lo tiene
instalado y no declara otro por defecto: el proyecto pisa al usuario.

**Solo del ámbito de usuario.** Estos campos, `access` y `key-env` se leen del
almacén del daemon y del `config.toml` del usuario. En el de un proyecto se ignoran
con un diagnóstico, como `[identity]` (`config.rs:526-535`). Un perfil de proyecto
con el nombre de una configuración del usuario no la reemplaza. Hoy gana el proyecto
(`config.rs:756-763`), y con él la carpeta de la cuenta.

## D5 — El acceso se declara y la guarda compara

`access` vale `subscription` (ausente) o `api-key`; en pantalla, «Cuenta» y «Clave
de API». El daemon se lo dice al adaptador por el entorno, como el modelo
(`meltemi-adapters/src/lib.rs:37-51`). El adaptador lo compara con lo que el CLI
anuncia en su primer evento (`claude/mod.rs:311-315`).

| Declarado | El CLI anuncia | Resultado |
|---|---|---|
| cuenta | la sesión iniciada | corre |
| cuenta | una clave | rehúsa, como hoy (`provider_surface_not_signed_in`) |
| clave de API | una clave | **corre**; el registro dice «cobra por uso» y el nombre de la fuente |
| clave de API | la sesión iniciada | **rehúsa** (`provider_surface_not_api_key`) |
| cualquiera | nada | corre y queda anotado, como hoy |

En negrita, lo que cambia. El rehúso vale en los dos sentidos porque la promesa es
una: corre el acceso que la pantalla dice. Una configuración de clave que arrancara
con la sesión iniciada gastaría la suscripción de la persona sin avisar.

Un comando literal y un perfil declarado por un proyecto son siempre de cuenta.
Un agente ofrece «Clave de API» solo si su entrada del registro lo declara. Donde el
adaptador no anuncia la credencial, Meltemi no puede comprobar con qué acceso
arrancó, y el nodo lo dice. El nombre de la fuente es texto del CLI y se acota a 80
caracteres antes de escribirlo. `agent_resolved` gana `access`.

**Alternativa descartada**: una bandera global que apague la guarda. No se vería en
la flota y valdría para todas las cuentas. **Alternativa descartada**: `--bare`. Su
ayuda dice que omite los hooks de los ajustes, y la compuerta de permisos es un hook
que el adaptador instala por `--settings` (`claude/mod.rs:473-481`).

## D6 — Meltemi nombra la clave; no la guarda

- **La guarda el CLI.** La persona entra con el CLI oficial en la carpeta de la
  configuración, con el botón y la terminal de `entrar-desde-la-flota`. El gesto de
  clave es un dato del registro que añade este cambio (`key-login-hint`); aquel
  cambio leyó en la ayuda `claude auth login --console` y `codex login
  --with-api-key`, y dejó las claves a este. La clave la escribe la persona en su
  terminal. Meltemi no sabe si existe: lo contesta el CLI al arrancar.
- **Una variable de entorno.** `key-env` lleva el **nombre** de una variable del
  entorno del daemon. Al lanzar, su valor se copia a la variable que el proveedor
  documenta —`api-key-var` en el registro; para Claude Code, `ANTHROPIC_API_KEY`,
  que nombra la ayuda del propio CLI— en el entorno del proceso del agente. Es el
  mecanismo `${VAR}` de «Perfiles de lanzamiento ciegos a credenciales».

El valor vive en memoria durante el lanzamiento. No va a un archivo, a un registro,
a una línea de comando ni al contrato. Las superficies reciben el nombre y si está
definida. Sin definir, la sesión se rehúsa antes de lanzar y nombra la variable.

El nombre se valida con la regla de `subscriptions.rs:48-54` y no puede parecer un
secreto (`config.rs:813`). El rehúso no repite lo escrito: quien pega una clave en
ese campo no la ve copiada a un mensaje.

**En una configuración de cuenta, la variable de clave del proveedor no llega
al agente.** El daemon la quita del entorno del proceso. Hoy el agente la hereda; si
el CLI la toma, la sesión se rehúsa y el remedio señala esa variable
(`claude/surface.rs:141-154`). Quien la tiene para otras herramientas no puede usar
su suscripción. Además la guarda actúa en el primer turno, con el mensaje ya
entregado al CLI; quitarla actúa antes. La guarda se queda.

**Nota legal** (P2), en el idioma del registro. El estatus sigue en `grey`.

> Meltemi's own adapter pilots the official CLI, never the provider's agent SDK. By
> default it runs on the session you already signed into and refuses any other
> credential. Only a configuration you declare as API key runs on a key, billed per
> use: the CLI holds that key, or reads it from an environment variable you name;
> Meltemi never stores or reads it. The path stays grey because the provider has
> published no position on third-party orchestration of that CLI; if one appears,
> this note will cite it.

## D7 — Contrato

- `fleet/list`, en las filas de configuración: `access`, `keyEnv`, `keyEnvDefined`,
  `folder`, `ownFolder`, `defaults` y `harness` (reglas que rigen y estado del
  destino). Aditivos. Qué se edita desde una superficie lo dice el `origin` de
  `flota-en-arbol`.
- `subscription/set`: cambia acceso y valores por defecto de una configuración del
  almacén. Rehúsa `full`, un nombre de variable inválido y una configuración escrita
  a mano, cada uno con su motivo como dato.
- `harness/effective` acepta `configuration` y responde la capa `user_configuration`.
- `harness/deliver` (D2). El registro gana `accesses`, `api-key-var` y
  `key-login-hint` por entrada.

El verbo sigue la familia `subscription/*`, que `flota-en-arbol` conserva. La
configuración «Predeterminada» se nombra con el id de su agente.

## Pantallas

**La fila del nodo** (el árbol es de `flota-en-arbol`; esto debe caber en ella):
`Trabajo · Cuenta · 5 reglas · opus · esfuerzo alto` y
`Consola · Clave de API · cobra por uso · 3 reglas`. «cobra por uso» va siempre
escrito, nunca solo con color o glifo.

**El detalle del nodo**, en este orden:

1. **Acceso.** «Cuenta»: «Las sesiones usan la cuenta con la que iniciaste
   sesión en el CLI. Si el CLI arranca con una clave, la sesión se detiene.» O
   «Clave de API · cobra por uso»: «Cada sesión de esta configuración se factura por
   uso a la clave, no a una suscripción. Meltemi no guarda la clave ni la lee.»
   Debajo, la fuente: «Clave: la guarda el CLI en su carpeta» o «Clave: variable de
   entorno `CLAVE_EQUIPO_A` · definida». Si falta: «`CLAVE_EQUIPO_A` no está definida
   en el entorno de Meltemi. Defínela y reinicia Meltemi.» Acción «Cambiar acceso…».
   Sin comprobación posible: «Meltemi no puede comprobar con qué acceso arranca este
   agente.»
2. **Carpeta.** «Carpeta propia», su ruta y «Esta configuración no ve los ajustes,
   las skills ni las instrucciones de tu carpeta predeterminada.» O «Carpeta
   predeterminada del agente».
3. **Harness.** «Reglas que rigen · 5», cada una con su origen: «usuario», «agente»,
   «esta configuración» y, con un proyecto abierto, «proyecto» y «proyecto × agente».
   Plegado: «2 pisadas · 1 inválida». El destino dice una de estas: «Escritas en
   `…/trabajo/CLAUDE.md`»; «Tus reglas no llegan a esta configuración: falta tu
   permiso para escribir en `…/trabajo/CLAUDE.md`», con «Permitir y escribir»; «El
   agente ignora este archivo porque existe `AGENTS.override.md`»; «Este agente no
   tiene un archivo de instrucciones de usuario verificado.» Al pie, «Reglas de esta
   configuración», la ruta de la capa 3 y «Abrir carpeta».
4. **Valores por defecto.** «Modelo», «Esfuerzo», «Autonomía», «Servidores MCP» y
   «Perfil de Forge», con «Una sesión nueva empieza con estos valores y puede
   cambiarlos.» Autonomía ofrece «Según tus reglas», «Pregunta todo», «Edita solo» y
   «Autónomo», y dice «"Sin preguntas" no puede ser un valor por defecto. Se activa
   a mano en cada sesión.» Servidores MCP es un interruptor por servidor declarado
   por el usuario, con «Los que declara un proyecto se eligen en cada sesión.» Perfil
   de Forge ofrece «El del proyecto» o un nombre, con «Se usa cuando el proyecto lo
   tiene instalado y no declara otro.» Sin Forge: «Meltemi Forge no está instalado.»

Una configuración escrita a mano muestra lo mismo sin controles: «Esta configuración
está escrita en tu `config.toml`. Edítala allí.»

**«Cómo entra esta configuración»** (campo del formulario de `flota-en-arbol`):

- «Cuenta» — «Inicias sesión con tu cuenta del proveedor.»
- «Clave de API» — «Pagas por uso. Cada sesión se factura a la clave.» Dentro, «La
  guarda el CLI»: «Entras con el CLI oficial y él guarda la clave en la carpeta de
  esta configuración.» O «Variable de entorno», con el campo «Nombre de la variable»
  y «Escribe el nombre, no la clave. Meltemi la pasa al agente al arrancar y no la
  guarda.»

Errores junto al campo: «Eso parece una clave, no un nombre. Escribe el nombre de la
variable que la contiene.» y «Usa mayúsculas, números y guion bajo.» Guardar una
configuración de clave se llama «Guardar · cobra por uso».

**Compositor de «Nueva sesión».** La ficha de la configuración dice
`Claude Code · Consola · cobra por uso`, y bajo el compositor: «Esta sesión cobra por
uso a la clave de "Consola".» Cada ficha heredada nombra su origen en su menú: «opus
(de Trabajo)». Cambiar de configuración actualiza lo heredado y conserva lo elegido
a mano.

**Lo que dice un rehúso** (cómo se muestra es de `conversacion-que-continua`):

- «Esta configuración es de cuenta y el CLI anunció una clave (`{fuente}`). La
  sesión se detuvo.»
- «Esta configuración es de clave de API y el CLI arrancó con la sesión iniciada. La
  sesión se detuvo. Revisa la clave o cambia el acceso a "Cuenta".»
- «`{variable}` no está definida en el entorno de Meltemi. La sesión no arrancó.»

**TUI.** La vista Flota dice el acceso en la fila y abre el mismo detalle en texto.
La paleta gana `:configure <configuración>` y `:harness <agente> <configuración>`.
**CLI.** `fleet` añade el acceso: `account` o `API key (billed per use)`.
`configure <configuración>` imprime el nodo y, con banderas, lo cambia. `harness
--configuration <id>`, con `--deliver`. Una sesión de clave lo dice por stderr al
arrancar. **Android.** Donde el compañero nombra la configuración de una sesión,
añade «cobra por uso». No edita nada: equipar la flota no es uno de sus cuatro verbos.

## Lo que no se verificó

- Que una cuenta vinculada no lea nada de la carpeta predeterminada. Se infiere.
- Que el CLI de Claude lea `CLAUDE.md` en la carpeta que nombra `CLAUDE_CONFIG_DIR`.
  La fuente verificada solo nombra `~/.claude/CLAUDE.md`. El evento inicial trae
  `memory_paths` (`claude/wire.rs:297-303`), que lo diría.
- Qué anuncia `apiKeySource` con una clave en variable, con una que guarda el CLI y
  con `apiKeyHelper`. Solo se conoce `none` para la sesión iniciada.
- Que el modo de sesión sin `--bare` use una clave. La ayuda local solo dice que
  `--bare` exige `ANTHROPIC_API_KEY` o `apiKeyHelper`.
- Si la primera petición sale hacia el proveedor antes de que el rehúso detenga al
  CLI. Si sale, un rehúso puede costar una petición.
- La variable de clave de Codex. `codex --help` 0.77.0 no la nombra. Los gestos de
  clave de los dos CLI los leyó `entrar-desde-la-flota`; aquí no se ejecutó esa
  ayuda. Hasta medirlo, la entrada de Codex no declara clave de API.
- El defecto de resolución de D1: leído, no ejecutado.
- No se ejecutó nada que toque una cuenta, una credencial o la red.

## Riesgos

| Riesgo | Mitigación |
|---|---|
| Una configuración de clave cobra sin que la persona lo note | «cobra por uso» en la fila, el detalle, el compositor, la sesión y el CLI; rehúso si lo declarado y lo anunciado difieren |
| El valor de la clave acaba escrito | Viaja solo por el entorno del proceso; una prueba lo busca en los registros y en la carpeta privada del adaptador; revisión independiente |
| Un repositorio clonado declara acceso, autonomía o entorno de una cuenta | Solo se lee del ámbito de usuario; el proyecto recibe un diagnóstico y no pisa |
| Meltemi escribe en una carpeta que es del CLI | Un archivo, el documentado; solo su bloque; consentimiento por destino |
| El CLI cambia `apiKeySource` | Lo no anunciado se anota y no se rehúsa; conformidad por versión |
| Quitar la variable de clave sorprende a quien contaba con ella | Hoy esa sesión ya se rehúsa; las notas dicen el remedio: declarar la configuración como clave |
| Una autonomía por defecto olvidada | A la vista antes de enviar, con su origen; tope en «Autónomo»; nunca desde un proyecto |

## Entregas

1. Medir con el CLI real y corregir la resolución (D1). 2. Harness por configuración
y su destino (D1 a D3). 3. Valores por defecto y frontera de usuario (D4).
4. Acceso declarado (D5, D6), con su revisión independiente antes de que una
superficie lo ofrezca. 5. Superficies. 6. Documentación y sesión real.
