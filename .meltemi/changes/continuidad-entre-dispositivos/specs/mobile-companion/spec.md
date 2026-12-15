## ADDED Requirements

### Requirement: Reanudar la lectura de una sesión existente

El compañero SHALL recuperar el historial del mismo equipo en el orden del registro y conservar el borrador de la sesión al reconectar.

#### Scenario: Actividad durante un corte

- **WHEN** el teléfono vuelve al equipo después de perder su conexión y el agente produjo actividad durante el corte
- **THEN** el compañero SHALL presentar las líneas nuevas una sola vez después de las líneas ya vistas y el borrador SHALL seguir disponible

### Requirement: Verificar permisos tras una reconexión

El compañero SHALL habilitar decisiones para peticiones vigentes con una cola actualizada y SHALL mostrar el resultado o el error de la consulta.

#### Scenario: Permiso resuelto en otra superficie

- **WHEN** el IDE resuelve una petición durante la desconexión del teléfono
- **THEN** el compañero SHALL refrescar la cola antes de habilitar acciones y SHALL retirar la solicitud resuelta

#### Scenario: Dos toques antes de la respuesta

- **WHEN** se toca dos veces la misma opción mientras se está enviando la decisión
- **THEN** el compañero SHALL emitir una sola llamada para la petición durante ese envío


## MODIFIED Requirements

### Requirement: Acceso remoto exclusivamente por túnel SSH

Tras la ratificación de la enmienda, la superficie móvil SHALL usar un canal SSH autenticado y cifrado por la LAN o por el relé habilitado por la persona. El canal SHALL desembocar en el socket local a través del comando puente. La LAN SHALL funcionar sin cuenta. El acceso a través del relé SHALL verificar tanto el login como la vinculación del teléfono con el equipo.

#### Scenario: Cambiar de red con sesión activa

- **WHEN** el teléfono cambia de LAN a datos móviles con el acceso remoto habilitado
- **THEN** la app SHALL verificar la identidad del mismo anfitrión, restablecer la conexión y leer la misma sesión

### Requirement: Sin túnel, la pantalla dice qué falta

La superficie móvil SHALL distinguir vinculación pendiente, login requerido para la ruta remota, equipo inaccesible y sincronización. SHALL mantener accesibles la clave pública propia, el destino y la acción Conectar para la modalidad local.

#### Scenario: Falta una ruta por internet

- **WHEN** la cuenta o el relé no están disponibles, pero el equipo responde por LAN
- **THEN** la app SHALL conservar el acceso local autorizado
