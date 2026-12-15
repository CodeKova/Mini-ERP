Feature: Seguridad RBAC, sesiones LAN y recuperación local sin internet
  Como administrador de un comercio en erp-mini
  Quiero controlar el acceso por roles con Argon2id y recuperar el acceso localmente
  Para proteger operaciones críticas sin depender de internet ni credenciales por defecto

  Rule: Una instalación limpia no posee credenciales por defecto

    Scenario: Rechazo de inicio de sesión antes de inicializar el primer administrador
      Given una instalación limpia sin usuarios registrados
      When un operador intenta iniciar sesión con credenciales por defecto
      Then el acceso es rechazado por credenciales inválidas

    Scenario: Inicialización del administrador mediante comando local
      Given una instalación limpia sin usuarios registrados
      When se ejecuta la recuperación local del administrador con una nueva clave
      Then el usuario con rol "ADMIN" queda habilitado con hash Argon2id
      And el administrador puede iniciar sesión con la nueva clave

    Scenario: Reseteo del administrador revoca sesiones previas
      Given un administrador con una sesión activa previa
      When se ejecuta la recuperación local del administrador con una nueva clave
      Then las sesiones previas del administrador quedan revocadas

  Rule: Las sesiones y autorizaciones RBAC se validan en el servidor según el rol

    Scenario Outline: Rechazo de acceso con sesión inválida en entorno LAN
      Given un usuario autenticado con sesión activa emitida por el servidor
      When la sesión pasa a estado "<estado_sesion>"
      Then el servidor rechaza el acceso protegido por sesión inválida

      Examples:
        | estado_sesion |
        | expirada      |
        | revocada      |

    Scenario Outline: Autorización por rol sobre áreas administrativas, de caja y mostrador
      Given un usuario autenticado con rol "<rol>"
      When intenta operar en el área "<area>"
      Then el servidor responde con "<resultado>"

      Examples:
        | rol      | area           | resultado |
        | ADMIN    | administración | permitido |
        | ADMIN    | caja           | permitido |
        | ADMIN    | mostrador      | permitido |
        | CAJA     | caja           | permitido |
        | CAJA     | mostrador      | permitido |
        | CAJA     | administración | denegado  |
        | VENDEDOR | mostrador      | permitido |
        | VENDEDOR | caja           | denegado  |
        | VENDEDOR | administración | denegado  |

    Scenario Outline: Validación de PIN de supervisor con Argon2id
      Given un usuario supervisor con PIN configurado
      When se verifica un PIN "<validez_pin>"
      Then la autorización de supervisor resulta "<resultado>"

      Examples:
        | validez_pin | resultado |
        | correcto    | aceptada  |
        | incorrecto  | rechazada |
