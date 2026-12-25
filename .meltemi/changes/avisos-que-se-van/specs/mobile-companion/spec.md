# mobile-companion — delta

## ADDED Requirements

### Requirement: El compañero muestra los avisos y se van solos

El compañero SHALL mostrar los avisos de la superficie —también el vencimiento
de un permiso— en una región flotante bajo su cabecera, que no desplaza la vista
ni cubre el compositor ni la navegación. Cada aviso SHALL retirarse solo al
cumplir la vida elegida en los ajustes del compañero, SHALL poder retirarse
antes, y SHALL detener su plazo mientras se toca. Un aviso que nombra una sesión
SHALL llevar a ella. Los controles de un aviso SHALL medir al menos el objetivo
táctil mínimo. El compañero NO SHALL emitir avisos del sistema por este cambio.

#### Scenario: El vencimiento se ve en el teléfono

- **WHEN** un permiso vence sin decisión mientras el compañero está abierto
- **THEN** el compañero SHALL mostrar un aviso que nombra la sesión

#### Scenario: El aviso se va solo en el teléfono

- **WHERE** la vida elegida es de 10 segundos
- **WHEN** pasan 10 segundos sin tocar el aviso
- **THEN** el aviso SHALL retirarse

#### Scenario: El aviso no tapa dónde se escribe

- **WHEN** llega un aviso con una sesión abierta
- **THEN** NO SHALL cubrir su compositor ni la navegación inferior

#### Scenario: Tocar el aviso abre la sesión

- **WHEN** la persona toca un aviso que nombra una sesión
- **THEN** el compañero SHALL abrir esa sesión
