# cli-contract — delta

## ADDED Requirements

### Requirement: Verbo login

La gramática SHALL ofrecer `login <configuración> [--private] [--print] [--check]`.
Sin opciones SHALL ejecutar el inicio de sesión del CLI oficial que el daemon
compone, con la entrada y la salida heredadas, y al terminar SHALL preguntar el
estado, imprimirlo y salir con cero solo si la sesión quedó iniciada. `--print` SHALL
imprimir la línea y NO SHALL lanzar ningún proceso. `--check` SHALL solo preguntar
el estado. WHERE el endpoint es de otro equipo, SHALL rehusar ejecutar y SHALL
imprimir la línea para ese equipo. Un rehúso del daemon SHALL imprimirse con su
remedio. La referencia CLI generada SHALL enumerar el verbo.

#### Scenario: login ejecuta el CLI oficial con la terminal heredada

- **WHEN** se invoca `login` con una configuración de un agente que declara su
  inicio de sesión
- **THEN** el CLI oficial SHALL correr con la entrada y la salida de esa terminal
- **AND** al terminar, el binario SHALL imprimir el estado que respondió el daemon

#### Scenario: login --print no lanza nada

- **WHEN** se invoca `login <configuración> --print`
- **THEN** la salida SHALL traer la línea compuesta
- **AND** ningún proceso del CLI oficial SHALL lanzarse

#### Scenario: login --check sale con el código del estado

- **WHEN** se invoca `login <configuración> --check` con la sesión sin iniciar
- **THEN** la salida SHALL decirlo
- **AND** el código de salida NO SHALL ser cero

#### Scenario: Un endpoint remoto no ejecuta aquí

- **WHERE** el endpoint nombra un comando hacia otro equipo
- **WHEN** se invoca `login`
- **THEN** el binario SHALL imprimir la línea para ese equipo
- **AND** NO SHALL lanzar el CLI oficial en este

#### Scenario: El rehúso del daemon llega con su remedio

- **WHEN** se invoca `login` con una configuración que declara un proyecto
- **THEN** el binario SHALL terminar con el código de error de contrato
- **AND** el mensaje SHALL traer el motivo y el remedio del daemon

### Requirement: El lanzador de ventana privada acepta una sola página segura

`open-private <url>` SHALL abrir la dirección en una ventana privada con la
plantilla del usuario y terminar. MUST rehusar todo lo que no sea una única
dirección `https`, y NO SHALL pasarla por un intérprete de comandos, guardarla ni
imprimirla.

#### Scenario: Una dirección que no es https se rehúsa

- **WHEN** se invoca `open-private` con una dirección `file:` o `http:`, o con dos
  argumentos
- **THEN** el binario SHALL rehusar y NO SHALL abrir nada

#### Scenario: Sin plantilla se dice qué falta

- **WHERE** no hay plantilla de navegador privado ni un navegador reconocido
- **WHEN** se invoca `open-private` con una dirección válida
- **THEN** el binario SHALL decir dónde se configura y NO SHALL abrir nada

### Requirement: El listado de la flota dice el estado conocido

La presentación humana de `fleet` SHALL mostrar, junto a cada configuración, el
último estado de acceso que el daemon conoce, y NO SHALL provocar una comprobación.

#### Scenario: fleet no pregunta a ningún CLI

- **WHEN** se invoca `meltemi fleet` sin haber comprobado nada
- **THEN** ninguna configuración SHALL mostrar un estado afirmado
- **AND** ningún proceso de un CLI oficial SHALL lanzarse
