Feature: Dashboard gerencial, alertas en menos de 5 ms, estados de producto y backups 3-2-1
  Como administrador de erp-mini
  Quiero consultar los 6 indicadores, alertas en menos de 5 ms, estados de producto y backups 3-2-1
  Para controlar el dinero real del comercio, proteger el margen y asegurar la continuidad operativa

  Rule: El Dashboard Admin diferencia ventas devengadas de dinero real en los 6 indicadores y ventanas temporales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: El panel calcula los 6 indicadores diferenciando ventas devengadas de dinero real percibido
      Given una operación mixta con contado, transferencia pendiente, cobro CC, reversión, devolución y deuda proveedor
      When el administrador consulta el panel gerencial para el período "hoy"
      Then el panel informa ventas devengadas mayores al dinero real percibido
      And los indicadores de transferencias pendientes, deuda CC y deuda a proveedores muestran los saldos exactos

    Scenario: El filtro temporal de hoy, 7 días y mes separa correctamente los acumulados históricos
      Given ventas confirmadas hoy y hace diez días sobre el mismo catálogo
      When el administrador consulta el panel gerencial para los períodos "hoy", "7d" y "mes"
      Then cada ventana temporal incluye únicamente los movimientos del período seleccionado

    Scenario: El margen bruto estimado aplica aritmética entera y redondeo Half-Up sin punto flotante
      Given una venta confirmada de 1500 Mili-unidad con costo unitario de 3333 centavos y subtotal de 10000 centavos
      When el administrador consulta el margen bruto estimado en el panel gerencial
      Then el margen bruto estimado resulta exacto en 5000 centavos con redondeo Half-Up

  Rule: Las alertas de stock, rotación, transferencias y margen se resuelven en menos de 5 ms

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Las alertas de inventario respetan stock negativo, stock bajo y stock mínimo en cero
      Given productos con stock negativo, stock por debajo del mínimo y stock en cero con mínimo cero
      When el administrador consulta el panel de alertas operativas
      Then el panel alerta el producto con stock negativo y el de stock bajo
      And omite el producto con stock mínimo configurado en cero

    Scenario: Las alertas de rotación, transferencias y Ganancia Objetivo responden en menos de 5 ms
      Given un catálogo numeroso con productos sin rotación, transferencias pendientes y desvío de margen
      When el administrador consulta el panel de alertas operativas midiendo su latencia
      Then la consulta de alertas responde en menos de 5 milisegundos con todos los grupos informados

  Rule: Los productos transicionan automáticamente según rotación y stock sin romper la búsqueda FTS5

    Background:
      Given un núcleo de persistencia iniciado sobre disco real
      And un usuario autenticado con rol "ADMIN"

    Scenario: Un producto con stock y sin ventas recientes pasa a SIN_ROTACION manteniendo disponibilidad en FTS5
      Given un producto en estado "ACTIVO" con stock 4000 Mili-unidad y última venta hace 95 días
      When se ejecuta la evaluación automática de estados de productos
      Then el producto pasa a estado "SIN_ROTACION" permaneciendo vendible y localizable por búsqueda FTS5

    Scenario: Un producto sin stock, sin ventas ni compras recientes pasa a INACTIVO y se oculta en mostrador
      Given un producto en estado "ACTIVO" con stock 0 Mili-unidad y sin ventas ni compras desde hace 95 días
      When se ejecuta la evaluación automática de estados de productos
      Then el producto pasa a estado "INACTIVO" y queda excluido de la búsqueda operativa en mostrador

    Scenario: Una nueva compra o reactivación manual devuelve el producto a estado ACTIVO
      Given productos en estado "SIN_ROTACION" e "INACTIVO"
      When se registra una compra sobre el producto inactivo y el administrador reactiva manualmente el restante
      Then ambos productos recuperan el estado "ACTIVO" y quedan disponibles en mostrador

  Rule: La rutina de backups 3-2-1 valida integridad con VACUUM INTO sin bloquear escrituras y exige RBAC ADMIN

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El backup 3-2-1 genera copia consistente con VACUUM INTO y valida integridad sin bloquear ventas
      Given un usuario autenticado con rol "ADMIN"
      And ventas confirmadas registradas en la base operativa
      When el administrador dispara un backup manual con destino local configurado
      Then se genera un respaldo validado con integrity_check, foreign_key_check y ventas no decrecientes
      And queda asentado un registro inmutable en el historial de backups con estado "OK"

    Scenario: Un destino externo desconectado conserva el backup local y marca COPIA_EXTERNA_PENDIENTE
      Given un usuario autenticado con rol "ADMIN"
      And un destino externo de respaldo inaccesible o desmontado
      When el administrador dispara un backup manual 3-2-1
      Then el backup local válido se conserva en disco y el historial registra estado "COPIA_EXTERNA_PENDIENTE"

    Scenario: Un respaldo fallido o con conteo decreciente de ventas descarta el temporal y registra FALLIDO
      Given un usuario autenticado con rol "ADMIN"
      And un respaldo previo exitoso con mayor cantidad de ventas que la base actual simulada
      When se ejecuta la validación de integridad del backup
      Then el archivo temporal es eliminado y el historial registra estado "FALLIDO" visible como alerta crítica

    Scenario: La retención GFS conserva copias según ventana 7d, 4s y 12m
      Given un usuario autenticado con rol "ADMIN"
      And un directorio de respaldos con archivos diarios históricos que exceden la ventana de retención
      When se ejecuta la poda de retención GFS sobre el directorio local
      Then se conservan las copias dentro de las ventanas diaria, semanal y mensual y se eliminan las excedentes

    Scenario: La ejecución concurrente de backups es rechazada sin corromper la copia en curso
      Given un usuario autenticado con rol "ADMIN"
      And un proceso de backup en ejecución sobre el coordinador
      When se solicita iniciar un segundo backup en paralelo
      Then la segunda solicitud es rechazada por conflicto de concurrencia sin afectar el respaldo en curso

    Scenario Outline: Los roles de mostrador tienen prohibido el acceso al dashboard, alertas y backups
      Given un usuario autenticado con rol "<rol>"
      When el usuario intenta acceder al panel gerencial, alertas operativas o ejecución de backups
      Then el acceso administrativo es denegado por falta de permisos RBAC

      Examples:
        | rol      |
        | CAJA     |
        | VENDEDOR |
