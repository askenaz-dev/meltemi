# Tasks — apk-en-la-release

Vía completa. Un commit atómico por tarea, con referencia
`(apk-en-la-release N.M)` y sin trailers de co-autoría. Ninguna clave de
publicación entra a este repositorio ni a sus workflows en esta change: la
firma de publicación es de `firma-de-plataforma`.

## 1. El build

- [x] 1.1 `release.yml`: el job `package-android` con el toolchain del design
  D2, clippy para el target (D6), el APK sin firmar medido contra
  `MELTEMI_APK_BUDGET_BYTES` y subido como `android-unsigned`, que `publish` no
  recoge (D1, D3, D4) — escenarios «APK sobre el techo falla» y «Sin firma de
  publicación la release sale sin APK»; gate: los controles estructurales de
  workflows
- [x] 1.2 `build.yml`: la pierna de Android con el mismo toolchain y techo, la
  firma efímera generada y destruida en la ejecución, y el APK con el resto de
  los artefactos de integración (D1, D4) — escenario «Push a main deja el APK
  descargable»
- [x] 1.3 `scripts/unsigned-build-notice.txt`: el párrafo de la firma efímera
  (D4)
- [x] 1.4 `core/meltemid/tests/release.rs`: el presupuesto del APK igual en
  los dos workflows, y el nombre `android-unsigned` fuera del patrón que
  recoge `publish` (D3, D4)
- [x] 1.5 El manifiesto omite el APK cuando falta la firma. La publicación del
  APK conserva el estado declarado hasta la prueba en un teléfono real.

## 2. Los documentos

- [x] 2.1 `mobile/README.md`: CI lo compila en las dos rutas; dónde bajar el
  APK de integración y qué significa su firma; el build local sin cambios
- [x] 2.2 `docs/release.md`: `meltemi-companion-Android.apk` en la tabla de
  assets, publicado solo firmado; en inglés y en el resumen en español
- [x] 2.3 `docs/prueba-de-uno.md`: el paso 12 opcional, el compañero en un
  teléfono, con la fila de la plantilla del informe (D7)

## 3. Verificación

- [x] 3.1 La integración de Android produjo APK de 15 349 955 bytes (arm64)
  y 15 100 096 bytes (x86-64), ambos bajo el tope y con su SHA-256 verificado.
  El APK x86-64 devolvió `Success` al instalar en Android 35 y mostró la
  pantalla de vinculación. [Build de main](https://github.com/askenaz-dev/meltemi/actions/runs/49029126505).
- [ ] 3.2 *(mantenedor)* La corrida en un teléfono real con el APK de la
  primera release que lo publique, y su informe en `docs/qa/` (D7) —
  escenarios «La corrida en el teléfono queda escrita» y «Sin informe del
  teléfono no se declara publicado»
- [ ] 3.3 `meltemi validate` y `verify`; archivar
