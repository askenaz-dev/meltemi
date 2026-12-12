# Tareas — la-familia-como-plataforma

Paraguas: cada bloque desde el 3 es una change propia, en su repositorio, con
sus artefactos, su rama y su PR; se marca aquí cuando se archiva. Un commit
atómico por tarea, con referencia `(<change> <tarea>)` y sin trailers de
co-autoría. El orden entre bloques es el de la decisión D10 del design.

## 1. Este paraguas

- [x] 1.1 El inventario de las tres piezas y de cómo se conectan hoy, en el
  design
- [x] 1.2 Una `proposal.md` por cada una de las ocho changes nuevas del IDE
- [x] 1.3 La enmienda fundacional aplicada y marcada pendiente en
  `.meltemi/rumbo/product.md` y en `meltemi.md` (v1.6), y el contexto
  proyectado regenerado
- [x] 1.4 La tanda de la familia declarada segunda en `docs/plan-de-cambios.md`,
  y la nota en el design de `segunda-lectura-de-orca`

## 2. Del propietario

- [ ] 2.1 *(propietario)* Ratificar la enmienda fundacional (design D9): es el
  gate de archivo de este paraguas
- [ ] 2.2 *(propietario)* Abrir en el repositorio de Forge y en el de Diagrams
  las changes de los bloques 11 y 12, o decir quién las abre

## 3. `forge-con-contrato` (F1, completa)

- [ ] 3.1 JSON Schema de `forge/profiles`, `forge/session`, `forge/capture` y
  `forge/drawing`, con su test de conformidad y sus formularios generados
- [ ] 3.2 El perfil vinculado, el dibujo de entrada y el de salida como eventos
  del registro de la sesión, sin contenido
- [ ] 3.3 Leer una sesión no escribe en Forge
- [ ] 3.4 Piso de versión de `meltemi-forge`, con su fila en `doctor`
- [ ] 3.5 Verificar y archivar `perfiles-forge-por-sesion`; su fila en el plan

## 4. `un-solo-dueno-del-harness` (F2, rápida)

Implementa el requisito de `agent-harness` de este paraguas.

- [ ] 4.1 `docs/harness.md` dice la frontera y qué prevalece cuando dos reglas
  se contradicen
- [ ] 4.2 La vista efectiva del harness muestra lo que aporta el perfil, con su
  fuente
- [ ] 4.3 `harness-skills`, `harness-hooks` y `harness-subagentes` retiradas del
  plan, con la razón

## 5. `forge-en-las-tres-superficies` (F3, completa)

- [ ] 5.1 En la TUI: elegir perfil, ver el de una sesión y la referencia de sus
  dibujos
- [ ] 5.2 En el CLI: salida legible, y la bandera del dibujo de entrada
- [ ] 5.3 En el escritorio: selector de archivo para el dibujo de entrada, el
  perfil como columna y filtro de Sesiones, y el estado de Forge del proyecto
- [ ] 5.4 En el compañero: el perfil y el dibujo de una sesión, de solo lectura

## 6. `diagramas-a-la-vista` (F4, completa)

Implementa el requisito de `edit-surface` de este paraguas.

- [ ] 6.1 El daemon dibuja un `.meltemi` de una raíz registrada con el `mdg`
  instalado, con su piso de versión y su fila en `doctor`
- [ ] 6.2 El dibujo y sus avisos de validación en el escritorio, la referencia
  en la TUI y la exportación en el CLI
- [ ] 6.3 «Abrir en Diagrams», como plantilla de apertura
- [ ] 6.4 Diagrams al alcance de una sesión sin perfil: el servidor MCP local
  por carpeta, declarado por el proyecto

## 7. `revisar-el-diagrama` (F6, completa)

- [ ] 7.1 El antes y el después de un `.meltemi` que cambia, y la lista de
  cambios por identificador, en Revisión
- [ ] 7.2 La lista de cambios en la TUI y en el CLI; las dos imágenes en el
  compañero
- [ ] 7.3 Una nota sobre un elemento del diagrama se devuelve al agente

## 8. `perfil-en-todo-el-metodo` (F7, completa)

- [ ] 8.1 El perfil y el dibujo de entrada en proponer, explorar, planificar e
  implementar
- [ ] 8.2 El perfil en un despacho y en una carrera, por calle
- [ ] 8.3 El perfil por defecto del proyecto, visible y cambiable

## 9. `del-diseno-al-resultado` (F8, completa)

- [ ] 9.1 La revisión que el agente validó se captura al terminar la sesión
- [ ] 9.2 Una change puede nombrar su diagrama, y el método lo lleva como
  entrada
- [ ] 9.3 De la sesión a sus dibujos y su perfil; del diagrama a las sesiones
  que lo tocaron
- [ ] 9.4 El recorrido entero, medido con el agente simulado y con uno real

## 10. `forge-para-mas-agentes` (F9, completa)

- [ ] 10.1 El perfil aplicado a Codex y a OpenCode, con la prueba de aislamiento
  por sesión
- [ ] 10.2 El selector dice para qué agentes hay perfil, y el rehúso trae su
  remedio
- [ ] 10.3 La pierna de conformidad manual por agente

## 11. Forge — en su repositorio

- [ ] 11.1 La forma de la salida JSON, con número de versión
- [ ] 11.2 Una lectura de sesión que no escriba
- [ ] 11.3 Perfiles para Codex y para OpenCode, con su prueba de aislamiento
- [ ] 11.4 Preparar un perfil para un worktree
- [ ] 11.5 Avisar cuándo hay una revisión lista para capturar

## 12. Diagrams — en su repositorio

- [ ] 12.1 La forma de la salida JSON de `mdg export`, `mdg validate` y
  `mdg review`, con número de versión
- [ ] 12.2 `mdg review` contra una base que no sea una revisión de git, si la
  medición de F6 lo pide

## 13. Cierre

- [ ] 13.1 El bucle entero recorrido en el escritorio, en la TUI y leído desde
  el compañero, con su informe en `docs/qa/`
- [ ] 13.2 Archivar este paraguas, con la enmienda ratificada
