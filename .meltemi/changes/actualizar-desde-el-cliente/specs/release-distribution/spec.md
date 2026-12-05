# release-distribution — delta

## ADDED Requirements

### Requirement: El escritorio de Windows también se publica sin instalador

Cada release SHALL publicar, además del MSI, el ejecutable del escritorio de
Windows sin instalador en `meltemi-desktop-Windows.zip`, cubierto por el mismo
`SHA256SUMS` y la misma atestación que el resto, para que un paquete pueda
construirse a partir de releases publicadas. La publicación SHALL fallar si
falta, como con cualquier otro artefacto requerido. Como no es un instalador, NO
SHALL contar en el presupuesto de los instaladores, y la documentación de
descargas NO SHALL ofrecerlo como forma de instalar el escritorio.

#### Scenario: El zip está en la release, atestiguado

- **WHEN** el pipeline publica una release
- **THEN** SHALL incluir `meltemi-desktop-Windows.zip` con `meltemi-desktop.exe`
- **AND** el `SHA256SUMS` publicado SHALL registrarlo

#### Scenario: Sin el zip no se publica

- **IF** el empaquetado de Windows no produce el zip
- **THEN** la publicación SHALL fallar por artefacto requerido ausente
