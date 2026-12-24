# gui-shell — delta

## ADDED Requirements

### Requirement: La carpeta protegida se dice al abrir el proyecto y junto al fallo

WHEN la persona abre un proyecto que el daemon declara dentro de una carpeta
protegida, con un agente detectado que no figura como permitido, la superficie
SHALL avisar con el nombre del proyecto y el del agente, y el aviso SHALL llevar al
diagnóstico. SHALL hacerlo una vez por proyecto y arranque.

En la conversación, la fila de una escritura fallida que el registro acompaña de su
causa probable SHALL mostrarla bajo el motivo que dio el agente, sin sustituirlo,
con la carpeta y el ejecutable, y SHALL llevar al diagnóstico. El texto SHALL decir
que es probable y NO SHALL afirmar el bloqueo. El diagnóstico SHALL permitir copiar
la ruta del ejecutable.

La superficie NO SHALL ofrecer ningún control que cambie la protección o permita la
aplicación por la persona, y ningún texto SHALL recomendar desactivarla. WHERE el
daemon no declara nada, la superficie NO SHALL mostrar nada sobre ello.

#### Scenario: Abrir un proyecto en una carpeta protegida avisa una vez
- **WHEN** la persona abre un proyecto que el daemon declara protegido con un agente sin permitir
- **THEN** la superficie SHALL avisar con el proyecto y el agente, y llevar al diagnóstico
- **AND** abrirlo otra vez en el mismo arranque NO SHALL avisar de nuevo

#### Scenario: El fallo conserva el motivo del agente y añade la causa probable
- **WHEN** el registro acompaña una escritura fallida de su causa probable
- **THEN** la fila SHALL decir el motivo del agente y, debajo, la carpeta protegida y el ejecutable como causa probable

#### Scenario: Ningún control cambia la protección
- **WHEN** se recorren el aviso, la fila del fallo y el diagnóstico
- **THEN** ninguno SHALL ofrecer permitir la aplicación ni desactivar la protección
- **AND** el diagnóstico SHALL ofrecer copiar la ruta del ejecutable

#### Scenario: Sin protección no se muestra nada
- **WHEN** el daemon corre en macOS o Linux, o el proyecto está fuera de toda carpeta protegida
- **THEN** la superficie NO SHALL mostrar aviso ni línea alguna sobre carpetas protegidas
