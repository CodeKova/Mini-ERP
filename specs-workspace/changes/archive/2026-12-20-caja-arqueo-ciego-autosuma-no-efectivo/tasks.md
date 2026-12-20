# Tareas de Implementación (`caja-arqueo-ciego-autosuma-no-efectivo`)

## Lista de Tareas

- [x] **T1 — Dominio monetario de medios no efectivos (`src/domain/caja.rs`):**
  - Definir `ResumenNoEfectivoTurno` (`i64`, `Default`, `Serialize`) y `calcular_total_no_efectivo` usando `sumar_centavos`.
  - Extender `CierreCajaOperador` con `no_efectivo: ResumenNoEfectivoTurno` (manteniendo ausentes `saldo_teorico_centavos` y `diferencia_centavos`).
  - Extender `DetalleArqueoAdmin` con `no_efectivo: ResumenNoEfectivoTurno` y `total_recaudado_centavos: Option<i64>`.
  - Agregar tests unitarios cubriendo suma exacta `i64`, turno en cero y transferencia pendiente/verificada.
  - **Verify:** `cargo test --lib domain::caja`

- [x] **T2 — Repositorio SQLite de autosuma no efectiva (`src/db/caja_repo.rs`):**
  - Implementar `sumar_componentes_no_efectivos(conn, turno_id)` agregando `venta_pagos` (`TARJETA`, `TRANSFERENCIA` separada en `VERIFICADA` vs `PENDIENTE`/`NULL`, `CUENTA_CORRIENTE`) y `cc_movimientos` (`TARJETA`, `TRANSFERENCIA` netos de `REVERSION`).
  - Integrarlo en `cerrar_turno_ciego` y `obtener_arqueo_admin` sin migración destructiva.
  - Agregar test sobre disco real (`TempDir`) verificando: (a) desglose exacto multi-lote con ventas y cobros CC + reversión, (b) búsqueda/registro con motivo no-ASCII `es-AR` (`Ñ`, `Á`, `É`, ej. `"Señalización / Ñandú — Crédito Ágil"`), y (c) `EXPLAIN QUERY PLAN` de ambas consultas SQL por `turno_id`.
  - **Verify:** `cargo test --lib db::caja_repo`

- [x] **T3 — Rutas HTTP/HTMX y plantillas MiniJinja (`src/web/caja_routes.rs`, `templates/caja/panel.html`, `templates/pos/panel.html`, `templates/caja/arqueo.html`):**
  - Actualizar `cerrar_turno_handler` (rama HTMX) para informar en pesos (`$`) la autosuma de medios no efectivos y su desglose básico sin revelar saldo teórico ni diferencia.
  - Actualizar `templates/caja/panel.html` y `templates/pos/panel.html` con nota concisa indicando que el operador solo cuenta e ingresa el efectivo físico y los medios no efectivos se suman automáticamente.
  - Actualizar `templates/caja/arqueo.html` (`ADMIN`) para mostrar KPIs de `Total no efectivo` y `Total recaudado`, las filas de `Cobros CC en efectivo` y `Devoluciones en efectivo`, el desglose de medios no efectivos y una advertencia visual si `transferencias_pendientes_centavos > 0`.
  - Respetar unidades humanas (`| ars`, sin `centavos`/`ctvs`, `Mili-unidad` ni `Basis Points`).
  - **Verify:** `cargo test --lib web::caja_routes`

- [x] **T4 — Step definitions BDD y validación integral (`tests/steps/caja_steps.rs` o archivo dedicado sin alterar aserciones existentes):**
  - Implementar los nuevos pasos declarativos de `features/caja-arqueo-ciego-autosuma-no-efectivo.feature` reutilizando pasos existentes de `caja_steps.rs` y `ventas_steps.rs`.
  - Ejecutar suite completa, clippy e invariantes.
  - **Verify:** `cargo test; cargo clippy --all-targets -- -D warnings; npx unchained check-invariants`

## Must-Be-True

- `CierreCajaOperador` (JSON y respuesta HTMX para `CAJA`) **nunca** expone `saldo_teorico_centavos` ni `diferencia_centavos` (`Arqueo Ciego`).
- Todo cálculo monetario usa `i64` (`sumar_centavos`), con `0` ocurrencias de `f32`/`f64`/`parseFloat`.
- Las transferencias `VERIFICADA` y `PENDIENTE` (incluyendo `NULL` defensivo) se desglosan por separado y ambas suman en `total_no_efectivo_centavos`.
- Los cobros de `cc_movimientos` en `TARJETA` y `TRANSFERENCIA` se suman netos de `REVERSION`.
- Turno sin pagos no efectivos devuelve `0` en todos los campos de `no_efectivo`.
- `CAJA` recibe `403 Forbidden` al consultar `/admin/caja/turnos/{id}/arqueo`, y un segundo cierre sobre turno `CERRADO` recibe `409 Conflict`.
- Se verifica al menos 1 caso no-ASCII `es-AR` (`Ñ`, `Á`, `É`) en movimientos/observaciones del turno en `src/db/caja_repo.rs` y se inspecciona `EXPLAIN QUERY PLAN` de las consultas agregadas por `turno_id`.
- Las plantillas UI (`templates/caja/arqueo.html`, `panel.html`) no filtran `centavos`, `ctvs`, `Mili-unidad` ni `Basis Points`.
