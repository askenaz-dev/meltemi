# fleet-catalog — delta

## REMOVED Requirements

### Requirement: El login compuesto, jamás ejecutado

**Reason**: El requisito unía tres cosas: que el daemon no ejecuta el inicio de
sesión, que el gesto se entrega solo para copiarlo, y que el directorio de contexto
no se lee ni se borra. La segunda cambia: una superficie puede lanzar el CLI oficial
cuando la persona lo pide, y el daemon puede preguntarle su estado. El mantenedor lo
pidió el 18 de diciembre de 2026 y firma la enmienda en este cambio (design P1).

**Migration**: Lo que se conserva pasa a «El inicio de sesión lo ejecuta el CLI
oficial, lanzado por una persona» y a «El directorio de contexto es del proveedor».
La respuesta de vincular sigue trayendo el gesto compuesto, y
`subscription/login-command` lo entrega además como programa, argumentos y variable.
Un cliente anterior no cambia de comportamiento.

## ADDED Requirements

### Requirement: El inicio de sesión lo ejecuta el CLI oficial, lanzado por una persona

El daemon MUST NOT ejecutar inicio de sesión alguno. SHALL componerlo como datos —el
binario oficial detectado, sus argumentos declarados en el registro y la variable de
contexto con su valor— y entregarlo por `subscription/login-command`, sin lanzar
ningún proceso. NO SHALL entregar ninguna otra variable del entorno del perfil.

Una superficie SHALL poder lanzarlo solo por un gesto de la persona, en una terminal
de la persona, con la entrada y la salida del CLI conectadas a esa terminal: ninguna
pieza de Meltemi SHALL leerlas, escribirlas ni guardarlas. El nombre libre de la
configuración NO SHALL formar parte de ninguna línea de comandos.

#### Scenario: Componer no lanza nada

- **WHEN** un cliente pide el inicio de sesión de una configuración
- **THEN** la respuesta SHALL traer el programa, los argumentos y la variable de
  contexto
- **AND** el daemon SHALL NOT haber lanzado ningún subproceso

#### Scenario: La respuesta no trae el resto del entorno

- **WHERE** un perfil del usuario fija la variable de contexto y, además, una
  referencia a otra variable
- **WHEN** un cliente pide su inicio de sesión
- **THEN** la respuesta SHALL traer solo la variable de contexto

#### Scenario: El CLI habla con la terminal y con nadie más

- **WHEN** una superficie lanza el inicio de sesión de un CLI que escribe una marca y
  espera una línea
- **THEN** la marca SHALL verse en la terminal
- **AND** NO SHALL aparecer en ninguna respuesta, registro ni archivo de Meltemi

#### Scenario: Sin gesto no hay inicio de sesión

- **WHEN** una configuración se crea sin pedir que se inicie sesión
- **THEN** ningún proceso del CLI oficial SHALL lanzarse

### Requirement: Solo se inicia sesión donde el usuario eligió la carpeta

`subscription/login-command` MUST rehusar, con su motivo como dato: una
configuración declarada por un proyecto; una escrita a mano que no fija la variable
de contexto declarada; un agente cuyo registro no declara cómo se inicia sesión; y
un CLI oficial ausente o no lanzable.

#### Scenario: La configuración de un proyecto no inicia sesión

- **WHERE** un proyecto declara un perfil con una carpeta de contexto propia
- **WHEN** un cliente pide su inicio de sesión
- **THEN** el daemon MUST rehusar y decir que la declara un proyecto

#### Scenario: Un agente sin gesto declarado lo dice

- **WHEN** un cliente pide el inicio de sesión de una configuración cuyo agente no
  declara argumentos de inicio de sesión
- **THEN** el daemon MUST rehusar con ese motivo
- **AND** NO SHALL componer un gesto por defecto

#### Scenario: Sin CLI oficial no hay nada que lanzar

- **WHEN** el CLI oficial de la configuración no está detectado
- **THEN** el daemon MUST rehusar con el remedio de instalación

### Requirement: El directorio de contexto es del proveedor

El daemon MUST NOT leer ni listar el contenido del directorio de contexto de una
configuración, ni antes ni después de un inicio de sesión, y desvincular MUST NOT
borrarlo; la respuesta de desvincular SHALL nombrar la ruta que queda atrás. El
resultado de vincular SHALL seguir entregando el gesto de autenticación como datos.

#### Scenario: El vínculo entrega el gesto y la carpeta nace vacía

- **WHEN** un vínculo se crea sobre un identificador sin carpeta anterior
- **THEN** la respuesta SHALL traer la variable, el valor y el gesto del proveedor
- **AND** el directorio de contexto recién creado SHALL quedar vacío

#### Scenario: Desvincular deja el contexto intacto

- **WHEN** un vínculo se deshace
- **THEN** el perfil SHALL desaparecer del catálogo
- **AND** el directorio de contexto SHALL permanecer con su contenido
- **AND** la respuesta SHALL nombrar esa ruta

#### Scenario: Preguntar el estado no abre la carpeta

