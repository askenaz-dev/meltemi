# Diseño de la vinculación por QR

## Recorrido

1. La persona abre Ajustes → Conexiones → Vincular teléfono en el IDE. El escritorio inicia una invitación en la interfaz LAN privada elegida y muestra su tiempo restante.
2. En Android, «Escanear QR» abre la cámara y valida una invitación de Meltemi. La app muestra el equipo y solicita el vínculo local.
3. El IDE y el teléfono muestran el mismo código breve para esa solicitud. El IDE muestra el nombre del teléfono como orientación. La persona compara el código y aprueba o rechaza en el IDE.
4. Tras aprobar, el teléfono vuelve a conectar por SSH con su propia clave y guarda el destino cuando el puente responde. El IDE muestra el dispositivo autorizado y permite revocar el acceso.

## Identidad del equipo y del teléfono

El QR lleva la dirección LAN, la clave pública SSH del escritorio y una invitación aleatoria de un solo uso con vigencia inicial de dos minutos. Android comprueba la clave del escritorio durante la negociación SSH antes de enviar la invitación. Un cambio respecto de la clave ya guardada sigue las reglas de confirmación de huella existentes.

El IDE aprovecha su listener SSH de LAN. Una conexión de enrolamiento exige prueba SSH de posesión de la clave pública del teléfono. Su canal provisional solo admite la solicitud de vinculación. La invitación, el código de comparación y la aprobación se asocian a esa solicitud y a esa clave. El código visible sirve para comparar los equipos y no habilita el acceso por sí mismo. La sesión provisional termina después de aprobar y el puente se abre en una conexión nueva autenticada con la clave autorizada. La prueba de posesión se apoya en [SSH Authentication Protocol, RFC 4252](https://www.rfc-editor.org/rfc/rfc4252.html#section-7).

La invitación y la solicitud pendiente viven en memoria. El IDE acepta una solicitud pendiente por invitación, limita los intentos y la invalida al aprobar, rechazar, cancelar o vencer. Abrir el modo de vinculación no altera un vínculo previo. Si autorizar un teléfono exige reemplazarlo, la confirmación lo indica. Ningún canal provisional puede abrir el puente, ejecutar comandos o redirigir puertos. LAN y relé conservan las reglas de acceso existentes.

## Cámara y compatibilidad

El escaneo se inicia con un gesto y decodifica en el dispositivo. La elección del lector exige probar el APK distribuido fuera de Play Store, con el lector listo al instalar y con la red de Internet desconectada. Google ofrece un lector que delega la cámara en Play Services y requiere descargar un módulo, por lo que no se elige como único camino de vinculación. [Documentación del lector de Google](https://developers.google.com/ml-kit/vision/barcode-scanning/code-scanner)

El diseño de implementación debe justificar y fijar las dependencias del generador y lector. Con la cámara denegada o ausente, Android ofrece la entrada manual. Los destinos guardados mantienen su formato y su reconexión al volver al frente.

## Dependencias y transporte

El IDE usa `qrcode 0.14.1` (MIT o Apache-2.0) sin funciones opcionales para dibujar la matriz con un canvas. Android incluye `zxing-android-embedded 4.3.0` (Apache-2.0), que abre la cámara y decodifica localmente desde el primer inicio, incluso en un APK instalado directamente. La captura y la decodificación se ejecutan en el teléfono. Se reutiliza `getrandom` y se declara `subtle 2.6.1`, ya presente en el lockfile, para comparar la invitación sin un retorno temprano. [qrcode](https://docs.rs/qrcode/0.14.1/qrcode/) · [ZXing Android Embedded](https://github.com/journeyapps/zxing-android-embedded/tree/v4.3.0)

La carga `meltemi-lan:2:` se distingue de la invitación manual. SSH aporta autenticación y cifrado. El subsistema acotado lleva solo una solicitud y su decisión en mensajes JSON de hasta 512 bytes. El IDE reserva el enrolamiento a las conexiones directas por LAN. El destino QR y su huella van en el mismo registro local, escrito tras confirmar el inicio del puente con el daemon.
