# gui-shell — delta

## ADDED Requirements

### Requirement: Lista de entrega de diseño de la superficie de escritorio

Toda vista nueva o modificada de la superficie de escritorio SHALL cumplir la
lista de entrega de diseño publicada en `docs/ux/lista-de-entrega.md`, y su
cumplimiento SHALL comprobarse de forma automática donde la regla lo permite.

Cada par de color de texto y fondo de la tabla de tokens SHALL alcanzar una
razón de contraste de al menos 4,5:1 para texto normal y de al menos 3:1 para
texto grande, glifos de estado y bordes de control, medida por separado en el
tema claro y en el oscuro.

Toda acción que la superficie ofrezca por arrastre SHALL poder hacerse también
con el teclado y con un solo clic. Todo control accionable con el puntero SHALL
ofrecer un objetivo de al menos 24 × 24 píxeles CSS.

Una superficie flotante NO SHALL tapar el control que tiene el foco del
teclado. Un diálogo modal SHALL recibir el foco al abrirse, retenerlo mientras
está abierto, cerrarse con Escape y devolver el foco al control que lo abrió.

Un aviso de confirmación SHALL retirarse solo, sin tomar el foco. Un aviso de
error SHALL permanecer hasta que su causa se resuelva o el usuario lo descarte.
Un contador del cromo que cambia SHALL anunciarse a la tecnología de asistencia
como una frase completa, sin mover el foco.

Un envío que falla NO SHALL borrar lo que el usuario escribió.

#### Scenario: Cada par de color cumple su contraste en los dos temas

- **WHEN** se evalúa la tabla de tokens de color en el tema claro y en el oscuro
- **THEN** cada par de texto normal y fondo SHALL medir al menos 4,5:1
- **AND** cada par de glifo de estado o borde de control y fondo SHALL medir al
  menos 3:1

#### Scenario: Lo que se arrastra también se hace con el teclado

- **WHEN** la superficie ofrece mover, reordenar o partir algo por arrastre
- **THEN** la misma acción SHALL poder completarse solo con el teclado
- **AND** SHALL poder completarse con clics, sin arrastrar

#### Scenario: Nada flotante tapa el foco

- **WHILE** una bandeja, un aviso o una barra fija está visible
- **WHEN** el foco del teclado llega a un control
- **THEN** ese control SHALL quedar visible entero

#### Scenario: Un error se queda hasta resolverse

- **WHEN** la superficie muestra un aviso de error
- **THEN** el aviso SHALL permanecer hasta que su causa se resuelva o el usuario
  lo descarte
- **AND** un aviso de confirmación SHALL retirarse solo sin tomar el foco

#### Scenario: Un contador vivo se anuncia entero

- **WHEN** cambia la cuenta de sesiones que esperan a una persona
- **THEN** la tecnología de asistencia SHALL recibir una frase que dice qué se
  cuenta y cuánto
- **AND** el foco NO SHALL moverse

#### Scenario: Un envío fallido conserva lo escrito

- **IF** una instrucción no puede entregarse
- **THEN** su texto SHALL seguir disponible para reintentar o editar
