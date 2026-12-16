# Vinculación del teléfono por QR en la LAN

En v0.2.55, el primer vínculo exige copiar la clave pública del teléfono al IDE y pegar en Android la invitación del equipo. El vínculo queda guardado, pero el primer uso pide dos transferencias manuales y obliga a distinguir textos de aspecto parecido.

## Cambio

- El IDE muestra un QR temporal al elegir «Vincular teléfono».
- Android escanea el QR y ambos equipos muestran un código breve de comparación. La persona confirma en el IDE para autorizar ese teléfono.
- Android guarda el vínculo tras abrir el canal SSH y lo reutiliza al volver a primer plano. Ajustes permite revocar el acceso.
- El vínculo manual sigue disponible para quien use una invitación de texto o un túnel SSH propio.

## Alcance

Amplía `mobile-companion` sobre el vínculo local de `continuidad-entre-dispositivos`. La vinculación funciona en la LAN sin cuenta, relé ni descubrimiento automático. El daemon conserva su socket local. La aplicación no adopta una nueva clave de un equipo conocido por el solo hecho de escanear otro QR.
