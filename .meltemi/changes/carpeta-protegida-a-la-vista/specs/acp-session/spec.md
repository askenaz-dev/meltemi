# acp-session — delta

## ADDED Requirements

### Requirement: El registro anota la causa probable de una escritura que falla en una carpeta protegida

WHEN una llamada de edición, de borrado o de traslado termina en fallo, alguna de
sus rutas queda dentro de una carpeta que el sistema protege contra las escrituras
de aplicaciones no permitidas, y el ejecutable del agente no figura como permitido
o no se puede saber, el daemon SHALL anotar en el registro de la sesión, a
continuación del fallo, un evento con el identificador de la llamada, la carpeta
protegida, el ejecutable y cuál de los dos casos es. SHALL leer el ajuste en ese
momento. NO SHALL anotarlo para una llamada que trae un comando, para una ruta
fuera de esas carpetas, ni cuando el ejecutable figura como permitido. NO SHALL
alterar el resultado de la llamada ni el motivo que el agente dio. En un sistema
sin esa protección NO SHALL anotar nada.

#### Scenario: Una escritura que falla en una carpeta protegida lleva su causa probable
- **WHERE** el acceso controlado a carpetas bloquea y el ejecutable del agente no figura como permitido
- **WHEN** el agente intenta escribir un archivo de un proyecto dentro de Documentos y la llamada falla
- **THEN** el registro SHALL contener, tras el fallo, el evento con el identificador de esa llamada, la carpeta y el ejecutable
- **AND** el fallo SHALL conservar el motivo que dio el agente

#### Scenario: Un fallo en otra carpeta no se atribuye a la protección
- **WHEN** una escritura falla en un proyecto fuera de toda carpeta protegida
- **THEN** el registro NO SHALL contener el evento

#### Scenario: Con el ejecutable permitido no se anota nada
- **WHERE** el ejecutable del agente figura entre las aplicaciones permitidas
- **WHEN** una escritura falla dentro de una carpeta protegida
- **THEN** el registro NO SHALL contener el evento

#### Scenario: Un comando que falla no recibe la explicación
- **WHEN** un comando del agente termina en fallo dentro de una carpeta protegida
- **THEN** el registro NO SHALL contener el evento
