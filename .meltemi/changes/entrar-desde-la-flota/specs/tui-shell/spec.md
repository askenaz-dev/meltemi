# tui-shell — delta

## ADDED Requirements

### Requirement: Iniciar sesión desde el shell

El shell SHALL ofrecer desde la paleta iniciar sesión en una configuración, con su
variante en ventana privada, y comprobar su estado. Al iniciarla SHALL ceder la
terminal al CLI oficial y SHALL recuperarla cuando termina, sin leer ni guardar lo
que el CLI escribió; después SHALL mostrar el estado. La vista Flota SHALL mostrar
el último estado conocido de cada configuración con glifo y palabra, con gemelo
ASCII. WHERE el daemon es de otro equipo, SHALL mostrar el comando y NO SHALL
ejecutarlo.

#### Scenario: La paleta inicia sesión y el shell vuelve

- **WHEN** el usuario invoca iniciar sesión en una configuración desde la paleta
- **THEN** el CLI oficial SHALL correr en la misma terminal
- **AND** al terminar, el shell SHALL volver a su vista con el estado de esa
  configuración

#### Scenario: El estado se lee sin color ni Unicode

- **WHEN** el shell corre bajo presentación ASCII
- **THEN** cada estado de acceso SHALL conservar su palabra y su gemelo ASCII

#### Scenario: Con un daemon remoto solo se muestra el comando

- **WHERE** el shell habla con el daemon de otro equipo
- **WHEN** el usuario invoca iniciar sesión
- **THEN** el aviso SHALL traer la línea para ejecutar allí
- **AND** el shell NO SHALL ceder la terminal a ningún proceso
