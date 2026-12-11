<!-- SPDX-License-Identifier: Apache-2.0 -->

# Continuidad entre escritorio y Android

11 de diciembre de 2026 · candidato local sobre PR #21, base 226afc2.

| Ejercicio | Resultado |
| --- | --- |
| Interfaz Android en Edge con IPC de Tauri simulado | Abrir conexión sin cuenta, abrir Atlas, perder la conexión y volver dos veces. El historial muestra cada mensaje una vez y conserva el borrador. Una lectura fallida de permisos muestra un error con Reintentar. Dos toques rápidos envían una llamada y la resolución retira la petición. |
| Canal SSH local con daemon y agente de prueba | El cliente abre la sesión por SSH directo. Pasa a otro puerto de bucle local que conduce al mismo servidor SSH y valida la misma huella. Autoriza el permiso y comprueba que una segunda decisión recibe already_resolved. De vuelta a la primera ruta, el historial incremental coincide con el log completo y contiene una sola línea permission_decided. |
| Regresiones WebView | Svelte sin errores ni advertencias, 152 pruebas Node verdes, catálogos y formularios válidos, smoke de escritorio verde. |
| Android aarch64 | Comprobación de tipos de meltemi-mobile con NDK 27. |

La segunda ruta de la prueba de continuidad es TCP en bucle local. El cambio de ruta de esa prueba simula la transición de red.

## Implementación tras la ratificación

| Ejercicio | Resultado |
| --- | --- |
| Vínculo LAN del IDE y daemon temporal | La clave autorizada abrió el puente, otra clave fue rechazada y la orden SSH ajena al puente fue denegada. Revocar cerró el canal activo. |
| Identity | Se verificaron aprobación por navegador, rechazo sin CSRF, comprobación del verificador, canje único bajo concurrencia, autorización por cuenta y credencial revocable. |
| Worker y Durable Object en Miniflare | Dos WebSockets intercambiaron datos binarios en ambas direcciones. El Worker rechazó otra cuenta y el relé cerró ambos sockets tras la revocación en Identity. |
| Android | Se generó un APK de depuración ARM64 y se verificó la firma de depuración. |

Queda la prueba de aceptación con un Identity de piloto accesible por HTTPS, un IDE ejecutándose y un Android físico con Wi-Fi y 4G/5G. Durante la prueba local no apareció un dispositivo físico en ADB. La revisión móvil de diffs queda pendiente.

Para repetir las pruebas de interfaz, ejecutar `npm run test:mobile-ui` desde `desktop/ui` con `CHROME_BIN` apuntando a Chromium o Edge. Para repetir el canal, construir `meltemi`, `meltemid`, `mock-agent` y `mock-sshd`, y ejecutar `cargo test -p meltemi-mobile --test channel --locked`. El fixture abre su propio endpoint y proyecto. En Windows el sandbox de la terminal debe permitir que el proceso del puente abra el named pipe del fixture.
