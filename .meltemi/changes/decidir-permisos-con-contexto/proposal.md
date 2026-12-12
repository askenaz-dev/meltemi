# Decidir permisos con contexto

## Why

La auditoría del IDE y Android del 11 de diciembre encontró tres fallos:
una consulta de Android fallida parecía una bandeja vacía, dos toques podían
enviar dos decisiones y la fila bloqueada del escritorio ofrecía dirigir en
vez de llevar al permiso. El teléfono también mostraba estados internos y
daba el mismo énfasis a permisos de alcance distinto.

## What Changes

- Distinguir carga, datos vigentes y fallo por sección en el compañero.
- Vincular la decisión al permiso vigente y mostrar sesión, proyecto y agente.
- Abrir el permiso correspondiente desde la fila bloqueada del escritorio.
- Hacer legibles los estados y conservar el zoom y los objetivos táctiles en Android.

## Capabilities

Se amplían `mobile-companion` y `gui-shell` con estos recorridos. El
transporte SSH y los contratos del daemon sirven los datos existentes.
