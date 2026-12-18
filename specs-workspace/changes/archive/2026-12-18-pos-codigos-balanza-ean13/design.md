# Diseño Técnico: Parseo de Códigos EAN-13 de Balanza (`pos-codigos-balanza-ean13`)

## 1. Decisiones de Entrevista y Contrato (`OQ-V3-01`)

| Pregunta | Decisión | Justificación |
| :--- | :--- | :--- |
| `1A` (`OQ-V3-01`) | Estructura por defecto `20PPPPGGGGGGV` (prefijo `20` = gramos en `GGGGGG`) + soporte configurable de prefijo `21PPPPIIIIIIV` (importe en centavos `IIIIII`) y override en `localStorage` (`erp_balanza_modo`). | Cubre el estándar de balanzas pesables en Argentina sin configuración inicial y permite adaptar comercios que etiquetan por importe sin recompilar. |
| `2A` (`INV-MONEY-01`/`02`) | Todo cálculo en `i64`: gramos = `MiliUnidades(gramos)`; importe = `round_half_up((importe_centavos * 1000) / precio_venta_centavos)` usando aritmética entera en Rust (`rust_decimal::RoundingStrategy::MidpointAwayFromZero`) y JS entero (`Math.round` sobre enteros escalados, cero `parseFloat`). | Preserva `INV-MONEY-01` y `INV-MONEY-02` tanto en backend como en isla JS. |
| `3A` (Lookup) | Estrategia *exact-first*: al escanear un EAN-13 `2x...`, primero consultar `GET /pos/productos/codigo/{codigo}` con los 13 dígitos completos; si responde `404` y el código valida como EAN-13 de balanza, consultar por PLU (`PPPP` y fallback sin ceros a la izquierda). | Evita romper productos que tengan cargado un código `2x...` literal en `producto_codigos` (1.722 filas de `catalogo.csv`). |
| `4A` (Bordes) | Fail-closed en dígito verificador EAN-13 inválido, peso/importe `000000`, PLU inexistente o producto con `precio_venta_centavos <= 0`. | Garantiza cero ítems corruptos o en `$ 0` en el carrito. |

## 2. Arquitectura y Módulos Afectados

### 2.1 Dominio Rust (`src/domain/catalogo.rs`)
- Nueva estructura `BalanzaEan13`:
  - `prefijo: String` (2 dígitos `20`–`29`)
  - `plu: String` (4 dígitos `PPPP`)
  - `valor: i64` (6 dígitos `GGGGGG` o `IIIIII`)
  - `modo: ModoBalanza` (`Gramos` | `Importe`)
- Funciones puras:
  - `validar_digito_verificador_ean13(codigo: &str) -> bool`: algoritmo estándar módulo 10 (posiciones impares ×1, pares ×3 desde la izquierda, dígito 13 = `(10 - (suma % 10)) % 10`).
  - `parsear_ean13_balanza(codigo: &str, modo_default: ModoBalanza) -> Result<Option<BalanzaEan13>, CatalogoError>`:
    - Si no tiene 13 dígitos o no empieza con `'2'`, retorna `Ok(None)`.
    - Si empieza con `'2'` y tiene 13 dígitos pero falla el dígito verificador o `valor <= 0`, retorna `Err(CatalogoError::CodigoInvalido(...))`.
    - Por defecto: prefijo `"20"` usa `modo_default` (`Gramos`), prefijo `"21"` usa `Importe`.
  - `calcular_cantidad_mili_balanza(parsed: &BalanzaEan13, precio_venta_centavos: i64) -> Result<i64, CatalogoError>`:
    - `ModoBalanza::Gramos` → `Ok(parsed.valor)` (1 g = 1 Mili-unidad).
    - `ModoBalanza::Importe` → valida `precio_venta_centavos > 0` y calcula `(Decimal::from(parsed.valor) * Decimal::from(1000)) / Decimal::from(precio_venta_centavos)` redondeado con `MidpointAwayFromZero`, retornando `i64` (`> 0`).

### 2.2 Lookup en Repositorio y Ruta (`src/db/catalogo_repo.rs`, `src/web/catalogo_routes.rs`)
- `GET /pos/productos/codigo/{codigo}`:
  - Mantiene la búsqueda exacta por `codigo` en `producto_codigos` primero.
  - Si no encuentra coincidencia exacta y `parsear_ean13_balanza(&codigo, ModoBalanza::Gramos)` devuelve `Ok(Some(balanza))`:
    - Busca el PLU exacto (`balanza.plu`) o sin ceros iniciales (`balanza.plu.trim_start_matches('0')`) en `producto_codigos` (siempre `activo = 1`).
    - Si encuentra producto, calcula `cantidad_mili_sugerida` (si `precio_venta_centavos > 0`) y la devuelve en `ProductoBusquedaItem` (campo opcional `cantidad_mili_sugerida: Option<i64>`, `#[serde(skip_serializing_if = "Option::is_none")]` para no alterar contratos previos).
    - Si el EAN-13 tiene prefijo `2x` y dígito verificador inválido o valor `0`, responde `422 Unprocessable Entity` con mensaje claro.

### 2.3 Isla JS Vanilla (`static/busqueda-hid.js`)
- Exportar funciones puras testeables en Node (`tests/js/busqueda-hid.test.js`):
  - `validarDigitoVerificadorEan13(code)`
  - `parseEan13Balanza(code, options)`
  - `calcularCantidadMiliBalanza(parsed, precioVentaCentavos)` (aritmética entera pura: `Math.trunc((importe * 1000 + Math.trunc(precio / 2)) / precio)` para `MidpointAwayFromZero` positivo exacto sin `parseFloat`).
- Actualizar `createCartState().addOrIncrement(producto, cantidadMiliOpcional)`:
  - Si `cantidadMiliOpcional > 0`:
    - Si el producto ya existe y `permite_fraccion` es `true`, suma `cantidadMiliOpcional` (en lugar de pedir foco manual) porque el peso ya vino medido desde la balanza.
    - Si es nuevo, inicia `cantidad_mili = cantidadMiliOpcional` y `focusQty = false`.
- En `lookupExactCode(code)`:
  - Consulta `/pos/productos/codigo/${encodeURIComponent(code)}` y si recibe `cantidad_mili_sugerida > 0` la pasa a `selectProduct(producto, producto.cantidad_mili_sugerida)`.

## 3. Impacto en `source_of_truth.md`
- Ninguno. Se preserva intacto `INV-MONEY-01`, `INV-MONEY-02` y el flujo USB HID. Concreta `OQ-V3-01` documentado en `POS_OPERATIVO_V3.md`.
