# gui-shell — delta

## REMOVED Requirements

### Requirement: Avisos transitorios y avisos que se quedan

**Reason**: obligaba a que un aviso de advertencia o de error permaneciera hasta
que alguien lo cerrara, sin plazo posible. El mantenedor pidió lo contrario el 19
de diciembre de 2026: todo aviso se cierra solo.
**Migration**: lo sustituyen «Todo aviso flota en una esquina y se va solo» y «Lo
que se fue queda en la bandeja de avisos». La obligación de que un vencimiento o
un error no se descarte en silencio se conserva en la bandeja, donde sigue como no
visto hasta que se mira.

## ADDED Requirements

### Requirement: Todo aviso flota en una esquina y se va solo

Los avisos SHALL mostrarse en una región flotante en una esquina de la ventana,
fuera del flujo de la vista: su llegada y su salida NO SHALL cambiar la posición
de ningún otro elemento. La esquina SHALL ser la inferior derecha o la superior
derecha, a elección de la persona, con la inferior derecha por defecto. En la
esquina inferior, la región SHALL quedar por encima del compositor de la sesión
visible y de la barra de estado, y en ninguna esquina SHALL cubrir el compositor
ni las opciones de un permiso que espera.

Todo aviso SHALL retirarse solo al cumplir su vida, sea cual sea su consecuencia,
y SHALL poder retirarse antes con su control. La vida SHALL ser de 10, 15 o 20
segundos, a elección, con 10 por defecto, y SHALL poder desactivarse para que un
aviso permanezca hasta que la persona lo cierre. La confirmación de algo que la
persona acaba de hacer SHALL retirarse tras un plazo breve y fijo. Mientras el
puntero o el foco estén sobre un aviso, el plazo de todos los visibles SHALL
detenerse, y al salir SHALL reiniciarse.

La región SHALL mostrar tres avisos como máximo, y el resto SHALL contarse en un
control que abre la bandeja de avisos. Un aviso NO SHALL tomar el foco, y SHALL
decir su consecuencia con icono y palabra, no solo con color.

#### Scenario: Un aviso no mueve la vista

- **WHEN** un aviso aparece o se retira
- **THEN** ningún otro elemento de la ventana SHALL cambiar de posición

#### Scenario: El error también se va

- **WHERE** la vida configurada es de 10 segundos
- **WHEN** una operación falla y pasan 10 segundos sin que nadie toque el aviso
- **THEN** el aviso SHALL retirarse de la esquina

#### Scenario: La vida se elige

- **WHEN** la persona elige 20 segundos
- **THEN** un aviso que no confirma una acción SHALL permanecer 20 segundos

#### Scenario: Quien lo necesita quita el límite

- **WHEN** la persona elige que los avisos duren hasta que los cierre
- **THEN** un aviso SHALL permanecer hasta que la persona lo retire

#### Scenario: Nada desaparece bajo la mano que iba a leerlo

- **WHILE** el puntero o el foco están sobre un aviso
- **THEN** el plazo de todos los avisos visibles SHALL detenerse
- **AND** al salir SHALL reiniciarse

#### Scenario: Abajo a la derecha no tapa el compositor

- **WHERE** la esquina elegida es la inferior derecha
- **WHEN** un aviso se muestra con una sesión al frente
- **THEN** NO SHALL cubrir su compositor ni las opciones de un permiso que espera

#### Scenario: El cuarto aviso se cuenta

- **WHEN** hay cuatro avisos sin retirar
- **THEN** la región SHALL mostrar tres
- **AND** SHALL ofrecer un control con el resto que abre la bandeja de avisos

#### Scenario: El aviso no quita el foco

- **WHILE** la persona escribe en el compositor
- **WHEN** llega un aviso
- **THEN** el foco SHALL seguir en el compositor

### Requirement: Lo que se fue queda en la bandeja de avisos

La barra de estado SHALL ofrecer una bandeja de avisos con el número de los no
vistos. La bandeja SHALL listar los avisos de la ejecución en curso, del más
reciente al más antiguo y con un tope, cada uno con su consecuencia en icono y
palabra, su texto, su hora relativa y un acceso a lo que nombra cuando nombra
algo. Un aviso SHALL pasar a visto al abrir la bandeja o al visitar lo que
nombra. Un vencimiento, un fallo o un error NO SHALL pasar a visto por haberse
retirado de la esquina. La persona SHALL poder vaciar los vistos, y lo no visto
NO SHALL vaciarse sin verlo.

#### Scenario: El aviso que se fue sigue en la bandeja

- **WHEN** un aviso de error cumple su vida y se retira de la esquina
- **THEN** la bandeja SHALL listarlo como no visto
- **AND** la barra de estado SHALL contarlo

#### Scenario: Abrir la bandeja lo da por visto

- **WHEN** la persona abre la bandeja
- **THEN** la cuenta de no vistos de la barra de estado SHALL quedar en cero

#### Scenario: Desde la bandeja se va a lo que nombra

