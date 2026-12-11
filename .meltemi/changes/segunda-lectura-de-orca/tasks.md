# Tareas — segunda-lectura-de-orca

Paraguas: cada bloque desde el 3 es una change propia, con sus artefactos, su
rama y su PR; se marca aquí cuando se archiva. Un commit atómico por tarea, con
referencia `(<change> <tarea>)` y sin trailers de co-autoría. El orden entre
bloques es el de la decisión D8 del design.

## 1. Este paraguas

- [x] 1.1 El informe `docs/research/comparativo-orca-2026-12-11.md`: lo medido
  con REA en los artefactos de Orca y en la v0.2.42 propia, las brechas
  verificadas contra el árbol, lo que no se copia y la lente de diseño
- [x] 1.2 Una `proposal.md` por cada una de las catorce changes nuevas
- [x] 1.3 El orden declarado en `docs/plan-de-cambios.md` («Orden de abordaje
  tras la segunda lectura de Orca»)

## 2. Del propietario

- [ ] 2.1 *(propietario)* Solicitar la firma de Windows a SignPath Foundation, o
  decidir otro proveedor (`firma-de-plataforma` D4; el informe trae la evidencia
  de que Orca firma así)
- [ ] 2.2 *(propietario)* Confirmar el orden de D8 o anotar la desviación en
  `docs/plan-de-cambios.md`

## 3. `release-endurecida` (1º, rápida)

- [ ] 3.1 Control Flow Guard habilitado en los binarios de Windows, con la
  medición de tamaño y de arranque contra los presupuestos de huella
- [ ] 3.2 La lista de dependencias embarcada en cada binario y un SBOM como
  recurso de la release
- [ ] 3.3 La decisión sobre los símbolos de Linux y el nombre del PDB, escrita y
  aplicada
- [ ] 3.4 Una guarda en la verificación de la release que falla si ASLR, NX,
  CFG, PIE o RELRO retroceden
- [ ] 3.5 El informe de la auditoría en `docs/qa/`

## 4. `guardia-de-diseno` (2º, completa)

Implementa los dos requisitos de este paraguas.

- [ ] 4.1 `docs/ux/lista-de-entrega.md`, con cada regla, su razón y cómo se
  comprueba
- [ ] 4.2 El cálculo de contraste sobre la tabla de tokens, en claro y en oscuro
- [ ] 4.3 El recorrido de teclado y la medición de objetivos por vista, sobre el
  smoke visual que ya existe
- [ ] 4.4 Las mediciones del compañero a 375 px, en apaisado y con el texto al
  máximo, en el emulador
- [ ] 4.5 La guardia nace reportando y pasa a bloquear regla por regla; cada
  escenario de los dos requisitos queda enlazado a su prueba

## 5. `equipo-despierto` (3º, completa)

- [ ] 5.1 El daemon mantiene despierto el equipo mientras hay un turno en curso
  y lo suelta al terminar, por plataforma
- [ ] 5.2 El ajuste de ámbito usuario y su estado en `status` y en `doctor`
- [ ] 5.3 El segmento de la barra de estado del escritorio y la cabecera de la
  TUI
- [ ] 5.4 La frontera dicha con palabras: qué no evita (tapa cerrada, batería)

## 6. `recetas-del-sistema` (4º, rápida)

- [ ] 6.1 La receta de una sesión con agenda con `cron` y con el Programador de
  tareas, probada con el agente simulado
- [ ] 6.2 La receta del daemon al iniciar sesión, con el gestor de servicios de
  cada plataforma
- [ ] 6.3 Lo que el CLI deba decir de una corrida sin nadie conectado, si la
  receta muestra que falta

## 7. `turno-que-se-resume` (6º, completa)

- [ ] 7.1 El daemon compone el resumen del turno y el recibo de la sesión desde
  el registro
- [ ] 7.2 El pliegue del turno, los archivos cambiados y la lista de plan en el
  escritorio
- [ ] 7.3 Lo mismo en la TUI, y `meltemi log --summary`
- [ ] 7.4 El recibo de la sesión, también al exportar

