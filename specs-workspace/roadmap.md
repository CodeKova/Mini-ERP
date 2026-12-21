# Roadmap (`erp-mini`)

> Semilla inicial derivada de la Sección 6 de [source_of_truth.md](../source_of_truth.md) (`v0.4-active`).
> Evolución v2.0 (UI "Blueprint Técnico" + RBAC `ADMIN`/`CAJA`) derivada de [UI.md](../UI.md) (decisiones `now` congeladas tras `spec-interview`: `1A 2A 3A 4A 5A`). Prototipos canónicos: `docs/design/blueprint-admin.html` y `docs/design/blueprint-caja.html`. Definition of Done común: [UI.md §7](../UI.md).
> Evolución v3.0 (Mostrador POS Operativo, Reactividad HTMX, Medios de Pago con Costos y Catálogo Vivo) derivada de [POS_OPERATIVO_V3.md](../POS_OPERATIVO_V3.md) (decisiones congeladas tras entrevista: `1A`, `2` por análisis de `catalogo.csv`, `3A`, `4A`, `5A`, `6A`). Definition of Done v3.0: [POS_OPERATIVO_V3.md §5](../POS_OPERATIVO_V3.md).
> Evolución v4.0 (Papelera y Edición de Pedidos POS, Arqueo Ciego No-Efectivo, Squircle de Montos, Proveedores HID y SEPA/MCP) derivada de [ROADMAP_V4.md](../ROADMAP_V4.md) (pendiente de resolución `OQ-V4-01`..`OQ-V4-06`). Índice por incremento: [ROADMAP_V4.md §Índice](../ROADMAP_V4.md#índice-de-referencias-por-incremento). Definition of Done v4.0: [ROADMAP_V4.md §5](../ROADMAP_V4.md#5-criterios-de-aceptación-y-definition-of-done-v40).
> Evolución v5.0 (UI "Mini-ERP Ledger" — Integración Stitch 15 pantallas, offline-first sin CDNs externos, compilación estática Tailwind + `darkMode: 'class'` Plano Nocturno/Papel Técnico, layouts base `admin.html` / `caja.html` y `/admin/inventario` con ajustes manuales auditados en SQLite).
> Evolución v6.0 (Paridad Visual y HTML 1:1 Stitch — 15 pantallas, una spec por carpeta con puerto dedicado `3101`–`3115`, auditoría visual forense con `agy` CLI y doble compuerta: paridad HTML + paridad visual real confirmada por el usuario) derivada de [ROADMAP_V6_PARIDAD_VISUAL.md](../ROADMAP_V6_PARIDAD_VISUAL.md). Hallazgos baseline: [HALLAZGOS_BASELINE.md](../docs/design/stitch-referencias/HALLAZGOS_BASELINE.md). Prompt forense `agy`: [PROMPT_AGY_COMPARACION.md](../docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md).

## Active Increment

1. **`ui-paridad-acceso-login`** *(Depende de: `ui-stitch-paridad-visual-y-navegacion` — completado)*:
   - Carpeta Stitch `acceso_al_sistema_login` · Ruta `/login` · Puerto `3101` · Índice [`V6-01`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-01)
   - Alcance: herramienta compartida `scripts/visual/` (incluye `comparar-agy.ps1`) + fix global `.btn`/pills + paridad HTML con `code.html` + auditoría visual forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3101` al cerrar apply).
2. **`ui-paridad-consola-gerencial`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `consola_gerencial_admin` · Ruta `/admin/panel` · Puerto `3102` · Índice [`V6-02`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-02)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3102` al cerrar apply).
3. **`ui-paridad-alertas-operativas`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `alertas_operativas_admin` · Ruta `/admin/alertas` · Puerto `3103` · Índice [`V6-03`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-03)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3103` al cerrar apply).
4. **`ui-paridad-inventario-stock`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `inventario_y_stock_admin` · Ruta `/admin/inventario` · Puerto `3104` · Índice [`V6-04`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-04)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3104` al cerrar apply).
5. **`ui-paridad-compras`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `compras_y_proveedores_admin` · Ruta `/admin/compras` · Puerto `3105` · Índice [`V6-05`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-05)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3105` al cerrar apply).
6. **`ui-paridad-proveedores`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `proveedores_admin` · Ruta `/admin/proveedores` · Puerto `3106` · Índice [`V6-06`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-06)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3106` al cerrar apply).
7. **`ui-paridad-remarcador-precios`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `remarcador_de_precios_admin` · Ruta `/admin/remarcador` · Puerto `3107` · Índice [`V6-07`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-07)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3107` al cerrar apply).
8. **`ui-paridad-codigos-sku`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `c_digos_sku_admin` · Ruta `/admin/codigos` · Puerto `3108` · Índice [`V6-08`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-08)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3108` al cerrar apply).
9. **`ui-paridad-medios-pago`** *(Depende de: `ui-paridad-acceso-login`)*:
   - Carpeta Stitch `medios_de_pago_admin` · Ruta `/admin/medios-pago` · Puerto `3109` · Índice [`V6-09`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-09)
   - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3109` al cerrar apply).
10. **`ui-paridad-backups-3-2-1`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `backups_3_2_1_admin` · Ruta `/admin/backups` · Puerto `3110` · Índice [`V6-10`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-10)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3110` al cerrar apply).
11. **`ui-paridad-sistema-usuarios`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `sistema_y_usuarios_admin` · Ruta `/admin/sistema` · Puerto `3111` · Índice [`V6-11`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-11)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3111` al cerrar apply).
12. **`ui-paridad-mostrador-pos`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `mostrador_pos_caja` · Ruta `/pos/panel` · Puerto `3112` · Índice [`V6-12`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-12)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3112` al cerrar apply).
13. **`ui-paridad-caja-arqueo-ciego`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `caja_y_arqueo_ciego_caja` · Ruta `/caja/panel` · Puerto `3113` · Índice [`V6-13`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-13)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3113` al cerrar apply).
14. **`ui-paridad-cuentas-corrientes-clientes`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `cuentas_corrientes_y_clientes_caja` · Ruta `/caja/cuentas-corrientes` (+ `/caja/clientes`) · Puerto `3114` · Índice [`V6-14`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-14)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3114` al cerrar apply).
15. **`ui-paridad-devoluciones`** *(Depende de: `ui-paridad-acceso-login`)*:
    - Carpeta Stitch `devoluciones_caja` · Ruta `/caja/devoluciones` · Puerto `3115` · Índice [`V6-15`](../ROADMAP_V6_PARIDAD_VISUAL.md#v6-15)
    - Alcance: paridad HTML con `code.html` + comparación forense con `agy` CLI + paridad visual real confirmada por el usuario (servidor en puerto `3115` al cerrar apply).

## Next Increment

_(Sin ítems pendientes en Next Increment.)_

### Open Questions

| ID | Incógnita | Ítem | Owner | Trigger |
| :--- | :--- | :--- | :--- | :--- |
| `OQ-V3-01` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-18):** Estructura por defecto `20PPPPGGGGGGV` (prefijo `20`, PLU de 4 dígitos `PPPP`, peso en gramos `GGGGGG` = `cantidad_mili` en `i64` sin `f64`), con soporte configurable para prefijo de importe `21PPPPIIIIIIV` (o modo importe) que deriva `cantidad_mili` entera con redondeo Half-Up; lookup exacto previo del código completo antes de extraer PLU y validación estricta de dígito verificador EAN-13. | `pos-codigos-balanza-ean13` | Operaciones / Producto | Cerrado previo a `/spec-propose`. |
| `OQ-V3-02` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-18):** El resumen post-cobro en `/pos/panel` (`#pos-post-cobro-card`) no abre automáticamente `@media print`; espera clic explícito o atajo del cajero (`Imprimir comprobante` / `data-print-doc` poblando `#dlg-doc` con la venta confirmada) y se oculta/limpia automáticamente al iniciar el siguiente escaneo HID o agregar un producto al carrito. | `pos-atajos-cliente-rapido-y-ticket-postcobro` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-NEXT-01` | **Resuelto en entrevista autónoma (`1A 2A 3A 4A 5A`, 2026-12-18):** CRUD acotado a usuarios `CAJA` (alta, activar/desactivar y reset de contraseña con revocación atómica de sesiones) protegido por PIN Supervisor `Argon2id` y `admin_auditoria`, más rotación de PIN del `ADMIN` autenticado validando contraseña actual y PIN vigente (`4–8` dígitos). | `admin-sistema-usuarios-caja-y-pin` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-NEXT-02` | **Resuelto (2026-12-18):** Smoke test ejecutado en navegador embebido (`Chrome/152.0.7977.167`): `/login` + 8/8 recursos locales `200 OK` sin errores de consola/red, toggle de contraseña y renderizado Blueprint verificados (`static/app.css` incluye además fallbacks `@supports not`). | `ui-blueprint-tokens-shell-y-login` | Tech Lead | Cerrado previo a `/spec-verify`. |
| `OQ-NEXT-03` | **Resuelto (2026-12-18):** El comparador por Costo Aterrizado y el Remarcador Masivo/CSV se derivan de la gramática Blueprint Técnico existente (`static/app.css`, `templates/components/macros.html`) sin agregar vistas nuevas en `docs/design/blueprint-admin.html` (`1A 2A 3A 4A 5A`). | `ui-blueprint-compras-proveedores-remarcador` | Product Owner | Cerrado en `spec-propose`. |
| `OQ-NEXT-04` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-18):** Auditoría WCAG 2.2 AA 100% offline mediante cálculo determinista de contraste (`>= 4.5:1` texto, `>= 3:1` UI/bordes) + aserciones estructurales en `cargo test` (`tests/steps/web_ui_steps.rs`) y smoke test manual de teclado (`Tab`/`Esc`/`F2..F9`), con umbral de `0` violaciones AA bloqueantes en ambos temas. | `ui-blueprint-wcag-fallbacks-y-limpieza` | Tech Lead | Cerrado previo a `/spec-apply`. |
| `OQ-V4-01` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-20):** Solo `Pedido POS` en estado `PENDIENTE` o `EN_PROCESO` (respetando titularidad del bloqueo `terminal_lock_id` o vencimiento `>= 10 min`) puede enviarse a papelera; motivo obligatorio (`3..=240` caracteres tras `trim`); `ADMIN` puede auditar, marcar como revisado (con nota opcional) o restaurar a `PENDIENTE` sin bloqueo de terminal, registrando cada acción en `admin_auditoria` y sin alterar stock ni movimientos monetarios. | `pos-pedidos-papelera-revision-admin` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-V4-02` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-20):** Al editar un `Pedido POS` tomado (`EN_PROCESO` y `en_papelera = 0`) por la terminal titular en `/pos/panel`, los ítems originales conservan su `precio_unitario_centavos` congelado al modificar unidades o descuentos (dentro del tope del rol), mientras que los nuevos ítems agregados usan el `precio_venta_centavos` vigente del catálogo (rechazando si es `<= 0`). El guardado es explícito y atómico vía `PUT /caja/pedidos/{id}/items` (renovando `locked_at` sin afectar stock); si el operador libera el pedido tras guardar cambios, persisten los cambios guardados al volver a `PENDIENTE` sin bloqueo de terminal, y cualquier edición no guardada en el navegador se descarta. | `pos-editar-pedido-tomado-en-panel` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-V4-03` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-20):** El operador `CAJA` solo cuenta billetes e ingresa el efectivo físico (`conteo_fisico`); al confirmar el cierre, el backend autosuma en `i64` los medios no efectivos del turno (`TARJETA`, `TRANSFERENCIA` desglosando `VERIFICADA` y `PENDIENTE`, `CUENTA_CORRIENTE` y cobros CC no efectivos netos de `REVERSION`) y devuelve ese resumen al operador y el desglose completo a `ADMIN`, manteniendo **estrictamente ocultos** `saldo_teorico_centavos` y `diferencia_centavos` para `CAJA` (alineado con `source_of_truth.md` §3.2). Cálculo determinístico sin nueva migración destructiva. | `caja-arqueo-ciego-autosuma-no-efectivo` | Product Owner / Operaciones | Cerrado previo a `/spec-propose`. |
| `OQ-V4-05` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-20):** `razon_social` obligatoria y `cuit` (único si no es nulo), `telefono`, `email`, `direccion`, `contacto_nombre` y `notas` opcionales (`#[serde(default)]`) preservando compatibilidad con `ingesta_repo`, `mcp_repo` y `compras_steps`. Relación producto–proveedor **N:M** en `producto_proveedores(producto_id, proveedor_id, creado_ts, PRIMARY KEY (producto_id, proveedor_id))` con índice `idx_producto_proveedores_proveedor_id` (`ON DELETE CASCADE`). Escaneo en cadena USB HID **idempotente y no bloqueante**: código ya asignado devuelve `200 OK` (`ya_asignado: true`) + aviso informativo en `aria-live`; código inexistente o inactivo devuelve `404 Not Found` + error en `aria-live`; en todos los casos limpia y conserva el foco en el input HID. | `admin-proveedores-contacto-y-asignacion-hid` | Product Owner / Tech Lead | Cerrado previo a `/spec-propose`. |
| `OQ-V4-06` | **Resuelto en entrevista autónoma (`Opción A`, 2026-12-20):** El motor SEPA (Python `>= 3.9`, solo biblioteca estándar) se versiona en `scripts/sepa/sepa_importer.py` junto con wrappers delgados `scripts/sepa/sepa-import.sh` (bash) y `scripts/sepa/sepa-import.ps1` (PowerShell) y plantilla `scripts/sepa/config.example.json` sin token, manteniendo `/.sepa-import/`, `/*.zip`, `.mcp.json` y `.env` ignorados en `.gitignore`. La autodescarga consulta el endpoint público CKAN `package_show?id=sepa-precios` (con fallback a parsing HTML de enlaces `.zip`), descarga por streaming a `.part` validando `zipfile.is_zipfile()` antes de renombrar atómicamente (`os.replace`), y ante caída de red/timeout/cambio de formato falla explícitamente con código distinto de cero indicando `--zip <ruta-local>` (o fallback explícito con `--fallback-local`). | `docs-mcp-y-script-sepa-autodescarga` | Tech Lead | Cerrado previo a `/spec-propose`. |
| `OQ-V6-01` | **Resuelto (2026-12-20):** Las capturas de vistas de caja se realizan como usuario `ADMIN`; el enlace RBAC `Volver a Consola Admin` presente en el sidebar es una diferencia aceptada. | `ui-paridad-*` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-V6-02` | **Resuelto (2026-12-20):** Cada spec trabaja sobre una copia aislada en `data/visual/<change-id>/erp-mini.db` generada vía `erp-mini backup` + `erp-mini reset-admin --username admin --password Paridad-Visual-1920`, sin tocar `data/erp-mini.db` real ni sus API tokens MCP. | `ui-paridad-*` | Tech Lead | Cerrado previo a `/spec-propose`. |
| `OQ-V6-03` | **Resuelto (2026-12-20):** La herramienta compartida `scripts/visual/` usa `playwright-core` con `channel: 'msedge'` (sin descarga de navegadores), viewport `1920x1080`, `deviceScaleFactor: 1` e incluye `paridad-html.mjs` (excluyendo ligaduras `.material-symbols-outlined`); se crea en `ui-paridad-acceso-login` (`V6-01`). | `ui-paridad-acceso-login` | Tech Lead | Cerrado previo a `/spec-propose`. |
| `OQ-V6-04` | **Resuelto (2026-12-20):** El servidor de cada spec queda corriendo en su puerto dedicado `3101`–`3115` usando una copia local del binario (`data/visual/<id>/bin/erp-mini.exe`) y requiere confirmación visual del usuario antes de cerrar. | `ui-paridad-*` | Tech Lead | Cerrado previo a `/spec-propose`. |
| `OQ-V6-05` | **Resuelto (2026-12-20):** `/spec-verify` y `/spec-archive` son *fail-closed* si falta la confirmación explícita del usuario (fecha y texto literal) registrada en `specs-workspace/changes/<id>/evidencia/paridad.md`. | `ui-paridad-*` | Product Owner | Cerrado previo a `/spec-propose`. |
| `OQ-V6-06` | **Resuelto (2026-12-20):** Cada comparación visual de las 15 specs v6 ejecuta obligatoriamente `agy` CLI (`agy --print --output-format text --disable-slash-commands --mode plan --add-dir ...`), requiere sesión activa (`agy login`) y guarda `auditoria-visual-agy.md` (7 secciones forenses) al mismo nivel que las capturas con espejo en `evidencia/auditoria-visual-agy.md`, según [PROMPT_AGY_COMPARACION.md](../docs/design/stitch-referencias/PROMPT_AGY_COMPARACION.md). | `ui-paridad-*` | Tech Lead | Cerrado previo a `/spec-propose`. |

## Future Possibilities

- Listas de precios diferenciadas (ej. Mostrador / Gremio / Mayorista) sobre el catálogo base.
- Constancia opcional de entrega parcial en Cuentas Corrientes y exportación de resúmenes por WhatsApp/PDF.
- Módulo opcional y desacoplado de facturación electrónica (ARCA WSFEv1) en caso de que el comercio decida abandonar su facturador externo.
- `ui-blueprint-impresion-termica-y-telemetria-lan`: plantillas configurables de ticket 58/80 mm (HTML `@media print`, sin ESC/POS) y monitor en vivo de terminales `CAJA` conectadas en la LAN dentro de `/admin/sistema`.
- **`[V4-F1]` `modulo-gestion-inventario`**: Módulo integral de gestión de inventario (conteos físicos/cíclicos, ajustes manuales auditados por merma o diferencia, stock mínimo con alertas de reposición y trazabilidad de movimientos). Ref.: [ROADMAP_V4.md §3.1](../ROADMAP_V4.md#31-módulo-de-gestión-de-inventario-modulo-gestion-inventario)

## Non-Goals

- Emisión fiscal directa ARCA (WSFEv1/WSAA/CAEA/RG 5614/AGIP 169) o controladores fiscales en v1.
- Contabilidad de partida doble completa, liquidación de sueldos o MRP/producción.
- Integraciones API directas con bancos/Open Finance/POSNET o sincronización con e-commerce (Mercado Libre / Tiendanube).
- Arquitectura multi-sucursal distribuida, microservicios, Docker/Kubernetes o motores experimentales (Limbo/Turso).
- Impresión térmica directa ESC/POS desde el backend (TCP 9100 / cola raw, corte parcial `GS V`, pulso de cajón `ESC p`) (`impresion-hibrida-escpos-a4`): fuera de alcance. Las vistas HTML `@media print` (ticket 80mm / A4 vía diálogo del navegador) quedan habilitadas desde `ui-blueprint-terminal-cajero`.
- Rol `VENDEDOR` o roles adicionales a `ADMIN` y `CAJA`.
- Polyfills JS, CDNs externos o frameworks SPA para la UI Blueprint Técnico.
- Montos monetarios con contenedor *squircle* negro (`ui-montos-squircle-negro-y-reportes`): anulado explícitamente por decisión del usuario (2026-12-20).

## Completed

- [x] core-bootstrap-sqlite (archived 2026-12-15)
- [x] caja-turnos-y-ventas (archived 2026-12-15)
- [x] pedidos-pos-a-caja (archived 2026-12-15)
- [x] compras-precios-y-proveedores (archived 2026-12-15)
- [x] cuentas-corrientes-y-devoluciones (archived 2026-12-15)
- [x] busqueda-fts5-y-teclado-hid (archived 2026-12-16)
- [x] remarcador-masivo-y-csv (archived 2026-12-16)
- [x] dashboard-alertas-y-backups (archived 2026-12-16)
- [x] web-ui-design-system-y-shell (archived 2026-12-16)
- [x] web-ui-modulos-operativos (archived 2026-12-16)
- [x] api-ingesta-datos (archived 2026-12-17)
- [x] mcp-carga-agentica-datasets (archived 2026-12-17)
- [x] rbac-solo-admin-y-caja (archived 2026-12-18)
- [x] ui-blueprint-tokens-shell-y-login (archived 2026-12-18)
- [x] ui-blueprint-terminal-cajero (archived 2026-12-18)
- [x] ui-blueprint-consola-administrador (archived 2026-12-18)
- [x] ui-blueprint-compras-proveedores-remarcador (archived 2026-12-18)
- [x] ui-blueprint-wcag-fallbacks-y-limpieza (archived 2026-12-18)
- [x] admin-sistema-usuarios-caja-y-pin (archived 2026-12-18)
- [x] ux-reactividad-htmx-y-unidades-humanas (archived 2026-12-18)
- [x] medios-pago-costos-configurables (archived 2026-12-18)
- [x] pos-mostrador-operativo-y-cobro-directo (archived 2026-12-18)
- [x] admin-catalogo-codigos-tiempo-real (archived 2026-12-18)
- [x] pos-codigos-balanza-ean13 (archived 2026-12-18)
- [x] pos-atajos-cliente-rapido-y-ticket-postcobro (archived 2026-12-18)
- [x] fts5-rowid-ingesta-perf (archived 2026-12-18)
- [x] fts5-rowid-ingesta-perf (archived 2026-12-19)
- [x] pos-pedidos-papelera-revision-admin (archived 2026-12-20)
- [x] pos-editar-pedido-tomado-en-panel (archived 2026-12-20)
- [x] caja-arqueo-ciego-autosuma-no-efectivo (archived 2026-12-20)
- [x] admin-proveedores-contacto-y-asignacion-hid (archived 2026-12-20)
- [x] docs-mcp-y-script-sepa-autodescarga (archived 2026-12-20)
- [x] ui-stitch-shell-tokens-y-login (archived 2026-12-20)
- [x] ui-stitch-modulos-caja (archived 2026-12-20)
- [x] ui-stitch-admin-operacion (archived 2026-12-20)
- [x] ui-stitch-admin-config-y-verificacion (archived 2026-12-20)
- [x] ui-stitch-paridad-visual-y-navegacion (archived 2026-12-21)
