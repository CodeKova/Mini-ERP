# Evidencia de Paridad Visual y HTML — `ui-paridad-mostrador-pos` (`V6-12`)

- **Ruta:** `/pos/panel`
- **Puerto aislado:** `http://127.0.0.1:3112/pos/panel` (copia aislada en `data/visual/ui-paridad-mostrador-pos/erp-mini.db`; `data/erp-mini.db` principal intacto)
- **Credenciales de prueba (copia aislada):** `admin` / `Paridad-Visual-1920`
- **Tema:** **Plano Nocturno** (`1920x1080`, `deviceScaleFactor: 1`)
- **Captura actual (post-feedback usuario):** [actual-1920x1080.png](actual-1920x1080.png) (espejo de `stitch_professional_erp_frontend_interface/mostrador_pos_caja/actual-1920x1080.png`)
- **Auditoría forense (`agy` CLI, post-feedback usuario):** [auditoria-visual-agy.md](auditoria-visual-agy.md) (espejo de `stitch_professional_erp_frontend_interface/mostrador_pos_caja/auditoria-visual-agy.md`, 7 secciones validadas, 40.915 bytes)

---

## Tabla de Paridad por Zona (Post-Feedback Usuario)

| Zona | Referencia (`mostrador_pos_caja`) | Actual (`/pos/panel` en `:3112`) | Acción | Estado |
| :--- | :--- | :--- | :--- | :--- |
| **Shell / Sidebar** | Sidebar `240px`, ítems completos (`Caja`, `Mostrador POS`, `Clientes`, `Cuentas Ctes.`, `Devoluciones`), footer con divisor `1px` + ícono logout | Sidebar `240px` **sin truncamiento**, enlace RBAC `Volver a Consola Admin` con **una sola flecha SVG**. Footer `.shell-footer` | Conservado enlace RBAC `ADMIN` | **OK** |
| **Topbar** | `✓ Turno #42 abierto`, `HID ≤ 65 ms · SSE Activo`, pills utilitarios | `ADMIN / POS`, `• Turno #1 Abierto` (legible), `Estado /health`, `Atajos ?`, `Plano Nocturno T` | Utilidades reales funcionales | **OK (funcional)** |
| **Cabecera `Mostrador POS`** | `<h1>Mostrador POS</h1>` + keycaps (`F2`, `F4`, `F6`, `F9`) | 2 filas limpias: título + tira `F2`/`F4`/`F6`/`F9`; operador + acciones abajo (**sin colisión ni badge duplicado de turno**) | Corregido | **OK** |
| **Banner edición pedido** | Oculto en estado inicial | `#pos-editando-pedido-banner` oculto (`[hidden] { display: none !important; }`) | Ninguna | **OK** |
| **Buscador FTS5 y lector HID** | Card dedicada, input `44px` con ícono SVG + `<kbd>F2</kbd>`, grilla `2×2` de resultados | `.pos-card` elevada, input `.pos-search-input` (`44px`), resultados dinámicos en `.pos-search-grid` (`2×2`) con tarjetas `.pos-search-card` y `.pos-search-price` | Corregido tras feedback | **OK** |
| **Carrito en vivo** | Card elevada, badge contador de ítems, tabla 5 cols (`Producto`, `Cant.`, `Unitario`, `Subtotal`, `Quitar ×`) | `.pos-card` con `mt-5`, badge `#pos-carrito-count` (`0 ítems` / `1 ítem` / `N ítems`) conectado por JS y `.pos-cart-table` | Corregido tras feedback | **OK** |
| **Panel derecho (`Cobro directo y resumen`)** | Padding uniforme, sub-card de totales, `Total a cobrar` `22px` bold, medios aireados, input `40px`, vuelto limpio, CTAs sólidos pastel | `.pos-card` con padding uniforme, `.pos-summary-inset`, `Total a cobrar` `22px` bold tabular-nums, **medios de pago aireados** (`gap-2.5`, radio separado del texto `◉  Efectivo`, recargos semánticos), chips `Exacto`/`$ 30k`/`$ 40k`/`$ 50k`, `.pos-cash-input` (`40px`), vuelto limpio, CTAs de alto contraste y **sin barra vacía residual bajo `Enviar a Cola POS (F6)`** | Corregido tras feedback (`#pos-feedback.alert:empty { display: none; }`) | **OK** |