## 8. `compositor-con-memoria` (8º, completa)

- [ ] 8.1 Borradores por sesión que sobreviven al cambio de pestaña y al
  reinicio
- [ ] 8.2 Historial de instrucciones con las flechas, en escritorio y TUI
- [ ] 8.3 La cola como tarjetas que se editan, se reordenan y se retiran, con
  camino de teclado
- [ ] 8.4 Estados de entrega y reintento; responder citando
- [ ] 8.5 Instrucciones guardadas de ámbito usuario
- [ ] 8.6 Enter durante la composición IME no envía

## 9. `orientarse-en-el-transcript` (10º, rápida)

- [ ] 9.1 Buscar dentro de la conversación, con recorrido de coincidencias
- [ ] 9.2 Saltar entre instrucciones del usuario y a la última petición de
  permiso, en escritorio y TUI

## 10. `visto-y-pendiente` (12º, completa)

- [ ] 10.1 El daemon recuerda qué sesión terminada se vio y cuándo llegó la
  última señal de cada sesión
- [ ] 10.2 La marca de «sin ver» y el acuse con presencia real
- [ ] 10.3 Silenciar una sesión o un proyecto
- [ ] 10.4 Reglas del aviso: solo si no estoy, nunca para lo que estoy viendo,
  enfriamiento de ráfagas
- [ ] 10.5 La bandeja de atención y la insignia de espera, por plataforma
- [ ] 10.6 La señal que envejece: «sin señales desde hace…»

## 11. `diff-que-se-deja-leer` (14º, rápida)

- [ ] 11.1 Lado a lado o unificado, ignorar espacios y plegar lo que no cambió,
  recordados
- [ ] 11.2 La guarda del diff enorme
- [ ] 11.3 La marca de «visto» por archivo, que se pierde cuando su diff cambia
- [ ] 11.4 Recorrer hunks y archivos con el teclado

## 12. `calle-lista-para-trabajar` (16º, completa)

- [ ] 12.1 Lo que el proyecto declara: preparación y archivos que se copian
- [ ] 12.2 La confianza explícita, por proyecto y por contenido
- [ ] 12.3 La preparación corre antes del primer turno, con su registro
- [ ] 12.4 El diálogo y el progreso en escritorio y TUI; el verbo del CLI

## 13. `bifurcar-y-traspasar` (18º, completa)

- [ ] 13.1 Medir qué anuncia cada agente para bifurcar, contra el crate pineado
- [ ] 13.2 Bifurcar desde un turno, con degradación honesta
- [ ] 13.3 Traspasar a otro agente con un informe compuesto del registro
- [ ] 13.4 Las acciones en escritorio y TUI; `meltemi fork` y `meltemi handoff`

## 14. `conexion-en-calma` (21º, completa)

- [ ] 14.1 La caída se muestra pasado un umbral y se retira sin parpadeo
- [ ] 14.2 Los estados de una máquina con su palabra y su remedio
- [ ] 14.3 Lo escrito sin conexión espera a la vista y se entrega una vez y en
  orden
- [ ] 14.4 Lo mismo en la TUI y en el compañero

## 15. `companero-que-avisa-bien` (23º, completa)

- [ ] 15.1 Denegar con instrucción
- [ ] 15.2 El aviso de espera lleva a su sesión
- [ ] 15.3 Disposición ancha
- [ ] 15.4 Háptica de confirmación y confirmación biométrica opcional
- [ ] 15.5 La lista de entrega del compañero, en verde

## 16. `delegacion-gobernada` (25º, completa)

- [ ] 16.1 Las tres herramientas, servidas por stdio desde el daemon
- [ ] 16.2 El trabajador como sesión gobernada en su calle; el buzón en el
  registro
- [ ] 16.3 Cotas de profundidad, de simultáneos y de intentos
- [ ] 16.4 El árbol de trabajadores en escritorio y TUI; el verbo del CLI
- [ ] 16.5 La corrida con el agente simulado y con dos agentes reales
