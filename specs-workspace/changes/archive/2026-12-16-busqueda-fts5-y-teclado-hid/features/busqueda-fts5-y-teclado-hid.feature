Feature: Búsqueda FTS5 trigram sin tildes, múltiples códigos y captura USB HID
  Como vendedor de mostrador, operador de caja o administrador de erp-mini
  Quiero buscar productos por subcadenas sin tildes ni ñ, asociar múltiples códigos y operar con atajos y lector USB HID
  Para atender el mostrador sin mouse con latencia mínima y sin errores de tipeo

  Rule: La búsqueda FTS5 trigram encuentra productos activos por nombre, código corto o símbolos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "VENDEDOR"

    Scenario: Búsqueda por subcadena parcial sin tildes ni distinción de ñ encuentra producto activo
      Given un producto activo llamado "Caño Térmofusión 20mm" con código SKU "CAN-20"
      When el usuario busca en el catálogo el texto "termo"
      And el usuario busca en el catálogo el texto "cano"
      Then ambas búsquedas devuelven el producto "Caño Térmofusión 20mm"

    Scenario: Búsqueda corta de dos caracteres encuentra productos activos por nombre o prefijo de código
      Given un producto activo llamado "Tornillo A4 Inox" con código SKU "A4-10"
      When el usuario busca en el catálogo el texto "A4"
      Then la búsqueda devuelve el producto "Tornillo A4 Inox"

    Scenario: Coincidencia exacta de código tiene prioridad sobre coincidencias parciales de nombre
      Given un producto activo llamado "Llave Combinada 10mm" con código SKU "LLAVE-99"
      And un producto activo llamado "Producto Especial ABC-123" con código SKU "OTRO-1"
      And el producto "Llave Combinada 10mm" tiene asociado el código OTRO "ABC-123"
      When el usuario busca en el catálogo el texto "ABC-123"
      Then el primer resultado de la búsqueda es "Llave Combinada 10mm" como coincidencia exacta

    Scenario: Búsqueda con símbolos especiales de ferretería no falla y devuelve el producto coincidente
      Given un producto activo llamado "Codo 1/2\" M8-20" con código SKU "M8-20"
      When el usuario busca en el catálogo el texto "1/2\" M8-20"
      Then la búsqueda devuelve el producto "Codo 1/2\" M8-20"

    Scenario: La búsqueda de mostrador excluye productos inactivos aunque coincidan por nombre
      Given un producto inactivo llamado "Adhesivo Discontinuado" con código SKU "DISC-01"
      When el usuario busca en el catálogo el texto "Discontinuado"
      Then la búsqueda en mostrador no devuelve resultados

  Rule: Los múltiples códigos por producto se normalizan, validan unicidad y sincronizan con FTS5

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Asociar múltiples códigos SKU y EAN-13 permite ubicar el mismo producto por cualquiera
      Given un producto activo llamado "Lija al Agua 180" con código SKU "LIJ-180"
      When el administrador asocia al producto el código EAN-13 "7791234567890"
      Then el catálogo ubica al producto "Lija al Agua 180" tanto por "LIJ-180" como por "7791234567890"

    Scenario: Normalización de código recorta espacios, pasa a mayúsculas y preserva ceros a la izquierda
      Given un producto activo llamado "Cinta Aisladora" con código SKU "CIN-01"
      When el administrador asocia al producto el código OTRO "  00abc-9  "
      Then el código queda registrado exactamente como "00ABC-9"

    Scenario: Rechazo de código duplicado ya asignado a otro producto
      Given un producto activo llamado "Pintura Blanca 4L" con código SKU "PINT-4L"
      And un producto activo llamado "Rodillo Lana 22cm" con código SKU "ROD-22"
      When el administrador intenta asociar el código SKU "PINT-4L" al producto "Rodillo Lana 22cm"
      Then la asociación del código es rechazada indicando que pertenece a "Pintura Blanca 4L"

    Scenario: Rechazo de código EAN-13 inválido o código vacío
      Given un producto activo llamado "Guante Nitrilo" con código SKU "GUA-01"
      When el administrador intenta asociar al producto un código EAN-13 con formato inválido "12345"
      Then la asociación del código es rechazada por formato inválido

    Scenario: Eliminar un código de un producto deja de ubicarlo por ese código en FTS5
      Given un producto activo llamado "Mecha Widia 8mm" con código SKU "MEC-08"
      And el producto "Mecha Widia 8mm" tiene asociado el código EAN-13 "7790000000081"
      When el administrador elimina el código "7790000000081" del producto "Mecha Widia 8mm"
      Then el catálogo ya no ubica al producto por el código "7790000000081"

  Rule: El control de acceso RBAC separa la búsqueda en mostrador de la gestión administrativa de códigos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un producto activo llamado "Martillo Galponero" con código SKU "MAR-01"

    Scenario Outline: Los roles de mostrador pueden buscar productos activos en el catálogo
      Given un usuario autenticado con rol "<rol>"
      When el usuario busca en el catálogo el texto "Martillo"
      Then la búsqueda devuelve el producto "Martillo Galponero"

      Examples:
        | rol      |
        | ADMIN    |
        | CAJA     |
        | VENDEDOR |

    Scenario Outline: Los roles de mostrador tienen rechazada la gestión de códigos de catálogo
      Given un usuario autenticado con rol "<rol>"
      When el usuario intenta asociar el código SKU "MAR-ALT" al producto "Martillo Galponero"
      Then la operación de gestión de códigos es rechazada por falta de permisos RBAC

      Examples:
        | rol      |
        | CAJA     |
        | VENDEDOR |

  Rule: El lookup exacto para lector USB HID y los parámetros de terminal responden de forma segura

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "VENDEDOR"

    Scenario: Lookup exacto de un código activo devuelve precio, stock en Mili-unidad y fraccionamiento
      Given un producto activo fraccionable llamado "Cable Unipolar 2.5mm" con código SKU "CAB-25"
      And el producto "Cable Unipolar 2.5mm" tiene stock 15000 Mili-unidad a 1400 centavos
      When el lector USB HID consulta exactamente el código "cab-25"
      Then el lookup exacto devuelve "Cable Unipolar 2.5mm" con 1400 centavos
      And el lookup exacto informa 15000 Mili-unidad con fraccionamiento habilitado

    Scenario: Lookup exacto de un código inexistente o de producto inactivo informa no encontrado
      Given un producto inactivo llamado "Lámpara Vieja" con código SKU "LAM-OLD"
      When el lector USB HID consulta exactamente el código "INEXISTENTE-99"
      And el lector USB HID consulta exactamente el código "LAM-OLD"
      Then ambos lookups exactos informan producto no encontrado

    Scenario: El panel de mostrador expone el umbral USB HID configurable de sesenta y cinco milisegundos por defecto
      When el vendedor abre el panel de mostrador POS
      Then el panel expone el umbral USB HID configurado en 65 milisegundos