- **WHERE** el directorio de contexto de una configuración no se puede leer
- **WHEN** un cliente pregunta su estado
- **THEN** el daemon SHALL responder con lo que diga el CLI, sin error de lectura

### Requirement: El estado de acceso lo responde el CLI oficial

El daemon SHALL ofrecer `subscription/status`, que ejecuta el verbo de estado
declarado en el registro para cada configuración pedida, con su variable de
contexto, sin entrada y con plazo. SHALL decidir el estado solo por el código de
salida: sesión iniciada, sin iniciar, o desconocido con su motivo. MUST descartar la
salida del CLI sin leerla. La respuesta SHALL llevar su hora y SHALL conservarse
solo en memoria. `fleet/list` SHALL repetir el último estado conocido y NO SHALL
ejecutar ningún proceso para ello. El daemon NO SHALL preguntar el estado por su
cuenta: solo cuando un cliente lo pide.

#### Scenario: El código cero es sesión iniciada

- **WHEN** el verbo de estado termina con cero
- **THEN** el estado SHALL ser sesión iniciada, con la hora de la respuesta

#### Scenario: El código declarado es falta iniciar sesión

- **WHEN** el verbo de estado termina con el código que el registro declara
- **THEN** el estado SHALL ser sin iniciar

#### Scenario: Un código que el registro no conoce no afirma nada

- **WHEN** el verbo de estado termina con otro código
- **THEN** el estado SHALL ser desconocido, con su motivo
- **AND** NO SHALL ser sesión iniciada

#### Scenario: El plazo vencido no afirma nada

- **WHEN** el verbo de estado no termina dentro del plazo
- **THEN** el proceso SHALL terminarse y el estado SHALL ser desconocido

#### Scenario: La salida del CLI no llega a ningún sitio

- **WHEN** el verbo de estado escribe una marca en su salida
- **THEN** la marca NO SHALL aparecer en la respuesta, en un registro ni en disco

#### Scenario: Listar la flota no ejecuta nada

- **WHEN** un cliente consulta `fleet/list` tras una comprobación
- **THEN** cada configuración SHALL traer su último estado conocido y su hora
- **AND** el daemon SHALL NOT haber lanzado ningún subproceso para responder

#### Scenario: Sin verbo declarado no hay estado

- **WHEN** se pregunta el estado de una configuración cuyo agente no declara verbo
  de estado
- **THEN** el estado SHALL ser desconocido, con el motivo de que no se declara
- **AND** NO SHALL lanzarse ningún proceso

#### Scenario: El estado no sobrevive al daemon

- **WHEN** el daemon se reinicia
- **THEN** toda configuración SHALL volver a estado desconocido hasta que se pregunte

### Requirement: El registro declara cómo se inicia sesión y cómo se pregunta el estado

La instantánea del registro SHALL poder declarar, por entrada, los argumentos del
inicio de sesión, los del verbo de estado, el código de salida que significa «sin
sesión» y, por plataforma, la variable con que el CLI deja elegir navegador. Cada
dato SHALL llevar la fecha y la versión del CLI con que se verificó. El código MUST
NOT conocer proveedores por nombre para componerlos, y una entrada que no declara un
dato NO SHALL recibir uno por defecto.

#### Scenario: Un registro sustituido declara sus propios verbos

- **WHEN** una instantánea sustituida declara otros argumentos para una entrada
- **THEN** el inicio de sesión y el estado SHALL componerse con los de esa
  instantánea

#### Scenario: Lo no declarado no se inventa

- **WHEN** una entrada no declara verbo de estado
- **THEN** el catálogo NO SHALL exponer ninguno para ella

### Requirement: La ventana privada no pasa la credencial por Meltemi

WHERE el registro declara, para la plataforma, la variable con que el CLI deja
elegir navegador, un inicio de sesión en ventana privada SHALL fijarla al lanzador
de Meltemi, y el CLI SHALL ser quien le entrega el enlace. WHERE no la declara, la
superficie SHALL abrir una ventana privada vacía y SHALL decir que el enlace se
copia de la terminal. Ninguna pieza de Meltemi SHALL leer la salida del CLI para
obtener el enlace, ni guardar el enlace.

#### Scenario: Con la variable declarada el enlace lo entrega el CLI

- **WHERE** el registro declara la variable de navegador para la plataforma
- **WHEN** se compone un inicio de sesión en ventana privada
- **THEN** el entorno compuesto SHALL fijar esa variable al lanzador de Meltemi

#### Scenario: Sin la variable se abre una ventana vacía

- **WHERE** el registro no declara la variable de navegador para la plataforma
- **WHEN** se inicia sesión en ventana privada
- **THEN** la superficie SHALL abrir una ventana privada sin dirección
- **AND** SHALL decir que el enlace se copia de la terminal

#### Scenario: El enlace no queda escrito

- **WHEN** el lanzador abre un enlace de inicio de sesión
- **THEN** el enlace NO SHALL aparecer en ningún registro ni archivo de Meltemi
