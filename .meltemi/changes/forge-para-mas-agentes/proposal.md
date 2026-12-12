# forge-para-mas-agentes

> Vía completa: lleva el perfil de Forge más allá de Claude Code. Paraguas:
> `la-familia-como-plataforma` (F9). Depende de `forge-con-contrato` y de
> trabajo en el repositorio de Forge; va última en la tanda por eso, no por
> importancia.

## Why

El lema es «un rumbo, muchas velas», y la constitución (§5) dice que el núcleo
no asume ningún proveedor. El perfil de Forge hoy asume uno:

- El daemon rehúsa cualquier agente que no sea el adaptador de Claude Code
  cuando se pide un perfil.
- Un perfil construido es, en disco, una carpeta de plugin de Claude Code.
- La hoja de ruta de Forge dice que Codex «no está calificado»: su adaptador
  no anuncia lo que hace falta para probar el aislamiento por sesión.

Mientras eso sea así, el valor de la familia es de un solo fabricante. Un
equipo que usa Codex u OpenCode ve el chip de perfil vacío.

La razón del límite es buena —un perfil no se aplica donde no se puede
demostrar que quedó aplicado a esa sesión y solo a esa—, y no se relaja. Lo
que se hace es ganar esa prueba agente por agente.

## What Changes

- **La prueba de aislamiento, por agente**: para Codex y para OpenCode, qué
  mecanismo oficial carga skills, reglas, hooks y agentes para **una** sesión,
  y cómo confirma el agente que quedó cargado. Se mide contra el binario
  oficial y se publica en la guía de agentes con su fecha.
- **El perfil aplicado a esos agentes**: donde la prueba existe, el daemon
  prepara, vincula y cierra igual que con Claude Code. Los pilares que un
  agente no admite se dicen uno por uno; un perfil que necesita un pilar que
  el agente no tiene se rehúsa antes de lanzar.
- **El selector dice la verdad**: cada perfil muestra para qué agentes sirve,
  y elegir un agente sin perfil explica por qué y qué se puede hacer.
- **Conformidad manual**: una pierna por agente en `docs/conformidad-manual.md`,
  y la corrida integrada la incluye.

## Diseño

- Un perfil no disponible para el agente elegido se muestra deshabilitado con
  su razón alcanzable por teclado y por toque; no se oculta.
- Los pilares que el agente no admite se listan con glifo y palabra.

## Capabilities

### New Capabilities

- Ninguna.

### Modified Capabilities

- `forge-sessions`: MODIFIED el alcance por agente, de «el adaptador de Claude
  Code» a «todo agente que demuestre el aislamiento por sesión».
- `own-adapters` e `integration-levels`: + lo que un adaptador debe confirmar
  para admitir un perfil.
- `gui-shell`, `tui-shell` y `cli-contract`: + la compatibilidad en el
  selector.

## Impact

- Archivos: `core/meltemid/src/forge.rs`, `core/meltemi-adapters/src/codex/`,
  el registro de la flota, `docs/agentes.md`, `docs/conformidad-manual.md`.
- Cero dependencias nuevas.
- **Depende de Forge**: perfiles construidos para Codex y para OpenCode, con
  su prueba (bloque 11 del paraguas). Sin eso esta change no empieza.
- Riesgo: que un agente no ofrezca aislamiento por sesión y nunca califique.
  Entonces se declara, con la cita, y el selector lo dice. No se aplica un
  perfil «más o menos».
- Juego limpio (§2): solo mecanismos oficiales del agente; nada de escribir en
  su configuración de usuario para simular un plugin.

## Fuera de alcance

- Agentes de nivel 3 o sin ACP.
- Traducir un perfil entre harnesses dentro del IDE: lo construye Forge.
- Hooks más allá de los que cada agente admite de forma oficial.
