# Tasks — entrar-desde-la-flota

Un commit atómico por tarea, con referencia `(entrar-desde-la-flota N.M)` y sin
trailers de co-autoría. Cada grupo se puede fusionar y publicar por separado. Nada
empieza sin la firma de la P1, y el grupo 1 va antes que todo lo demás.

## 1. Medir antes de prometer

- [ ] 1.1 Con el mantenedor, porque son inicios de sesión reales, y con una cuenta
  de prueba en una carpeta desechable. Claude Code y Codex, en Windows, macOS y
  Linux. Se anota la versión de cada CLI:
  - ¿el inicio de sesión respeta `BROWSER`? ¿admite un programa con argumentos?
  - ¿muestra el enlace en la terminal cuando abre el navegador?
  - ¿qué hace `codex login --device-auth`?
  - códigos de salida del verbo de estado con y sin sesión; cuánto tarda; si sale a
    la red; si escribe en la carpeta
  - ¿funciona en una carpeta vacía y en una terminal que abrió otro programa?
  - en macOS, ¿dos carpetas mantienen dos sesiones?
  - cómo se abre una terminal con un comando en cada plataforma, y si Windows usa la
    terminal predeterminada de la persona
  - las banderas de ventana privada de Chrome, Edge y Firefox, y cómo se lee el
    navegador predeterminado

  Nota en `docs/qa/`, sin ninguna credencial ni enlace copiado
- [ ] 1.2 Con esa nota: se fijan los datos del registro (design D4), se escribe en el
  design qué rama de D5 toca en cada plataforma, y se ajustan P4 y P5 si la medición
  lo pide. Lo que no se midió no entra

## 2. Registro, contrato y daemon

- [ ] 2.1 Claves `login-args`, `auth-status-args`, `auth-status-signed-out-exit` y
  `login-browser-var` en el registro, con fecha y versión (D4). Pruebas de lectura y
  con un registro sustituido; una clave ausente no recibe valor por defecto
- [ ] 2.2 `subscription/login-command` (D1, D2): compone y no lanza. Esquema y casos
  de conformidad. Pruebas: ningún subproceso; solo viaja la variable de contexto; un
  rehúso por cada motivo, incluido el perfil que declara un proyecto
- [ ] 2.3 `subscription/status` (D3) contra un CLI simulado: los códigos, el plazo, el
  límite de dos a la vez y la salida descartada. Una marca que el simulado escribe no
  aparece en la respuesta, en el registro ni en disco. Esquema y conformidad
- [ ] 2.4 `fleet/list` repite el último estado y su hora sin ejecutar nada; el estado
  no sobrevive a un reinicio (D3). Pruebas, y la de detección pasiva sigue verde
- [ ] 2.5 Los escenarios que se conservan del requisito retirado —la carpeta nace
  vacía, desvincular no la borra— quedan enlazados a sus pruebas; una nueva pregunta
  el estado con la carpeta ilegible

## 3. CLI, TUI y lanzador

- [ ] 3.1 `meltemi login` con `--print` y `--check` (D2): terminal heredada, estado al
  terminar y código de salida. Pruebas con un CLI simulado que escribe y espera una
  línea; un endpoint de otro equipo no ejecuta. Ayuda y referencia regenerada
- [ ] 3.2 `meltemi open-private` (D5): una sola dirección `https`, plantilla del
  usuario o `MELTEMI_PRIVATE_BROWSER`, sin intérprete de comandos y sin escribir el
  enlace. Pruebas de cada rehúso y de las tres familias de navegador
- [ ] 3.3 `login --private` según la rama medida: la variable del registro con el
  lanzador, o la ventana vacía con su instrucción. Pruebas de las dos
- [ ] 3.4 TUI: `login`, `login-private` y `login-check` en la paleta; el shell cede la
  terminal y la recupera; el estado en la Flota con glifo, palabra y gemelo ASCII.
  Pruebas de estado y de render en los dos idiomas

## 4. Escritorio

- [ ] 4.1 Abrir una terminal con un comando, por plataforma, y la plantilla «Terminal
  para comandos» en Ajustes, de ámbito usuario (D2). Pruebas de la composición en las
  tres plataformas; sin terminal, se devuelve el comando
- [ ] 4.2 Flota: «Iniciar sesión», su menú, el estado con glifo y palabra, «Comprobar»
  y la comprobación al volver el foco, nunca por temporizador (D3, D6). Pruebas de
  módulo y de navegador sobre un daemon simulado
- [ ] 4.3 «Crear e iniciar sesión» y «Solo crear» en el formulario; la casilla de
  ventana privada con sus dos textos (Pantallas 5 y 6); el ajuste «Navegador privado»
- [ ] 4.4 Otro equipo, agente sin datos y configuración de un proyecto: cada uno con
  su texto y sin botón (D1, D7). Pruebas de navegador
- [ ] 4.5 Android: `Mobile.svelte` no cambia. Se comprueba que compila con los tipos
  compartidos y que `desktop/tests/scenarios_mobile.rs` y la prueba de los cuatro
  destinos siguen verdes (D9)
- [ ] 4.6 Matriz de paridad (`docs/paridad-nucleo.md`) con los dos métodos nuevos en
  las tres superficies

## 5. Revisión, documentación y cierre

- [ ] 5.1 **Revisión independiente.** Otra sesión ataca el diseño sin leer este
  razonamiento: sacar una credencial, un código o un enlace por una respuesta, un
  registro o un archivo; hacer que el daemon ejecute un inicio de sesión; inyectar
  por el nombre, el identificador o la plantilla de la terminal; abrir con el
  lanzador algo que no sea una página; iniciar sesión en una carpeta que eligió un
  repositorio; confundir este equipo con otro. Cada hallazgo, con su prueba
- [ ] 5.2 `docs/agentes.md` y `docs/es/agentes.md`: iniciar sesión desde la flota, la
  ventana privada con lo que se midió y qué no hace Meltemi. `docs/referencia-cli.md`
  y su par; `docs/ux/design-system.md`, con los tres estados y sus glifos;
  `docs/plan-de-cambios.md`
- [ ] 5.3 La spec viva deja de decir «jamás ejecutado»: `meltemi validate` limpio y
  `meltemi verify` con todos los escenarios enlazados; gates verdes
- [ ] 5.4 Con dos cuentas reales del mismo proveedor: crear «Segunda» en Claude Code,
  iniciar sesión en ventana privada, ver «Sesión iniciada», abrir una sesión de
  trabajo con ella y comprobar que «Predeterminada» sigue con la suya. Lo mismo con
  `meltemi login` desde una terminal y desde la TUI. Nota en `docs/qa/`
