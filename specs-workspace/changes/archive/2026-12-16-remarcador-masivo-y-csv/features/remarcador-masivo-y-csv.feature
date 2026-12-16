Feature: Categorización por rubros y marcas, remarcador masivo porcentual y puente CSV
  Como administrador de erp-mini
  Quiero organizar productos por Rubro y Marca, remarcar precios masivamente e importar/exportar CSV
  Para actualizar márgenes con trazabilidad y conectar catálogo y comprobantes con el estudio contable

  Rule: Los productos admiten Rubro y Marca simultáneos con validación de tipo e integridad referencial

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Asignar Rubro y Marca simultáneamente a un producto permite filtrarlo por ambos
      Given una categoría de tipo "RUBRO" llamada "Pinturería"
      And una categoría de tipo "MARCA" llamada "Alba"
      And un producto activo llamado "Látex Interior 10L" con código SKU "LAT-10"
      When el administrador asigna rubro "Pinturería" y marca "Alba" al producto "Látex Interior 10L"
      Then el producto "Látex Interior 10L" queda asociado al rubro "Pinturería" y marca "Alba"

    Scenario: Rechazo al intentar asignar un Rubro como Marca o viceversa
      Given una categoría de tipo "RUBRO" llamada "Herramientas"
      And una categoría de tipo "MARCA" llamada "Bosch"
      And un producto activo llamado "Amoladora 115mm" con código SKU "AMO-115"
      When el administrador intenta asignar "Bosch" como rubro al producto "Amoladora 115mm"
      Then la asignación de categorías es rechazada por incompatibilidad de tipo

    Scenario: Bloqueo al intentar eliminar una categoría asignada a un producto
      Given una categoría de tipo "RUBRO" llamada "Electricidad" asociada al producto "Toma Doble 10A"
      When el administrador intenta eliminar la categoría "Electricidad"
      Then la eliminación de la categoría es rechazada porque está en uso

  Rule: El remarcador masivo porcentual previsualiza sin mutar, redondea Half-Up y audita de forma idempotente

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Vista previa de remarcación calcula precios Half-Up sin modificar el catálogo
      Given un producto activo "Cinta Métrica 5m" SKU "CIN-5M" en rubro "Medición" a 4850 centavos
      When el administrador solicita vista previa de remarcación de 1000 Basis Points sobre rubro "Medición"
      Then la vista previa informa precio nuevo 5300 centavos para "Cinta Métrica 5m"
      And el precio vigente de "Cinta Métrica 5m" permanece en 4850 centavos

    Scenario: Confirmación de remarcación positiva actualiza precios Half-Up con auditoría inmutable
      Given un producto activo "Destornillador Phillips" SKU "DES-PH" en rubro "Herramientas" a 4850 centavos
      When confirma remarcación de 1000 Basis Points sobre rubro "Herramientas" con motivo "Ajuste lista"
      Then el precio vigente de "Destornillador Phillips" pasa a 5300 centavos
      And queda registrada auditoría inmutable de remarcación de 4850 a 5300 centavos

    Scenario: Confirmación de remarcación negativa acotada reduce precios manteniendo valores no negativos
      Given un producto activo "Broca Acero 6mm" SKU "BRO-6" en marca "Tramontina" a 10000 centavos
      When confirma remarcación de -1500 Basis Points sobre marca "Tramontina" con motivo "Promo"
      Then el precio vigente de "Broca Acero 6mm" pasa a 8500 centavos

    Scenario: Reintento idempotente de remarcación devuelve el resultado original sin duplicar
      Given una remarcación de 1000 Basis Points confirmada con idempotency_key sobre "Llave Francesa" a 10000 centavos
      When se reintenta confirmar la misma remarcación con idéntico idempotency_key
      Then el precio vigente de "Llave Francesa" permanece en 11000 centavos sin duplicar el aumento

    Scenario: Reutilizar el mismo idempotency_key con distinto porcentaje genera conflicto
      Given una remarcación de 1000 Basis Points confirmada con idempotency_key sobre "Llave Francesa" a 10000 centavos
      When intenta confirmar otra remarcación de 2000 Basis Points reutilizando el mismo idempotency_key
      Then la confirmación de remarcación es rechazada por conflicto de idempotencia

    Scenario Outline: Rechazo de remarcación con porcentaje fuera de rango permitido
      Given un producto activo llamado "Pinza Universal" con código SKU "PIN-01"
      When el administrador intenta confirmar una remarcación de <porcentaje_bp> Basis Points sobre "Pinza Universal"
      Then la confirmación de remarcación es rechazada por porcentaje fuera de rango

      Examples:
        | porcentaje_bp |
        | -5100         |
        | 30100         |
        | 0             |

  Rule: La importación CSV de catálogo opera en transacción todo-o-nada y preserva el stock existente

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Importación CSV crea productos nuevos con stock inicial, rubro, marca e índice FTS5
      When importa CSV con producto "Caño PVC 110mm" SKU "PVC-110" rubro "Plomería" marca "Tigre" a "2540.50" stock "12"
      Then el catálogo contiene "Caño PVC 110mm" buscable por FTS5 con stock 12000 Mili-unidad a 254050 centavos

    Scenario: Importación CSV actualiza precios de producto existente por SKU sin sobrescribir su stock
      Given un producto activo "Cable 2.5mm" código SKU "CAB-25" con stock 8000 Mili-unidad y precio 15000 centavos
      When el administrador importa CSV actualizando "CAB-25" a precio "18500.00" y stock inicial "99"
      Then el producto "Cable 2.5mm" actualiza su precio a 1850000 centavos
      And el stock de "Cable 2.5mm" se mantiene intacto en 8000 Mili-unidad

    Scenario: Importación CSV con fila inválida o código duplicado revierte todo el lote con detalle de fila
      Given un producto activo "Tornillo T1" código SKU "TOR-1" con stock 5000 Mili-unidad y precio 500 centavos
      When el administrador importa un CSV con una fila válida y otra con precio inválido "-10"
      Then la importación CSV es rechazada informando el error en la fila 2
      And el precio de "Tornillo T1" permanece intacto en 500 centavos

  Rule: La exportación CSV protege contra inyección de fórmulas, entrega puente contable v1 y exige RBAC ADMIN

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Exportación CSV de catálogo incluye BOM UTF-8 y neutraliza fórmulas peligrosas
      Given un usuario autenticado con rol "ADMIN"
      And un producto activo llamado "=SUMA(1;2) Caño" con código SKU "FORM-1"
      When el administrador exporta el catálogo en formato CSV
      Then el archivo CSV inicia con BOM UTF-8 y neutraliza "=SUMA(1;2) Caño" con apóstrofe inicial

    Scenario: Exportación CSV puente contable de ventas y compras incluye columnas fiscales y percepciones
      Given un usuario autenticado con rol "ADMIN"
      And existen una venta confirmada y una factura de compra con percepciones registradas
      When el administrador exporta los archivos CSV puente contable de ventas y compras
      Then el CSV de ventas incluye las columnas de comprobante fiscal y medios de pago
      And el CSV de compras incluye tipo de comprobante, número, percepciones y total

    Scenario Outline: Roles de mostrador tienen rechazada la gestión de categorías, remarcador y CSV
      Given un usuario autenticado con rol "<rol>"
      When el usuario intenta acceder a categorías, remarcador masivo o exportación CSV administrativa
      Then la operación administrativa de catálogo es rechazada por falta de permisos RBAC

      Examples:
        | rol      |
        | CAJA     |
        | VENDEDOR |
