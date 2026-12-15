# Continuidad entre escritorio y Android

## Why

El plan v3 aprobado el 11 de diciembre de 2026 pide abrir una sesión en LAN sin cuenta, continuar esa misma sesión por datos móviles con login de Meltemi y volver a la LAN. La app móvil debe aclarar el estado de la conversación y de cada permiso durante el cambio de red.

## What Changes

- Mostrar el historial de una sesión existente en Android con la misma lectura incremental del escritorio.
- Reconciliar el historial y los permisos al volver. Conservar el borrador, distinguir un error de un vacío confirmado y enviar una sola decisión por petición y conexión.
- Vincular el teléfono a un equipo en la LAN sin cuenta. El equipo identifica y autoriza al dispositivo.
- Añadir login nativo y acceso remoto opcional por un relé de Meltemi con conexiones salientes y cifrado hasta el equipo.
- Verificar el recorrido LAN, datos móviles sin VPN y retorno a LAN en un Android físico.

## Capabilities

- Modificada: `mobile-companion`, detalle de sesión, estado de sincronización y permisos.
- Modificada: `remote-access`, excepción autorizada para un relé administrado con acceso explícito.
- Dependencia externa: Meltemi Web, login nativo y autorización del relé.

## Impact

Interfaz compartida, host Android, conector del escritorio, Identity y operación del relé. La primera entrega del cliente usa el canal SSH actual. El acceso remoto gestionado incorpora la enmienda fundacional descrita en el diseño. La aceptación de código y la ratificación se registran por separado.
