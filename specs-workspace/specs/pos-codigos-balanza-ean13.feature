Feature: Parseo automático de códigos EAN-13 de balanza en lector USB HID
  Como cajero de mostrador de erp-mini
  Quiero escanear etiquetas EAN-13 de balanza con el lector USB HID
  Para incorporar productos pesables por PLU con su peso o importe exacto sin carga manual.

  Rule: Los códigos EAN-13 de balanza válidos extraen PLU y cantidad en Mili-unidad sin punto flotante

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario: Escaneo de etiqueta EAN-13 de balanza por gramos resuelve PLU y Mili-unidad exacta
      Given un producto activo fraccionable llamado "Pan Lactal Artesanal" con código SKU "0042"
      And el producto "Pan Lactal Artesanal" tiene stock 10000 Mili-unidad a 400000 centavos
      When el lector USB HID consulta exactamente el código "2000420003504"
      Then el lookup exacto devuelve "Pan Lactal Artesanal" con 400000 centavos
      And el lookup de balanza informa cantidad sugerida de 350 Mili-unidad

    Scenario: Escaneo de etiqueta EAN-13 de balanza por importe deriva Mili-unidad con redondeo Half-Up
      Given un producto activo fraccionable llamado "Queso Cremoso Horma" con código SKU "0105"
      And el producto "Queso Cremoso Horma" tiene stock 20000 Mili-unidad a 80000 centavos
      When el lector USB HID consulta exactamente el código "2101050020005"
      Then el lookup exacto devuelve "Queso Cremoso Horma" con 80000 centavos
      And el lookup de balanza informa cantidad sugerida de 25 Mili-unidad

    Scenario: Un código EAN-13 literal con prefijo 2x asociado en catálogo tiene prioridad sobre el parseo PLU
      Given un producto activo llamado "Yerba Mate 500g" con código EAN-13 "2099990001003"
      And el producto "Yerba Mate 500g" tiene stock 5000 Mili-unidad a 350000 centavos
      When el lector USB HID consulta exactamente el código "2099990001003"
      Then el lookup exacto devuelve "Yerba Mate 500g" con 350000 centavos
      And el lookup de balanza no sobreescribe la cantidad sugerida

  Rule: Los códigos EAN-13 de balanza inválidos, con valor cero o PLU inexistente se rechazan de forma segura

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "CAJA"

    Scenario: Código EAN-13 de balanza con dígito verificador inválido es rechazado
      When el lector USB HID consulta exactamente el código "2000420003509"
      Then el lookup de balanza rechaza el código con error de formato

    Scenario: Código EAN-13 de balanza con peso cero es rechazado
      Given un producto activo fraccionable llamado "Pan Lactal Artesanal" con código SKU "0042"
      When el lector USB HID consulta exactamente el código "2000420000008"
      Then el lookup de balanza rechaza el código con error de formato

    Scenario: Código EAN-13 de balanza con PLU inexistente informa producto no encontrado
      When el lector USB HID consulta exactamente el código "2098760005005"
      Then el lookup exacto informa producto no encontrado
