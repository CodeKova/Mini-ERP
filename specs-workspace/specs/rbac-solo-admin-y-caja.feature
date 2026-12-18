Feature: Consolidación RBAC a roles cerrados ADMIN y CAJA
  Como administrador de erp-mini
  Quiero consolidar los permisos operativos en los únicos roles ADMIN y CAJA eliminando VENDEDOR
  Para unificar mostrador y caja manteniendo el aislamiento estricto de información sensible

  Rule: La migración consolida VENDEDOR en CAJA, revoca sesiones migradas y preserva históricos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: Migración consolida VENDEDOR a CAJA, revoca sesiones y preserva Pedidos POS históricos
      Given una base previa con usuario "VENDEDOR" con sesión activa más Pedido POS histórico
      When se aplica la migración de consolidación RBAC hacia roles cerrados
      Then el usuario migrado pasa a tener rol "CAJA"
      And la sesión previa del usuario migrado queda revocada
      And el Pedido POS histórico conserva su autoría, ítems con monto total intacto

    Scenario: Esquema y dominio rechazan el rol legado VENDEDOR tras la consolidación
      When se intenta registrar un usuario con rol legado "VENDEDOR"
      Then la operación es rechazada por restricción de rol cerrado

  Rule: El rol CAJA opera mostrador y caja sin acceso a administración

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Un operador CAJA opera mostrador y caja con denegación administrativa
      Given un usuario autenticado con rol "CAJA"
      When intenta operar en el área "<area>"
      Then el servidor responde con "<resultado>"

      Examples:
        | area           | resultado |
        | mostrador      | permitido |
        | caja           | permitido |
        | administración | denegado  |

    Scenario: App Shell de CAJA expone módulos operativos sin enlaces administrativos
      Given un usuario autenticado con rol "CAJA"
      When solicita la vista principal de su área web
      Then la navegación del App Shell oculta enlaces administrativos
      And el App Shell incluye el botón para cerrar sesión
