Feature: Panel administrativo interactivo de catálogo y códigos en tiempo real
  Como administrador de erp-mini
  Quiero buscar, crear, editar productos y gestionar códigos múltiples en tiempo real desde /admin/codigos
  Para mantener el catálogo, los precios, la modalidad de venta y el índice FTS5 al día sin recargar la página

  Rule: Búsqueda en vivo en /admin/codigos con soporte FTS5 y coincidencia exacta de código

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Búsqueda en vivo por HTMX filtra por subcadena sin tildes ni distinción de ñ
      Given un producto activo llamado "Caño Térmofusión 20mm" con código SKU "CAN-20"
      And un producto activo llamado "Martillo Galponero" con código SKU "MAR-01"
      When el administrador filtra en vivo el catálogo con el texto "cano"
      Then la respuesta devuelve fragmento HTML de tabla con "Caño Térmofusión 20mm"
      And el fragmento HTML omite "Martillo Galponero"

    Scenario: Búsqueda en vivo incluye productos inactivos para permitir su reactivación
      Given un producto inactivo llamado "Adhesivo Discontinuado" con código SKU "DISC-01"
      When el administrador filtra en vivo el catálogo con el texto "DISC-01"
      Then la respuesta devuelve fragmento HTML de tabla con "Adhesivo Discontinuado"

  Rule: Alta rápida atómica de producto con código inicial desde /admin/codigos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Alta rápida por HTMX crea producto por peso con código inicial e indexa en FTS5
      When el administrador crea por HTMX un producto rápido con los datos:
        | nombre       | Pan Lactal Artesanal |
        | precio       | 4000,00              |
        | modalidad    | Por peso g           |
        | stock        | 1500                 |
        | codigo       | 7791234567890        |
        | tipo_codigo  | EAN13                |
      Then la respuesta devuelve la fila HTML del producto "Pan Lactal Artesanal" sin recargar
      And la respuesta emite el evento de cierre de diálogo
      And el producto "Pan Lactal Artesanal" registra precio 400000 centavos con stock 1500 Mili-unidad
      And el catálogo ubica al producto "Pan Lactal Artesanal" por "7791234567890"

    Scenario: Alta rápida con código inicial duplicado hace rollback atómico con conflicto 409
      Given un producto activo llamado "Pintura Blanca 4L" con código SKU "PINT-4L"
      When el administrador intenta crear por HTMX el producto "Esmalte 1L" con código SKU "PINT-4L"
      Then la respuesta devuelve conflicto 409 con alerta HTML sobre "Pintura Blanca 4L"
      And la respuesta omite el evento de cierre de diálogo
      And no existe ningún producto registrado llamado "Esmalte 1L"

  Rule: Edición en tiempo real de características del producto y trazabilidad de stock

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Edición en tiempo real actualiza características del producto y registra ajuste de stock
      Given un producto activo llamado "Tornillo 8mm" con código SKU "TOR-08"
      And existe categoría de rubro "Ferretería"
      And existe categoría de marca "Fischer"
      When el administrador actualiza por HTMX el producto "Tornillo 8mm" con los datos:
        | nombre    | Tornillo Inox 8mm |
        | precio    | 250,50            |
        | modalidad | UN                |
        | stock     | 25                |
        | rubro     | Ferretería        |
        | marca     | Fischer           |
        | activo    | false             |
      Then la respuesta devuelve la fila HTML actualizada de "Tornillo Inox 8mm" con alerta OOB
      And la respuesta emite el evento de cierre de diálogo
      And el producto "Tornillo Inox 8mm" registra precio 25050 centavos con stock 25000 Mili-unidad
      And el producto "Tornillo Inox 8mm" queda en estado inactivo
      And existe un movimiento de ajuste de catálogo por 25000 Mili-unidad

    Scenario: Edición con precio negativo es rechazada con estado 422 sin cerrar el diálogo
      Given un producto activo llamado "Clavo Punta París" con código SKU "CLA-01"
      When el administrador intenta actualizar por HTMX el producto "Clavo Punta París" con precio "-10,00"
      Then la respuesta devuelve estado de validación 422 con alerta HTML
      And la respuesta omite el evento de cierre de diálogo

  Rule: Gestión en vivo de códigos múltiples con actualización atómica de FTS5

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Asociar código por HTMX actualiza la fila y sincroniza productos_fts
      Given un producto activo llamado "Mecha Widia 8mm" con código SKU "MEC-08"
      When el administrador asocia por HTMX el código EAN-13 "7790000000081" a "Mecha Widia 8mm"
      Then la respuesta devuelve la fila HTML de "Mecha Widia 8mm" conteniendo "7790000000081"
      And el catálogo ubica al producto "Mecha Widia 8mm" por "7790000000081"

    Scenario: Editar código por HTMX normaliza, actualiza la fila y sincroniza productos_fts
      Given un producto activo llamado "Mecha Widia 8mm" con código SKU "MEC-08"
      And el producto "Mecha Widia 8mm" tiene asociado el código EAN-13 "7790000000081"
      When el administrador edita por HTMX el código "7790000000081" a OTRO "  mec-8-alt  "
      Then la respuesta devuelve la fila HTML de "Mecha Widia 8mm" conteniendo "MEC-8-ALT"
      And el catálogo ubica al producto "Mecha Widia 8mm" por "MEC-8-ALT"
      And el catálogo ya no ubica al producto por el código "7790000000081"

    Scenario: Desvincular código por HTMX actualiza la fila y elimina el código de productos_fts
      Given un producto activo llamado "Mecha Widia 8mm" con código SKU "MEC-08"
      And el producto "Mecha Widia 8mm" tiene asociado el código OTRO "MEC-8-ALT"
      When el administrador desvincula por HTMX el código "MEC-8-ALT" de "Mecha Widia 8mm"
      Then la respuesta devuelve la fila HTML de "Mecha Widia 8mm" sin el código "MEC-8-ALT"
      And el catálogo ya no ubica al producto por el código "MEC-8-ALT"

    Scenario: Editar un código a un valor asignado a otro producto es rechazado con conflicto 409
      Given un producto activo llamado "Pintura Blanca 4L" con código SKU "PINT-4L"
      And un producto activo llamado "Rodillo Lana 22cm" con código SKU "ROD-22"
      When el administrador intenta editar por HTMX el código "ROD-22" a SKU "PINT-4L"
      Then la respuesta devuelve conflicto 409 con alerta HTML sobre "Pintura Blanca 4L"
      And la respuesta omite el evento de cierre de diálogo

  Rule: Negociación API JSON y control de acceso RBAC en gestión de catálogo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Un usuario con rol CAJA recibe estado 403 al intentar acceder o mutar /admin/codigos
      Given un usuario autenticado con rol "CAJA"
      When solicita acceder al panel "/admin/codigos"
      Then el sistema rechaza la operación con estado 403

    Scenario: Las mutaciones sin cabecera HTMX conservan contrato JSON estructurado
      Given un usuario autenticado con rol "ADMIN"
      When solicita crear un producto por JSON llamado "Cable Unipolar 2.5mm" con código SKU "CAB-25"
      Then la respuesta devuelve estado 201 con cuerpo JSON del producto creado
