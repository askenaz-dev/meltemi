## ADDED Requirements

### Requirement: A1 Inicio de Codex con identidad propia

El adaptador SHALL aislar la identidad heredada del proceso padre sin cambiar el entorno global ni flexibilizar la conformidad por versión.

#### Scenario: Saludo heredado de Codex Desktop

- **WHEN** el padre incluye CODEX_INTERNAL_ORIGINATOR_OVERRIDE y se inicia el CLI oficial
- **THEN** sólo el hijo de Codex SHALL omitir la variable y anunciar una identidad admitida.
- **AND** el padre y otros agentes SHALL conservar su entorno.

#### Scenario: Proveedor desconocido o versión discordante

- **WHEN** el saludo continúa siendo ilegible o el hilo declara otra versión
- **THEN** el adaptador SHALL rechazar el inicio con causa y remedio y cerrar el proceso hijo.

### Requirement: A2 Diagnóstico del arranque de Claude Code

La integración SHALL diferenciar los errores de arranque, apertura ACP y primer turno sin acceder a credenciales del proveedor.

#### Scenario: Fallo de lanzamiento

- **WHEN** el ejecutable falta, una opción es incompatible o el CLI pide autenticación
- **THEN** Meltemi SHALL identificar el paso fallido y ofrecer la acción adecuada en el CLI oficial o en la configuración.

#### Scenario: Pérdida del proceso durante el turno

- **WHEN** Claude deja de responder y se cancela el turno con o sin Forge
- **THEN** el adaptador SHALL finalizar los procesos que inició, conservar el registro y comunicar la interrupción.

### Requirement: A3 Modelo y esfuerzo de lanzamiento

Cada adaptador SHALL enviar sólo las opciones declaradas y compatibles por una vía documentada.

#### Scenario: Opciones independientes

- **WHEN** se solicita sólo esfuerzo, sólo modelo o ambos en una versión compatible
- **THEN** Claude Code y Codex SHALL recibir cada opción solicitada en la etapa que admite su CLI.

#### Scenario: Valores heredados

- **WHEN** no se declara una opción ni en la sesión ni en el perfil
- **THEN** Meltemi SHALL omitirla y respetar el valor del proveedor.

### Requirement: A4 Catálogo y configuración de Codex entre turnos

Codex SHALL publicar las opciones disponibles por ACP y validar el esfuerzo para el modelo elegido.

#### Scenario: Cambio válido

- **WHEN** el usuario cambia el modelo entre turnos y el esfuerzo anterior no es compatible
- **THEN** el adaptador SHALL confirmar el modelo y un esfuerzo compatible y aplicar el par al turno siguiente.

#### Scenario: Rechazo de valor

- **WHEN** se solicita un nivel no admitido
- **THEN** el adaptador SHALL conservar la última selección confirmada y devolver el motivo.

#### Scenario: Catálogo no disponible

- **WHEN** el catálogo tarda más de dos segundos, falta o excluye el modelo actual
- **THEN** la sesión SHALL poder continuar con su modelo efectivo sin inventar niveles de esfuerzo.
