# attention-notices — delta

## MODIFIED Requirements

### Requirement: Las superficies piden atención cuando se espera a una persona

Una superficie SHALL pedir la atención del sistema cuando una petición de
permiso queda esperando una decisión humana, cuando una compuerta del método
queda esperando, cuando termina un turno y cuando una sesión termina o se
interrumpe. La petición SHALL hacerse en la **transición**, nunca por repintado,
y varias transiciones seguidas de lo mismo SHALL colapsar en una sola petición
con su recuento.

La superficie de escritorio SHALL pedir atención **solo cuando no tiene el
foco**: con la ventana al frente, la bandeja y los estados que ya se muestran
son el aviso, y pedir las dos cosas a la vez es pedirla en vano. Al recuperar
el foco, la petición SHALL retirarse en las plataformas que la mantienen.

#### Scenario: Se pide atención cuando un permiso queda esperando

- **WHEN** una petición de permiso queda esperando una decisión humana
- **AND** la ventana no tiene el foco
- **THEN** la superficie SHALL pedir la atención del sistema

#### Scenario: Con la ventana al frente no se pide atención

- **WHILE** la ventana tiene el foco
- **THEN** NO SHALL pedirse atención del sistema

#### Scenario: Una compuerta que espera pide atención

- **WHEN** una compuerta del método queda esperando una decisión
- **AND** la ventana no tiene el foco
- **THEN** la superficie SHALL pedir la atención del sistema

#### Scenario: Una sesión que termina pide atención

- **WHEN** una sesión termina o se interrumpe
- **AND** la ventana no tiene el foco
- **THEN** la superficie SHALL pedir la atención del sistema

#### Scenario: Un turno que termina pide atención

- **WHEN** termina un turno y la sesión queda lista para la siguiente instrucción
- **AND** la ventana no tiene el foco
- **THEN** la superficie SHALL pedir la atención del sistema

#### Scenario: Lo mismo no se pide dos veces

- **WHEN** varias transiciones del mismo motivo ocurren seguidas
- **THEN** SHALL pedirse atención una sola vez, con su recuento

### Requirement: La superficie notifica, y jamás finge que avisó

Además de pedir atención, la superficie de escritorio SHALL avisar fuera de su
ventana en los mismos momentos y bajo la misma regla de foco, por el medio que
la persona eligió: una ventana emergente propia, la notificación del sistema, o
ninguno. WHERE el medio es la notificación del sistema, su permiso SHALL
solicitarse ante el primer aviso real y no al arrancar. Cuando el medio elegido
no puede entregar avisos —permiso denegado, ausencia del servicio que los
muestra, o un sistema que no deja colocar la ventana— la superficie SHALL
declararlo con su remedio y NO SHALL comportarse como si hubiera avisado. El
aviso SHALL poder desactivarse, entero y por clase.

#### Scenario: El permiso se pide cuando hay algo que decir

- **WHERE** el medio elegido es la notificación del sistema
- **WHEN** llega el primer momento que merece aviso
- **THEN** SHALL solicitarse el permiso del sistema
- **AND** NO SHALL solicitarse durante el arranque

#### Scenario: Sin permiso, se dice y no se finge

- **WHEN** el medio elegido no puede entregar avisos
- **THEN** la superficie SHALL declararlo con su remedio
- **AND** NO SHALL registrar el aviso como emitido

#### Scenario: El aviso se puede apagar

- **WHEN** el usuario desactiva los avisos
- **THEN** NO SHALL emitirse ninguno
- **AND** la petición de atención SHALL seguir su propia regla

#### Scenario: Una clase apagada no avisa

- **WHERE** la persona apagó el aviso de turno terminado
- **WHEN** termina un turno con la ventana sin foco
- **THEN** NO SHALL emitirse aviso por él
- **AND** un permiso que espera SHALL seguir avisando

## ADDED Requirements

### Requirement: La ventana emergente del escritorio se va sola y lleva a la sesión

WHERE el medio elegido es la ventana emergente propia, la superficie de
escritorio SHALL mostrar el aviso en una ventana pequeña en la esquina elegida
de la pantalla, dentro del área de trabajo del monitor en que está su ventana
principal. Esa ventana NO SHALL tomar el foco de la aplicación que la persona
esté usando. SHALL vivir lo mismo que un aviso de dentro de la ventana,
detenerse mientras el puntero esté sobre ella, y cerrarse sola. Activarla SHALL
traer la aplicación al frente y abrir la sesión que nombra; SHALL poder cerrarse
sin activarla. NO SHALL ofrecer decidir un permiso. Al recuperar el foco la
ventana principal, la emergente SHALL cerrarse.

Varios avisos SHALL compartir una sola ventana emergente, con tres visibles como
máximo, y una sesión SHALL tener un solo aviso, que se renueva con su cuenta.

#### Scenario: La ventana emergente no roba el foco

- **WHILE** la persona escribe en otra aplicación
- **WHEN** aparece la ventana emergente
- **THEN** el foco SHALL seguir en la aplicación en que escribía

#### Scenario: Se cierra sola

- **WHERE** la vida configurada es de 10 segundos
- **WHEN** pasan 10 segundos sin que el puntero pase sobre ella
- **THEN** la ventana emergente SHALL cerrarse

#### Scenario: Pulsarla trae la sesión

- **WHEN** la persona activa la ventana emergente de una sesión que espera
- **THEN** la aplicación SHALL pasar al frente con esa sesión abierta y el foco en la pregunta

#### Scenario: Aparece en la esquina elegida

- **WHERE** la persona eligió arriba a la derecha
- **WHEN** aparece la ventana emergente
- **THEN** SHALL quedar en la esquina superior derecha del área de trabajo del monitor

#### Scenario: Doce permisos, una ventana

- **WHEN** una sesión pide doce permisos con la aplicación en segundo plano
- **THEN** SHALL mostrarse un solo aviso de esa sesión, con su cuenta

#### Scenario: Donde no se puede colocar, se usa la del sistema

- **WHERE** el sistema no deja a una aplicación colocar su ventana
- **WHEN** llega un momento que merece aviso
- **THEN** la superficie SHALL usar la notificación del sistema
- **AND** Ajustes SHALL decir que ahí la esquina y la vida las decide el sistema
