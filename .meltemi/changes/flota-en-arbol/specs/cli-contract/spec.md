# cli-contract — delta

## MODIFIED Requirements

### Requirement: Verbos de vínculo de suscripción

La gramática SHALL ofrecer `link <agente> <nombre…>`,
`rename <identificador> <nombre…>` y `unlink <identificador>`, mapeados a los
métodos de vínculo de suscripción del contrato. El nombre SHALL poder llevar
mayúsculas y espacios, repartido en varias palabras o entre comillas, y MUST viajar
al daemon tal cual se escribió. `link` SHALL aceptar `--id <identificador>` para
fijarlo y `--dry-run` para consultar el que se derivaría sin crear nada. La salida
SHALL nombrar la configuración con su identificador, y la referencia CLI generada
SHALL enumerar los tres verbos.

#### Scenario: link crea con un nombre libre y dice cómo iniciar sesión

- **WHEN** se invoca `link` con un id del catálogo con variable declarada y el
  nombre `Trabajo`
- **THEN** la salida SHALL confirmar la configuración con su nombre y su
  identificador
- **AND** SHALL imprimir cómo se inicia sesión en ella

#### Scenario: Varias palabras forman un solo nombre

- **WHEN** se invoca `link claude-code Cuenta del trabajo`
- **THEN** el nombre que llega al daemon SHALL ser «Cuenta del trabajo»

#### Scenario: link --dry-run no crea nada

- **WHEN** se invoca `link` con `--dry-run`
- **THEN** la salida SHALL decir el identificador que se usaría
- **AND** `fleet` NO SHALL listar una configuración nueva después

#### Scenario: rename cambia el nombre y conserva el identificador

- **WHEN** se invoca `rename trabajo Cliente A`
- **THEN** `fleet` SHALL listar «Cliente A» con el identificador `trabajo`

#### Scenario: unlink de un vínculo manual rehúsa con remedio

- **WHEN** se invoca `unlink` con el nombre de un perfil escrito a mano
- **THEN** el binario SHALL terminar con el código de error de contrato
- **AND** el mensaje SHALL traer el remedio del daemon

## ADDED Requirements

### Requirement: El listado humano de la flota agrupa por agente

La presentación humana de `fleet` SHALL listar cada agente instalado seguido de sus
configuraciones, con su nombre y su identificador, y SHALL reunir los agentes sin
instalar en un grupo final con su remedio. Bajo `--json` y `--yaml` la salida SHALL
seguir siendo la respuesta de `fleet/list`, sin agrupar.

#### Scenario: Las configuraciones se listan bajo su agente

- **WHEN** se invoca `meltemi fleet` con un agente instalado que tiene dos
  configuraciones
- **THEN** la salida SHALL listarlas bajo ese agente, con nombre e identificador
- **AND** los agentes sin instalar SHALL aparecer después, agrupados

#### Scenario: La salida para máquinas no cambia de forma

- **WHEN** se invoca `meltemi fleet --json`
- **THEN** stdout SHALL contener la respuesta de `fleet/list` como un único objeto
