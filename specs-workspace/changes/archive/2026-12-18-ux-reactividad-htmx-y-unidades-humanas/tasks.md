# Tareas: `ux-reactividad-htmx-y-unidades-humanas`

## Plan de Implementación

- [x] **T1. Negociación HTMX vs JSON en `src/web/caja_routes.rs`:** Actualizar `abrir_turno_handler`, `registrar_movimiento_handler`, `cerrar_turno_handler` y `caja_error_to_response` para inspeccionar `HX-Request: true`, emitiendo HTML + `HX-Refresh: true` / `HX-Trigger: erp:close-dialog` en `2xx` y `.alert-danger` en `4xx`/`5xx`, manteniendo intacto el JSON cuando `!HX-Request`.
  - Verify: `cargo test --lib web::caja_routes`
- [x] **T2. Negociación HTMX en `tokens_routes.rs`, `sistema_routes.rs`, `catalogo_routes.rs` y `dashboard_routes.rs`:** Asegurar que `/admin/tokens*`, `/admin/sistema/*`, `/admin/productos/*/codigos*`, `/admin/categorias*` y `/admin/alertas*` (`/admin/productos/evaluar-estados`, `/admin/productos/*/reactivar`) devuelvan HTML semántico + `HX-Refresh: true` / `HX-Trigger: erp:close-dialog` ante `HX-Request: true` y conserven JSON/redirects para clientes no-HTMX.
  - Verify: `cargo test --lib web::`
- [x] **T3. Cierre automático de `<dialog>` y manejo de errores HTMX en `static/ui-shortcuts.js` y templates:** Conectar el listener de `erp:close-dialog` para cerrar `<dialog[open]>` tras éxito HTMX, permitir swap de errores `4xx`/`5xx` en regiones de feedback sin cerrar el diálogo, y conectar los formularios HTMX en `templates/admin/tokens.html`, `templates/admin/codigos.html`, `templates/admin/categorias.html` y `templates/admin/alertas.html`.
  - Verify: `node -e "const fs=require('fs');const js=fs.readFileSync('static/ui-shortcuts.js','utf8');if(!js.includes('erp:close-dialog'))process.exit(1);console.log('OK erp:close-dialog');"`
- [x] **T4. Filtros y eliminación total de unidades internas en UI (`templates.rs`, `templates/**`, `static/*.js`):** Agregar filtros de cantidad humana (`UN` enteras si `permite_fraccion == 0`, `g` si `1`) en `src/web/templates.rs`, actualizar `dashboard_kpis.html`, `alertas.html`, `csv.html`, `pos/panel.html`, `pos/buscar_resultados.html`, `busqueda-hid.js`, `pedidos-pos.js` y `ui-shortcuts.js` para erradicar `Mili-unidad`, `mili-u`, `ctvs`, `centavos` visibles y `Basis Points`.
  - Verify: `node -e "const fs=require('fs'),path=require('path');const walk=d=>fs.readdirSync(d,{withFileTypes:true}).flatMap(e=>e.isDirectory()?walk(path.join(d,e.name)):[path.join(d,e.name)]);const files=[...walk('templates'),...fs.readdirSync('static').filter(f=>f.endsWith('.js')&&f!=='htmx.min.js').map(f=>path.join('static',f))];const bad=/Mili-unidad|mili-u|Basis Points|\bctvs\b/i;const hits=[];for(const f of files){const c=fs.readFileSync(f,'utf8');if(bad.test(c))hits.push(f);}if(hits.length){console.error(hits);process.exit(1);}console.log('OK sin unidades internas en UI');"`
- [x] **T5. Step definitions BDD y validación integral:** Implementar los pasos faltantes de `features/ux-reactividad-htmx-y-unidades-humanas.feature` en `tests/steps/web_ui_steps.rs` (o `tests/steps/ux_reactividad_steps.rs`), ejecutar los escenarios BDD contra el feature del cambio y validar todas las compuertas del repositorio.
  - Verify: `cargo clippy --all-targets -- -D warnings`

## Must-Be-True

- Toda mutación UI invocada con `HX-Request: true` devuelve HTML semántico y nunca JSON crudo; toda petición sin `HX-Request` conserva su respuesta JSON o redirect previo.
- Todo `<dialog>` abierto se cierra automáticamente ante `HX-Trigger: erp:close-dialog` en respuestas `2xx` y permanece abierto mostrando `.alert-danger` ante errores `4xx`/`5xx`.
- Cero ocurrencias de `Mili-unidad`, `mili-u`, `ctvs`, `centavos` visibles o `Basis Points` en `templates/**` y `static/*.js` propios.
- `npx unchained check-invariants` (`rust-clippy`, `rust-test`, `no-float-domain-db`, `no-parsefloat-static-js`) en verde.
