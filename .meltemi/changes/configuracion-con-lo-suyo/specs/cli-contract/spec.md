# cli-contract — delta

## ADDED Requirements

### Requirement: Verbos para la configuración y su harness

La gramática SHALL ofrecer `configure <configuración>`, que sin banderas imprime el
nodo —acceso, carpeta, reglas que rigen, estado del destino y valores por defecto— y
con `--access`, `--key-env`, `--model`, `--effort`, `--autonomy`, `--mcp-off` y
`--forge-profile` lo cambia por `subscription/set`. `--autonomy` SHALL admitir
`rules`, `manual`, `semi` y `autonomous`, y cualquier otro valor SHALL rehusarse
nombrando los admitidos. `--key-env` SHALL recibir un nombre de variable; el binario
NO SHALL aceptar ni leer una clave por bandera, por entorno propio ni por entrada
estándar.

`harness` SHALL aceptar `--configuration <id>` y, con `--deliver`, SHALL entregar las
reglas a su destino por `harness/deliver`. Sin consentimiento registrado SHALL
rehusar nombrando el archivo, salvo que la invocación traiga `--consent`.

`fleet` SHALL decir el acceso de cada configuración, y el verbo que arranca una
sesión SHALL decir por stderr que una sesión de clave cobra por uso.

#### Scenario: configure sin banderas imprime el nodo

- **WHEN** se invoca `configure <configuración>` sin banderas
- **THEN** la salida SHALL mostrar el acceso, la carpeta, el estado del destino y los
  valores por defecto
- **AND** NO SHALL cambiar nada

#### Scenario: configure rehúsa el modo sin preguntas nombrando los admitidos

- **WHEN** se invoca `configure <configuración> --autonomy full`
- **THEN** el binario SHALL rehusar nombrando los valores admitidos y la razón
- **AND** la configuración SHALL conservar su valor anterior

#### Scenario: fleet dice el acceso de cada configuración

- **WHEN** se invoca `fleet` con una configuración de clave de API declarada
- **THEN** su fila SHALL decir que es de clave y que cobra por uso
- **AND** bajo `--json` SHALL llevar el acceso como campo

#### Scenario: Entregar sin consentimiento no escribe

- **WHEN** se invoca `harness --configuration <id> --deliver` sin consentimiento
  registrado y sin `--consent`
- **THEN** el binario SHALL terminar con el código de error de contrato
- **AND** el mensaje SHALL nombrar el archivo que se escribiría

#### Scenario: Una sesión de clave lo dice al arrancar

- **WHEN** se arranca una sesión desde la CLI con una configuración de clave de API
- **THEN** el binario SHALL decir por stderr que la sesión cobra por uso
