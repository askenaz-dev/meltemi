# tui-shell — delta

## ADDED Requirements

### Requirement: El terminal dice cuándo la carpeta del proyecto está protegida

WHEN el shell abre un proyecto que el daemon declara dentro de una carpeta
protegida, con un agente detectado que no figura como permitido, SHALL avisar con el
nombre del proyecto y el del agente, y SHALL nombrar la orden de la paleta que
muestra el diagnóstico. La conversación SHALL mostrar, bajo una escritura fallida
que el registro acompaña de su causa probable, esa causa con la carpeta y el
ejecutable, sin sustituir el motivo del agente. Las dos SHALL usar símbolo con
gemelo ASCII y palabra. El shell NO SHALL ofrecer ninguna orden que cambie la
protección.

#### Scenario: El shell avisa al abrir un proyecto protegido
- **WHEN** el shell abre un proyecto que el daemon declara protegido con un agente sin permitir
- **THEN** SHALL avisar con el proyecto y el agente y nombrar `doctor`

#### Scenario: La conversación del terminal dice la causa probable
- **WHEN** el registro acompaña una escritura fallida de su causa probable
- **THEN** la conversación SHALL mostrar el motivo del agente y, debajo, la causa probable
