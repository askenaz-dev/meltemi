# Tareas

- [ ] 1.1 Justificar y fijar el generador y el lector QR. Demostrar la lectura en un APK de distribución con Internet desconectado.
- [x] 1.2 Incorporar la invitación y el enrolamiento transitorio al listener SSH de LAN. Cubrir vencimiento, cancelación, reuso y aislamiento del puente.
- [x] 1.3 Agregar el QR y la confirmación ligada a la solicitud en Ajustes del IDE. Proteger los vínculos existentes hasta la aprobación.
- [ ] 1.4 Agregar el lector en Android, la comparación y el guardado tras conectar. Cubrir la cámara denegada, la huella cambiada y la vía manual.
- [ ] 1.5 Verificar en un Android físico y el IDE de Windows el primer vínculo, la reconexión y la revocación. Ejecutar los checks de las plataformas de escritorio.

## Verificación

- En un Samsung Galaxy S23 Ultra con Android 16 y un IDE de Windows se comparó el código en ambos equipos, se comprobó que el teléfono no alcanzara el daemon antes de aprobar, se autorizó el vínculo por Wi‑Fi, se volvió al primer plano y se confirmó el acceso al mismo daemon. Revocar el vínculo cerró el puente y retiró la autorización.
- Las pruebas de Rust cubren los mensajes inválidos, el vencimiento, el rechazo, la cancelación, el reuso, las solicitudes simultáneas, la huella cambiada y el aislamiento del canal SSH de enrolamiento. Las pruebas de escenarios móviles conservan la entrada y la reconexión manuales con el QR en la misma pantalla.
