# Tareas

- [x] Integrar la selección de perfiles en el compositor y en la CLI del IDE.
- [x] Proyectar el plugin, el contexto y el servidor MCP a Claude Code durante la apertura y la reanudación.
- [x] Comprobar la confirmación nativa antes de asociar la sesión y registrar el resultado del proceso.
- [x] Adjuntar la entrada congelada y consultar la fuente y la vista previa históricas desde el escritorio.
- [x] Probar la selección del perfil, la consulta y la captura desde un navegador con el transporte Tauri de prueba. En `desktop/ui`, ejecutar `npm run test:forge-ui` con `CHROME_BIN` apuntando a Chromium.
- [x] Probar A, B y la reanudación a través del daemon real, el adaptador y el servidor oficial de Diagrams con el proveedor de prueba. La comprobación integrada está en `tests/ide_smoke.py` de Meltemi Forge.
- [x] Mantener separados los destinos con la misma huella de perfil. Probar desde el compositor que la instalación privada elegida llega por su identificador y que una respuesta pendiente pertenece a su propia fase. Comprobar que el botón del editor abre la dirección del proyecto oficial.
- [x] Comprobar con Claude Code que el IDE conserva la revisión histórica de una sesión después de que otra sesión actualiza el archivo editable.
