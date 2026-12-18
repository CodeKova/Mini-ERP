Feature: Vistas Blueprint Técnico de Compras, Proveedores, Remarcador y CSV

  Rule: Las vistas administrativas de abastecimiento y precios aplican la gramática Blueprint Técnico

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las vistas de Compras, Proveedores, Remarcador y CSV se renderizan bajo el App Shell Blueprint
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "<vista>"
      Then el App Shell de administrador expone barra lateral colapsable
      And el App Shell incluye cabecera superior con conmutador de tema
      And el enlace del módulo actual marca estado activo accesible
      And la vista aplica la gramática Blueprint Técnico con tablas responsivas
      And la vista muestra cifras con tipografía tabular

      Examples:
        | vista             |
        | Compras y Precios |
        | Proveedores       |
        | Remarcador Masivo |
        | Puente CSV        |

  Rule: Remarcador y Puente CSV exigen confirmación modal nativa sin doble envío

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Remarcador Masivo y Puente CSV protegen sus operaciones con diálogo modal nativo
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "<vista>"
      Then la acción "<accion>" exige confirmación mediante diálogo modal nativo

      Examples:
        | vista             | accion                     |
        | Remarcador Masivo | aplicar remarcación masiva |
        | Puente CSV        | importar catálogo CSV      |

  Rule: El comparador por Costo Aterrizado soporta HTMX Blueprint y RBAC ADMIN

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El comparador por Costo Aterrizado devuelve fragmento Blueprint ante cabecera HTMX
      Given un usuario autenticado con rol "ADMIN"
      And compra al proveedor Alfa: costo neto 10000, flete 1500 Basis Points, IVA 2100 Basis Points
      And compra al proveedor Beta: costo neto 10500, flete 0 Basis Points, IVA 2100 Basis Points
      When el administrador consulta el comparador HTMX del producto
      Then el fragmento del comparador muestra la tabla Blueprint ordenada con Beta primero

    Scenario Outline: Un usuario con rol CAJA tiene vedado el acceso a vistas de abastecimiento y remarcación
      Given un usuario autenticado con rol "CAJA"
      When intenta acceder a la vista administrativa "<ruta>"
      Then el acceso administrativo es denegado por falta de permisos RBAC

      Examples:
        | ruta               |
        | /admin/compras     |
        | /admin/proveedores |
        | /admin/remarcador  |
        | /admin/csv         |
