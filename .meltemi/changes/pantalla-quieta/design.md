# Design — pantalla-quieta

## Context

La vista tenía dos fuentes para el mismo transcript: el registro
(`session/log`) y los eventos en vivo (`session/event`). Los eventos no llevan
posición, así que no hay forma exacta de saber si uno ya está en la página
leída. La recarga de cada 5 segundos tapaba ese hueco, y también la falta de
`session/watch` tras una reconexión y los eventos que el daemon descarta cuando
una conexión se atrasa (`server.rs:220`). Quitar la recarga sin más los habría
dejado a la vista.

## Goals / Non-Goals

**Goals**: que nada en pantalla se mueva sin que el usuario haga algo o el
agente diga algo; que el transcript sea el registro entero, sin huecos ni
repeticiones.

**Non-Goals**: cambiar lo que dicen las líneas; tocar el daemon o el contrato.

## Decisions

### D1 — El registro es el contenido y el evento es el timbre

La vista guarda cuántas líneas del registro tiene y pide desde ahí. Un evento
en vivo no aporta contenido: avisa de que hay más. Como el daemon escribe en el
registro antes de publicar (`session_log.rs`, «in that order and never the
other»), la lectura que sigue al aviso siempre encuentra el evento. El
resultado es exacto por construcción: posición igual a líneas guardadas.

Descartado: pintar el evento y conciliar después. Exige reconocer repetidos por
contenido, y dos fragmentos iguales en el mismo segundo son legítimos.

La lógica vive en `lib/log-tail.ts`, sin Svelte ni Tauri, con pruebas propias.

### D2 — Primero suscribirse, después leer

`session/watch` se pide antes de la primera lectura y se repite en cada
reconexión: al revés, un evento publicado entre las dos se perdería hasta el
siguiente. El corte se sigue marcando en su sitio y lo ocurrido durante el
corte aparece después de la marca.

### D3 — Las lecturas se agrupan

Con un turno en vuelo llegan decenas de avisos por segundo. Hay a lo sumo una
lectura en curso y una pausa corta entre lecturas; una pestaña que no está
delante lee con menos frecuencia y se pone al día al volver. Las líneas no se
hacen reactivas en profundidad (`$state.raw`): con el registro entero cargado,
observar cada campo de cada evento sería el nuevo costo.

### D4 — Una última línea a medias espera

Si la última línea del registro no se entiende y la sesión está viva, puede
estar escribiéndose: se deja para la próxima lectura. En una sesión terminada
se muestra cruda, como hasta ahora.

### D5 — Un registro más corto no es este registro

El registro solo crece. Si el daemon responde con menos líneas de las que la
vista ya tiene, responde otro daemon (se cambió de máquina): lo mostrado se
conserva.

### D6 — El ancla es el alto del contenido

Un `ResizeObserver` sobre el contenido y su marco mantiene el final a la vista
cuando el lector está al final. Solo se suelta cuando el lector sube: comparar
contra el final en cada evento de scroll soltaba el ancla si el contenido
crecía entre medias.

### D7 — Las barras ceden por su propio ancho

La cabecera y la barra de estado usan consultas de contenedor. Una sesión real
de Claude Code viva, con perfil, pide unos 1250 px de cabecera y a 1200 px de
ventana hay 952, así que truncar no basta. Salen dos controles que no aportaban
ahí: el segundo «Atrás», repetido de la barra superior, y «Horas», que solo
actúa sobre el registro y ahora solo aparece en él. El resto cede en orden: la
hora de inicio, el rótulo de copiar, y en el ancho mínimo el avatar, el perfil y
la cuenta de eventos. Lo cedido sigue en el texto emergente del identificador.
El estado, el reloj y cancelar no ceden.

El desplegable del chip de perfiles cuelga de la cabecera y no se recorta: no
hay `overflow: hidden` en ella. La barra de estado conserva su orden declarado.

### D8 — Lo que no se desplaza usa `clip`

`overflow: hidden` deja que el código desplace la caja; `clip` no. Se aplica al
shell y a la región principal. En `html` y `body` no serviría: la raíz lo
propaga a la ventana como `hidden`.

## Risks / Trade-offs

- **Latencia**: el texto en vivo aparece en grupos de décimas de segundo en vez
  de fragmento a fragmento.
- **Registros muy grandes**: el daemon lee el archivo entero por petición. La
  alternativa, si importara, es leer por posición en el daemon.
- **Registro crudo largo**: ahora se listan todas las líneas. Las que no están
  a la vista no se maquetan (`content-visibility`), pero sí se crean: con 20 000
  líneas, pasar al registro tarda casi tres segundos.

## Migration / Rollout

Solo presentación. Sin migración.
