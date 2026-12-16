# Propuesta: `dashboard-alertas-y-backups`

> **Tier de riesgo:** Tier 2 — Internal / Operational Flow (panel gerencial de 6 indicadores, alertas `< 5 ms`, transición automática de estados de productos y rutina automatizada de backups 3-2-1 con `VACUUM INTO`).

## Why

Hoy `/admin/panel` solo muestra un *placeholder* sin visibilidad entre ventas devengadas y dinero real percibido, no existe un panel consolidado de alertas operativas en `< 5 ms`, los productos sin rotación permanecen mezclados sin ciclo de vida automático y el sistema carece de rutina automatizada de backups 3-2-1 validados.

## What Changes

- **Migración `0008_dashboard_alertas_y_backups.sql` (`src/db/migrations.rs`):** Agrega `productos.estado` (`ACTIVO`, `SIN_ROTACION`, `INACTIVO`) sincronizado con `activo` mediante triggers, umbrales configurables en `config_comercio` (`dias_sin_rotacion`, `desvio_margen_alerta_bp`), tabla inmutable *append-only* `backup_historial` e índices parciales/compuestos para lecturas en `< 5 ms`.
- **Dominio y repositorios (`src/domain/dashboard.rs`, `backups.rs`, `src/db/dashboard_repo.rs`, `backup_repo.rs`):** Cálculo de los 6 KPIs (ventas devengadas, dinero real percibido, transferencias `PENDIENTE`, margen bruto estimado, deuda CC a cobrar y deuda a proveedores) con `i64` y `rust_decimal` (cero `f32`/`f64`), evaluación de alertas `< 5 ms`, máquina de estados de productos y reactivación automática ante compras o ventas en `compras_repo.rs` y `ventas_repo.rs`.
- **Backups 3-2-1 sin bloquear Caja (`src/cli.rs`, `src/config.rs`, `src/main.rs`):** Triple disparo (scheduler diario en `erp-mini serve`, CLI `erp-mini backup`, manual en `/admin/backups`). Ejecuta `VACUUM INTO` en conexión snapshot dedicada dentro del mismo proceso OS hacia `.tmp`, valida `PRAGMA integrity_check;`, `PRAGMA foreign_key_check;` y conteo no decreciente de `ventas`, aplica retención GFS `7d / 4s / 12m` y copia opcional a `ERP_BACKUP_EXTERNAL_DIR` (`COPIA_EXTERNA_PENDIENTE` si está desconectado).
- **Web SSR/HTMX (`src/web/`, `templates/admin/`):** Reemplaza `/admin/panel` y agrega `/admin/alertas` y `/admin/backups` bajo `RequireAdmin`, alineados a `static/app.css` (`/professional`).

## Non-goals

- Emisión fiscal directa ARCA (WSFEv1) o reportes BI / exportación PDF avanzada.
- Sincronización cloud directa o alojamiento de la base `.db` viva en Google Drive/OneDrive.
- Restauración automática en caliente sin detener el servicio `erp-mini`.

## Falsified by

1. Algún KPI usa `f32`/`f64` o mezcla ventas devengadas con transferencias `PENDIENTE` o cobros revertidos.
2. Las consultas de alertas superan `5 ms` o carecen de índices dedicados.
3. La transición automática rompe la búsqueda FTS5 para `SIN_ROTACION` o no reactiva a `ACTIVO` tras una compra.
4. `VACUUM INTO` corre dentro de `DbWriter` bloqueando ventas, o persiste copias con fallo de integridad/conteo decreciente.
5. Usuarios `CAJA` o `VENDEDOR` acceden a rutas de dashboard, alertas o backups.

## Open Questions

- ¿Cuál será el destino externo por defecto del backup 3-2-1 en el local piloto (pendrive USB montado vs. carpeta sincronizada externa)? (`owner: Operaciones`, `trigger: Previo a despliegue piloto`)
