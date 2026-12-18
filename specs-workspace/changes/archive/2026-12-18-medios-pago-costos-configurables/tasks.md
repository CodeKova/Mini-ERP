# Tareas de Implementación: `medios-pago-costos-configurables`

## Must-Be-True
- **MBT-01:** La migración `0012_medios_pago_costos.sql` crea `medios_pago`, agrega las columnas de desglose en `ventas` y `venta_pagos`, aplica el seed idempotente y preserva intactas las ventas históricas.
- **MBT-02:** Todo cálculo de recargo/descuento porcentual (`recargo_bp` en `-10_000..=30_000`) y costo fijo (`costo_fijo_centavos >= 0`) se ejecuta exclusivamente en backend con `i64` + `rust_decimal` (`RoundingStrategy::MidpointAwayFromZero`), sin `f32`/`f64` ni `parseFloat(`.
- **MBT-03:** `POST /caja/ventas` acepta `medio_pago_id` opcional manteniendo 100 % de compatibilidad con el contrato previo, valida `activo = 1`, `requiere_cliente`, `requiere_cuenta_transferencia`, y persiste `subtotal_neto_centavos`, `recargo_total_centavos`, `total_centavos` y los campos de `venta_pagos`.
- **MBT-04:** `/admin/medios-pago` permite a `ADMIN` gestionar medios y costos en tiempo real con HTMX (sin JSON crudo y con advertencia legal en tarjeta 1 cuota con recargo != 0), rechazando con `403` al rol `CAJA` e impidiendo desactivar el último medio `EFECTIVO` activo.

---

## Tareas

1. **Migración `0012_medios_pago_costos.sql` y registro en `src/db/migrations.rs`**
   - Crear `migrations/0012_medios_pago_costos.sql` con tabla `medios_pago`, columnas de desglose en `ventas` y `venta_pagos`, backfill de ventas previas y seed idempotente.
   - Registrar la migración en `MIGRATIONS` dentro de `src/db/migrations.rs`.
   - `Verify:` `cargo test migration`

2. **Aritmética monetaria con signo y pruebas unitarias en `src/domain/money.rs`**
   - Implementar `calcular_ajuste_medio_pago(base, recargo_bp, costo_fijo)` y `parsear_porcentaje_a_bp` (si no existe) usando `i64` + `rust_decimal` (`MidpointAwayFromZero`), sin `f32`/`f64`.
   - `Verify:` `cargo test money::tests`

3. **Dominio y repositorio de medios de pago (`src/domain/medios_pago.rs`, `src/db/medios_pago_repo.rs`)**
   - Implementar modelos, validaciones (`-10_000..=30_000` bp, `costo_fijo_centavos >= 0`, protección del último `EFECTIVO` activo) y CRUD transaccional sobre `DbWriter` / `DbReader`.
   - `Verify:` `cargo test medios_pago`

4. **Integración en ventas atómicas y comprobantes (`src/domain/ventas.rs`, `src/db/ventas_repo.rs`)**
   - Agregar `medio_pago_id: Option<i64>` a `PagoVentaInput` y campos de desglose a `VentaConfirmada`.
   - Resolver `medios_pago` en `registrar_venta`, validar requisitos (`activo`, `cliente_id`, `cuenta_destino_id`), calcular `recargo_centavos`, actualizar `ventas` y `venta_pagos`, y reflejar el desglose en `comprobantes`.
   - `Verify:` `cargo test --test bdd -- ventas`

5. **Rutas HTTP/HTMX y plantilla Blueprint Técnico (`src/web/medios_pago_routes.rs`, `templates/admin/medios_pago.html`, `templates/partials/shell.html`)**
   - Implementar `GET /admin/medios-pago`, `POST /admin/medios-pago`, `POST /admin/medios-pago/{id}` (con `RequireAdmin` y negociación HTMX vs JSON) y `GET /caja/medios-pago` (JSON para terminales `CAJA`/`ADMIN`).
   - Construir `templates/admin/medios_pago.html` y parcial de fila aplicando Blueprint Técnico y Modern Web Guidance (unidades humanas `%` y `$`, `<dialog>` nativo, `<th scope>`, `tabular-nums`, aviso legal 1 cuota).
   - `Verify:` `cargo clippy --all-targets -- -D warnings`

6. **Step definitions BDD y compuertas finales (`tests/steps/medios_pago_steps.rs`, `tests/steps/mod.rs`)**
   - Implementar los pasos BDD faltantes de `medios-pago-costos-configurables.feature` reutilizando los existentes.
   - `Verify:` `cargo test; npx unchained check-invariants`
