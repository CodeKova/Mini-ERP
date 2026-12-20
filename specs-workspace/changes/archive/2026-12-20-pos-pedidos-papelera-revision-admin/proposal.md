# Propuesta: Papelera de Pedidos POS con Revisión de Admin (`pos-pedidos-papelera-revision-admin`)

- **Change ID:** `pos-pedidos-papelera-revision-admin`
- **Risk Tier:** `Tier 3` (crítico de negocio: nueva migración SQLite, máquina de estados de `Pedido POS`, RBAC `ADMIN`/`CAJA`, auditoría inmutable y nueva vista operativa)
- **Horizonte:** `now` (promovido desde `Next Increment` · `[V4-01]`)
- **Referencia:** `ROADMAP_V4.md §2.1` · `OQ-V4-01` (resuelta `Opción A`, 2026-12-20)

## Why

Hoy, cuando un operador (`CAJA` o `ADMIN`) cancela un `Pedido POS` pendiente o tomado, el registro pasa a estado `CANCELADO` sin dejar motivo, operador responsable ni instancia de revisión. Un descarte silencioso dificulta detectar errores de operación, intentos de cancelación reiterados o pedidos abandonados que convendría recuperar. Necesitamos enviar esos pedidos a una papelera de auditoría con motivo obligatorio para que `ADMIN` los revise, los marque como revisados o los restaure de forma trazable.

## What Changes

- **Persistencia aditiva (`migrations/0014_pedidos_papelera_auditoria.sql`):** agrega `en_papelera` a `pedidos` (default `0`) y crea `pedidos_papelera` con índice para listar por estado de revisión y fecha, sin alterar `CHECK` existentes ni afectar stock o ventas.
- **Dominio y repositorio (`src/domain/pedidos.rs`, `src/db/pedidos_repo.rs`):** agrega operaciones `enviar_pedido_a_papelera`, `listar_pedidos_papelera`, `revisar_pedido_papelera` y `restaurar_pedido_papelera`, con validación de motivo (`3..=240` chars), titularidad/vencimiento de bloqueo (`>= 10 min`) y auditoría inmutable en `admin_auditoria`.
- **Rutas HTTP/HTMX y RBAC (`src/web/pedidos_routes.rs`):** expone envío a papelera desde `/pos/pedidos/{id}/papelera` y `/caja/pedidos/{id}/papelera` (`RequirePos`/`RequireCaja`), y la bandeja/acciones exclusivas de `ADMIN` en `/admin/pedidos-papelera` (`RequireAdmin`).
- **UI Blueprint Técnico:** agrega enlace en `templates/partials/shell.html`, plantilla `templates/admin/pedidos_papelera.html` (con `<search>` y filtros) y flujo de motivo obligatorio en `templates/caja/panel.html` / `static/pedidos-pos.js`.

## Non-goals

- No permite enviar a papelera un `Pedido POS` ya `COBRADO` (para eso existe `Devolución` / `Asiento Compensatorio`).
- No permite borrado físico (`DELETE`) de pedidos ni de registros de auditoría desde la interfaz.
- No edita ítems ni cantidades de un `Pedido POS` tomado (alcance de `V4-02`: `pos-editar-pedido-tomado-en-panel`).
- No modifica `source_of_truth.md` ni las invariantes del núcleo (`INV-DB-*`, `INV-MONEY-*`, `INV-SEC-*`).

## Falsified by

- Un `Pedido POS` enviado a papelera modifica `stock_mili`, inserta en `stock_movimientos` o crea registros en `ventas`.
- Se acepta enviar a papelera un pedido con motivo vacío/solo espacios o con menos de 3 caracteres.
- Una terminal ajena puede enviar a papelera un pedido `EN_PROCESO` con bloqueo vigente (`< 10 min`).
- Un usuario `CAJA` accede a `/admin/pedidos-papelera` o ejecuta acciones de revisión/restauración sin recibir `403`.
- Un `Pedido POS` `COBRADO` es aceptado en papelera o una restauración omite el registro en `admin_auditoria`.

## Open Questions

| ID | Incógnita | Owner | Trigger |
| :--- | :--- | :--- | :--- |
| `OQ-V4-01` | Cerrada (`Opción A`, 2026-12-20): estados `PENDIENTE`/`EN_PROCESO`, motivo obligatorio (`3..=240`), `ADMIN` audita/revisa/restaura a `PENDIENTE`. | Product Owner | Cerrada en `spec-interview`. |