- **WHEN** la persona activa el acceso de un aviso que nombra una sesión
- **THEN** la superficie SHALL abrir esa sesión

#### Scenario: Vaciar no borra lo que nadie vio

- **WHERE** la bandeja se cerró con avisos no vistos
- **WHEN** llega otro aviso y la persona vacía los vistos sin abrir el nuevo
- **THEN** el aviso nuevo SHALL seguir en la bandeja

### Requirement: Un aviso lleva a lo que espera

Un aviso que nombra una sesión SHALL llevar a ella al activarlo, y si la sesión
espera una decisión SHALL dejar el foco en la pregunta. El aviso NO SHALL
ofrecer decidir un permiso: la decisión se toma donde se ve lo que se aprueba.
WHEN un turno termina en una sesión que no está a la vista, la superficie SHALL
avisarlo.

#### Scenario: Ir a responder deja el foco en la pregunta

- **WHEN** la persona activa un aviso de una sesión que espera una decisión
- **THEN** la superficie SHALL abrir esa sesión con el foco en la pregunta

#### Scenario: El aviso no decide

- **WHEN** se muestra un aviso de un permiso que espera
- **THEN** NO SHALL ofrecer permitir ni rechazar

#### Scenario: Un turno que termina fuera de la vista avisa

- **WHEN** termina el turno de una sesión que no está a la vista
- **THEN** la superficie SHALL mostrar un aviso que la nombra y lleva a ella

#### Scenario: Un turno que termina a la vista no avisa

- **WHEN** termina el turno de la sesión que la persona está mirando
- **THEN** la superficie NO SHALL mostrar un aviso por ello

### Requirement: Los avisos se configuran y se prueban

Ajustes SHALL ofrecer dónde aparecen los avisos, cuánto duran, por dónde avisa
la aplicación cuando no está al frente y qué clases avisan, y SHALL ofrecer un
aviso de prueba que use lo elegido. La elección SHALL regir desde el aviso
siguiente y SHALL conservarse entre arranques. WHERE el sistema impide entregar
sus notificaciones, Ajustes SHALL decirlo con su remedio. El aviso de que algo
espera una decisión NO SHALL poder apagarse dentro de la ventana.

#### Scenario: Cambiar la esquina rige en el siguiente aviso

- **WHEN** la persona elige arriba a la derecha y pulsa el aviso de prueba
- **THEN** el aviso SHALL aparecer arriba a la derecha

#### Scenario: La elección vuelve al arrancar

- **WHERE** la persona eligió 20 segundos
- **WHEN** la aplicación se cierra y se abre
- **THEN** la vida del aviso SHALL ser de 20 segundos

#### Scenario: El bloqueo del sistema se dice

- **WHERE** el sistema tiene bloqueadas las notificaciones de la aplicación
- **WHEN** la persona abre los ajustes de avisos
- **THEN** SHALL leer que están bloqueadas y cómo activarlas

## MODIFIED Requirements

### Requirement: Bandeja de permisos y prioridad de señales
La GUI SHALL mostrar un indicador de la bandeja de permisos siempre visible con
símbolo, contador y palabra, y una bandeja donde atender las peticiones. El
orden de prioridad de señales MUST ser: daemon caído por encima de permiso
pendiente, y ambos por encima de error o fin inesperado de sesión y del
streaming silencioso. Toda auto-denegación por vencimiento (`permission/timeout`)
MUST superficializarse con un aviso que no se descarta en silencio: al retirarse
de la esquina SHALL quedar en la bandeja de avisos como no visto hasta que la
persona lo vea.

#### Scenario: Atender un permiso pendiente
- **WHEN** el usuario activa el indicador de permisos
- **THEN** la bandeja SHALL abrirse con una petición pendiente enfocada

#### Scenario: Vencimiento anunciado
- **WHEN** una petición vence y el daemon la deniega por plazo
- **THEN** la GUI SHALL mostrar un aviso etiquetado con la sesión y la operación
- **AND** al cumplir su vida SHALL conservarlo en la bandeja de avisos como no visto

#### Scenario: Orden de prioridad de señales
- **WHEN** coinciden daemon caído, permiso pendiente y streaming de sesión
- **THEN** la GUI SHALL superficializar primero la caída del daemon y después el permiso pendiente

### Requirement: Avisos con memoria acotada y banner accionable
Los avisos SHALL llevar marca temporal relativa y un tope visible —los
excedentes colapsan a un contador que abre la bandeja de avisos, donde se
consultan completos—, y el banner de daemon inalcanzable SHALL ofrecer
"reintentar ahora" y "copiar diagnóstico" (estado, endpoint y detalle) además
del reintento automático. El banner NO SHALL tener vida: permanece mientras el
daemon siga inalcanzable.

#### Scenario: Overflow de avisos colapsa con historial
- **WHEN** los avisos superan el tope visible
- **THEN** los anteriores SHALL colapsar a un contador
- **AND** SHALL poder consultarse completos desde ese control

#### Scenario: Copiar el diagnóstico de conexión
- **WHEN** el usuario activa "copiar diagnóstico" en el banner
- **THEN** el portapapeles SHALL recibir estado, endpoint y detalle del fallo