---

## Paridad HTML (`scripts/visual/paridad-html.mjs`)

- **Archivo JSON:** `target/unchained-swarm/ui-paridad-mostrador-pos/paridad.json`
- **Resultado:** **`27/34` (`79.4%`)** (evolución: `26/34 = 76.5%` → `27/34 = 79.4%`)
- **Presentes (27):** `Caja`, `Mostrador POS`, `Clientes`, `Cuentas Ctes.`, `Devoluciones`, `Plano Nocturno`, `Turno / Arqueo (F8)`, `Documento interno`, `Buscador FTS5 y lector HID`, `Buscar producto por nombre o código`, `Carrito en vivo`, `Limpiar (F9)`, `Producto`, `Cant.`, `Unitario`, `Subtotal`, `Quitar`, `Cobro directo y resumen`, `Descuento global (%)`, `Efectivo Sin recargo`, `Paga con ($)`, `Exacto`, `$ 30k`, `$ 40k`, `$ 50k`, `Confirmar Cobro (F4)`, `Enviar a Cola POS (F6)`.
- **Faltantes (7) — todos justificados como datos mock/dinámicos de DB:**
  1. `Disco Corte Tyrolit 115mm 7790123456011 · Stock 42 u. $ 3.250,00` → producto mock de Stitch.
  2. `Adhesivo Epoxi Poxipol 70g 7790852001420 · Stock 15 u. $ 8.900,00` → producto mock de Stitch.
  3. `Lámpara LED Philips 12W Fría 8718699654321 · Stock 29 u. $ 4.600,00` → producto mock de Stitch.
  4. `Cable Unipolar 2.5mm x10m 7791122004890 · Stock 11 u. $ 14.200,00` → producto mock de Stitch.
  5. `Cliente / Comprobante Consumidor Final · Comprobante interno M. Álvarez ... Constructora Del Valle S.R.L. ...` → selector con clientes mock de Stitch.
  6. `Débito / Transferencia Sin recargo` → medios separados reales en DB (`Tarjeta de Débito`, `Transferencia / QR`).
  7. `Crédito 3 cuotas +12,50 %` → recargo dinámico configurado en DB (en copia de prueba `Sin recargo`).

---

## Resumen de Auditoría Visual Forense (`agy` CLI — Post-Feedback)

- **Reporte completo:** [auditoria-visual-agy.md](auditoria-visual-agy.md) (`OK`, 7 secciones validadas, 40.915 bytes).
- **Confirmados como resueltos en la captura actual:**
  - Badge `#pos-carrito-count` (`0 ítems`) visible en `Carrito en vivo`.
  - Radios de `Medio de pago` aireados y separados del texto (`◉  Efectivo`, `○  Tarjeta de Débito`, etc.) con foco periwinkle `#6c8ee8`.
  - Eliminada la barra rectangular vacía debajo de `Enviar a Cola POS (F6)`.
  - CSS de grilla `2×2` (`.pos-search-grid` / `.pos-search-card` / `.pos-search-price`) servido en vivo (`CSS_GRID=True`, `CSS_EMPTY=True`).
- **Diferencias aceptadas (`ROADMAP_V6_PARIDAD_VISUAL.md` §1.4):** enlace RBAC `Volver a Consola Admin`, utilidades de topbar reales (`Estado /health`, `Atajos ?`), 7 medios de pago reales de DB, y ausencia de productos/clientes mock hardcodeados.

---

## Confirmación del usuario

- **Estado:** **APROBADA**
- **Fecha:** `2026-12-21 06:15 -03:00`
- **Entorno revisado:** `http://127.0.0.1:3112/pos/panel` (usuario: `admin` / clave en copia aislada: `123`)
- **Texto literal:** `lo veo bien, confirmacion humana aprobada`
