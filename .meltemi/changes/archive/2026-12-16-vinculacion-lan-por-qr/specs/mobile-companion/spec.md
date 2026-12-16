## ADDED Requirements

### Requirement: Vinculación local por QR con aprobación en el IDE

El IDE SHALL ofrecer un QR temporal de un solo uso para vincular Android en la LAN. Android SHALL comprobar la identidad SSH del IDE a partir de la invitación y SHALL demostrar la posesión de su propia clave. Antes de autorizar esa clave, el IDE SHALL presentar una confirmación explícita con un código de comparación visible también en el teléfono. Una solicitud pendiente SHALL carecer de acceso al puente del daemon. La aplicación SHALL conservar la vía manual y los vínculos previos.

#### Scenario: Escanear y confirmar en la misma red

- **WHEN** Android escanea el QR vigente del IDE y la persona confirma tras comparar los códigos
- **THEN** el IDE autoriza la clave de ese teléfono y Android abre el puente por SSH sin copiar claves ni invitaciones
- **AND** tras volver al primer plano se recuperan las sesiones con el vínculo guardado

#### Scenario: La aprobación pertenece a la solicitud visible

- **WHEN** existe una solicitud pendiente y llega otra desde una clave distinta
- **THEN** el IDE no cambia la clave que corresponde al código mostrado y ninguna solicitud abre el puente antes de aprobarse

#### Scenario: La invitación pierde vigencia

- **WHEN** vence la invitación, se cancela el vínculo o se presenta de nuevo una invitación consumida
- **THEN** el IDE rechaza la solicitud y conserva el vínculo previo

#### Scenario: El teléfono reconoce que cambió la clave del IDE

- **WHEN** un QR para un equipo ya vinculado presenta una clave SSH distinta
- **THEN** Android detiene la conexión y conserva la huella guardada hasta una confirmación explícita del cambio

#### Scenario: La cámara no está disponible

- **WHEN** la cámara no existe o se deniega su permiso
- **THEN** Android ofrece la vía manual sin perder los vínculos guardados ni requerir una cuenta
