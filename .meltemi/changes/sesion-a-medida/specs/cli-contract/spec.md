# cli-contract — delta

## ADDED Requirements

### Requirement: Banderas y verbos para lo que lleva una sesión

Los verbos que arrancan o continúan una sesión SHALL aceptar `--mcp <nombres>`, con
`none` para ninguno, `--agent-mcp off` para dejar fuera los servidores propios del
agente, y `--skill <id>`, repetible. Un nombre desconocido o sin aceptar SHALL
rehusar nombrando los válidos; NO SHALL arrancar con otra lista.

La gramática SHALL ofrecer `equip <conversación>`, que sin banderas imprime con qué
corre —cada pieza con su origen y su estado— por `session/equipment`, y con las
mismas banderas lo cambia por `session/set-equipment` y dice cuándo rige cada cambio.
SHALL ofrecer `mcp [raíz]`, que lista los servidores con su origen, su comando y si
están aceptados, por `mcp/list`; `mcp accept <nombre>`, que muestra el comando entero
y pide confirmación antes de aceptar, o la da por hecha con `--yes`; y `mcp forget
<nombre>`. SHALL ofrecer `skills [raíz] --agent <configuración>`, que lista las skills
en disco con su origen y quién las carga, por `skills/list`.

La salida SHALL respetar la disciplina vigente: legible por defecto, estructurada
bajo `--json`, y NO SHALL imprimir el valor de variable alguna.

#### Scenario: session --mcp entrega solo los nombrados

- **WHEN** se invoca `session "<instrucción>" --mcp github`
- **THEN** la sesión SHALL arrancar con ese servidor y sin los demás declarados

#### Scenario: Un servidor desconocido rehúsa con los válidos

- **WHEN** se invoca `session "<instrucción>" --mcp inexistente`
- **THEN** el binario SHALL terminar con el código de error de contrato
- **AND** el mensaje SHALL nombrar los servidores válidos

#### Scenario: equip sin banderas imprime con qué corre

- **WHEN** se invoca `equip <conversación>` sin banderas
- **THEN** la salida SHALL listar servidores y skills con su origen y su estado
- **AND** NO SHALL cambiar nada

#### Scenario: equip con banderas dice cuándo rige

- **WHEN** se invoca `equip <conversación> --mcp github` sobre una sesión viva
- **THEN** la salida SHALL decir que el cambio rige al retomar

#### Scenario: mcp accept muestra el comando antes de aceptar

- **WHEN** se invoca `mcp accept <nombre>` sin `--yes` en un terminal
- **THEN** el binario SHALL mostrar el comando entero y pedir confirmación
- **AND** sin confirmación el servidor SHALL seguir sin aceptar

#### Scenario: mcp no imprime valores de entorno

- **WHEN** se invoca `mcp` con un servidor que recibe una variable
- **THEN** la salida SHALL nombrar la variable
- **AND** NO SHALL imprimir su valor

#### Scenario: skills lista con su origen

- **WHEN** se invoca `skills --agent <configuración>` en un proyecto con una skill propia
- **THEN** la salida SHALL listarla con su origen y con quién la carga