#### Scenario: El banner de conexión no caduca
- **WHILE** el daemon sigue inalcanzable
- **THEN** el banner SHALL permanecer visible

### Requirement: Lienzo completo del shell
La columna central del shell SHALL repartir el alto de la ventana entre sus
barras (banner de daemon y barra superior) a su altura natural y la vista
enrutada, que SHALL ocupar todo el resto hasta la barra de estado anclada al
borde inferior, con independencia de cuántas barras condicionales estén
presentes. Los avisos NO SHALL ocupar alto de esa columna. Ninguna fila de los
árboles o listas del shell SHALL renderizarse por debajo de su altura de línea.

#### Scenario: La vista ocupa el alto disponible
- **WHEN** el shell se renderiza con el daemon conectado y con avisos activos
- **THEN** la vista enrutada SHALL extenderse hasta la barra de estado
- **AND** la barra de estado SHALL quedar anclada al borde inferior de la ventana

#### Scenario: Filas del árbol sin recorte
- **WHEN** el árbol del proyecto renderiza más filas de las que caben en su panel
- **THEN** cada fila SHALL conservar al menos su altura de línea
- **AND** el excedente SHALL desplazarse con scroll, nunca comprimirse

### Requirement: Pedir y decidir un permiso no deja avisos

La llegada de un permiso y su decisión NO SHALL producir avisos mientras su
sesión está a la vista: su lugar es la conversación, la bandeja y el contador.
WHERE la sesión no está a la vista, la superficie SHALL mostrar un solo aviso
por sesión, que se renueva con la cuenta de lo que espera y NO SHALL apilarse.
La llamada de atención del sistema operativo SHALL conservarse. Un permiso que
vence SHALL avisar, nombrando la sesión por su título.

#### Scenario: Doce permisos no apilan nada

- **WHEN** una sesión a la vista pide varios permisos y se deciden uno a uno
- **THEN** la superficie NO SHALL mostrar avisos por ellos

#### Scenario: Doce permisos fuera de la vista son un aviso

- **WHEN** una sesión que no está a la vista pide doce permisos
- **THEN** la superficie SHALL mostrar un solo aviso de esa sesión, con su cuenta

#### Scenario: El vencimiento nombra la sesión

- **WHEN** un permiso vence sin decisión
- **THEN** el aviso SHALL decir el título de la sesión y NO SHALL decir su
  identificador si tiene título

### Requirement: El escritorio avisa de versiones nuevas y las aplica

Cuando hay versiones nuevas de lo instalado que se aplican desde la app, el
escritorio SHALL decirlo en un aviso flotante que no desplace la vista ni tape el
compositor de una sesión, con una línea por pieza con su versión instalada y la
nueva, y con un acceso a sus novedades. El aviso SHALL seguir la esquina y la
vida de los demás avisos. Desde el aviso el usuario SHALL poder actualizar o dejarlo para más tarde;
un aviso dejado para más tarde, o retirado al cumplir su vida, NO SHALL volver a abrirse solo hasta que aparezca otra
versión, y mientras siga pendiente SHALL quedar a mano en la barra de estado. La
franja superior NO SHALL llevar un control permanente de actualización. Ajustes SHALL
ofrecer la lista completa —también lo que se actualiza por un gestor, con su
comando, y lo que se actualiza solo—, la consulta manual y el interruptor que
apaga la consulta automática. La webview NO SHALL hacer peticiones de red para
nada de esto.

#### Scenario: El aviso dice qué y cómo

- **WHEN** hay versiones nuevas de lo instalado que se aplican desde la app
- **THEN** el escritorio SHALL mostrar una línea por pieza con su versión instalada y la nueva
- **AND** SHALL ofrecer actualizar, ver las novedades y dejarlo para más tarde

#### Scenario: El aviso no mueve la vista

- **WHEN** el aviso aparece o desaparece
- **THEN** ningún otro elemento de la ventana SHALL cambiar de posición

#### Scenario: El aviso no tapa dónde se escribe ni se decide

- **WHEN** el aviso se muestra con una sesión al frente
- **THEN** NO SHALL cubrir su compositor ni las opciones de un permiso que espera

#### Scenario: Descartado no vuelve con la misma versión

- **WHEN** el usuario deja el aviso para más tarde y la siguiente consulta encuentra las mismas versiones
- **THEN** el escritorio NO SHALL volver a abrirlo solo

#### Scenario: Irse solo cuenta como más tarde

- **WHEN** el aviso de versión cumple su vida sin que nadie lo toque
- **THEN** SHALL retirarse de la esquina y quedar en la barra de estado
- **AND** NO SHALL volver a abrirse solo con las mismas versiones

#### Scenario: Lo pendiente queda en la barra de estado

- **WHILE** hay una versión nueva que se aplica desde la app y la tarjeta está cerrada
- **THEN** la barra de estado SHALL decirlo con palabras
- **AND** activarlo SHALL volver a abrir la tarjeta
