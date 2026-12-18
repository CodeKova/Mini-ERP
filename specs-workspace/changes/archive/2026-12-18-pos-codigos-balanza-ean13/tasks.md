# Tareas de Implementación: `pos-codigos-balanza-ean13`

## Checklist ATDD

- [x] **T1 — Parser EAN-13 de balanza y cálculo entero en dominio Rust (`src/domain/catalogo.rs`)**
  - Implementar `ModoBalanza`, `BalanzaEan13`, `validar_digito_verificador_ean13`, `parsear_ean13_balanza` y `calcular_cantidad_mili_balanza` usando `i64` y `rust_decimal::RoundingStrategy::MidpointAwayFromZero` sin `f32`/`f64`.
  - Verify: `cargo test domain::catalogo`

- [x] **T2 — Lookup exacto previo + resolución PLU en repositorio y ruta POS (`src/db/catalogo_repo.rs`, `src/web/catalogo_routes.rs`)**
  - En `GET /pos/productos/codigo/{codigo}`: buscar primero el código completo en `producto_codigos`; si da no encontrado y el código es EAN-13 de balanza válido, resolver el PLU (`PPPP` o sin ceros a la izquierda) y adjuntar `cantidad_mili_sugerida`; rechazar con `422` si el dígito verificador es inválido o el valor es `0`.
  - Verify: `cargo test catalogo_routes`

- [x] **T3 — Soporte EAN-13 de balanza en isla JS Vanilla y carrito POS (`static/busqueda-hid.js`)**
  - Exportar `validarDigitoVerificadorEan13`, `parseEan13Balanza` y `calcularCantidadMiliBalanza` en aritmética entera pura (cero `parseFloat`), actualizar `createCartState().addOrIncrement(producto, cantidadMili)` y `lookupExactCode` para aplicar `cantidad_mili_sugerida` y anunciar alertas en `aria-live`.
  - Verify: `node --test tests/js/busqueda-hid.test.js`

- [x] **T4 — Step definitions BDD y verificación integral (`tests/steps/catalogo_steps.rs`, `tests/steps/pos_mostrador_steps.rs`)**
  - Agregar los pasos faltantes en `tests/steps/` y validar toda la suite Rust + invariants + linter.
  - Verify: `cargo test --test bdd`

## Must-Be-True

- `validar_digito_verificador_ean13` rechaza cualquier código de 13 dígitos cuyo dígito verificador módulo 10 no coincida.
- Un código `2x...` cargado literalmente en `producto_codigos` siempre resuelve por coincidencia exacta antes que por parseo PLU.
- El cálculo de `cantidad_mili_sugerida` por gramos (`20`) o por importe (`21`) usa exclusivamente enteros `i64` / `rust_decimal` con `MidpointAwayFromZero` y cero `f32`/`f64` o `parseFloat(`.
- Todas las compuertas pasan en verde: `cargo clippy --all-targets -- -D warnings`, `cargo test`, `node --test tests/js/busqueda-hid.test.js` y `npx unchained check-invariants`.
