# Tasks — terminal-en-el-panel

Un commit atómico por tarea, con referencia `(terminal-en-el-panel N.M)` y sin
trailers de co-autoría. Depende de `paneles-a-un-gesto` grupo 1.

## 1. Medir y decidir

- [x] 1.1 **Medir antes de prometer**: `portable-pty` y `xterm.js` con sus versiones
  actuales contra `cargo-deny`, la auditoría de licencias y la de avisos; un prototipo
  desechable que abra un shell en Windows, macOS y Linux. Nota en `docs/research/`
- [x] 1.2 Retirar la enmienda de rumbo de `abrir-con-lo-tuyo` (su propuesta conserva
  las dos plantillas) y actualizar el pendiente 6 de `docs/plan-de-cambios.md` (P1)

## 2. La terminal

- [x] 2.1 El módulo del escritorio que lanza el shell en un pseudoterminal: carpeta,
  entorno sin variables internas, tamaño, y cierre del árbol de procesos con
  `meltemi-process` (design D2, D4); pruebas en las tres plataformas
- [x] 2.2 Permisos de `desktop/capabilities/` al mínimo para los comandos nuevos
- [x] 2.3 La pestaña Terminal en el panel: emulador empaquetado, tema desde los tokens
  en claro y oscuro, ajuste al ancho, historial de 5.000 líneas, varias con tope (D5)
- [x] 2.4 Teclado: el acorde alterna el foco, Esc y los dígitos llegan al shell, copiar
  y pegar por plataforma (D5); pruebas de teclado
- [x] 2.5 Pegar varias líneas con confirmación, portapapeles cerrado a secuencias de
  escape y enlaces con gesto (D5)
- [x] 2.6 Cerrar con algo corriendo, y cerrar la aplicación con terminales abiertas (D5)
- [x] 2.7 Prueba que recorre el contrato y falla si un método nombra la terminal (D1)

## 3. Lo que la rodea

- [x] 3.1 La línea de la primera vez y «Enviar al compositor» (D1)
- [x] 3.2 «Shell de la terminal» en Ajustes, de ámbito usuario (D4)
- [ ] 3.3 Accesibilidad: modo de lector de pantalla y movimiento reducido (D6); recorrido
  con lector en Windows y macOS
  - Hecho: el modo de lector de pantalla (el sistema en Windows, la casilla de Ajustes en
    todas) y el cursor quieto con movimiento reducido, con sus pruebas.
  - Falta: el recorrido con un lector de pantalla real en Windows y macOS.
- [x] 3.4 Catálogo de mensajes en español e inglés; guía del escritorio y
  `docs/faq.md` («¿La terminal está gobernada?») y sus pares en inglés
- [x] 3.5 `docs/ux/design-system.md`: los colores de la terminal y su foco
- [ ] 3.6 Prueba manual con `vim`, `git log`, `npm test` y un servidor de desarrollo, en
  las tres plataformas; nota en `docs/qa/`
- [ ] 3.7 `docs/plan-de-cambios.md` y archivo del cambio
