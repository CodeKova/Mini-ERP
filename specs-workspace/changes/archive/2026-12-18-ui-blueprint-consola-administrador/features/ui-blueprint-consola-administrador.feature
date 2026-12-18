Feature: Consola de Administrador Blueprint Técnico y Monitor de Sistema

  Rule: La Consola ADMIN aplica la gramática Blueprint Técnico en todas sus vistas sin dependencias externas

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las vistas de la Consola ADMIN se renderizan bajo el App Shell Blueprint
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "<vista>"
      Then el App Shell de administrador expone barra lateral colapsable
      And el App Shell incluye cabecera superior con conmutador de tema
      And la navegación del App Shell incluye acceso a Sistema
      And el enlace del módulo actual marca estado activo accesible
      And la vista aplica la gramática Blueprint Técnico con tablas responsivas
      And la vista muestra cifras con tipografía tabular

      Examples:
        | vista           |
        | Panel Gerencial |
        | Alertas         |
        | Backups 3-2-1   |
        | Códigos         |
        | Sistema         |

  Rule: Las acciones sensibles administrativas exigen confirmación explícita mediante diálogo modal nativo

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario Outline: Las vistas administrativas protegen acciones sensibles con diálogo de confirmación accesible
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "<vista>"
      Then la acción "<accion>" exige confirmación mediante diálogo modal nativo

      Examples:
        | vista         | accion                         |
        | Backups 3-2-1 | ejecutar backup manual         |
        | Alertas       | reactivar producto sin rotación |
        | Códigos       | eliminar código asociado       |

  Rule: El monitor GET /admin/sistema expone invariantes, variables ERP_* sanitizadas y sesiones sin filtrar secretos

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El administrador consulta el monitor de sistema con invariantes y variables ERP_* sanitizadas
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Sistema"
      Then la vista informa el estado read-only de las 6 invariantes del núcleo
      And la vista muestra exclusivamente las variables ERP_* sanitizadas de configuración
      And la tabla de sesiones activas omite tokens de sesión
      And la tabla de sesiones activas oculta credenciales criptográficas

    Scenario: Un usuario con rol CAJA tiene vedado el acceso al monitor y revocación de sistema
      Given un usuario autenticado con rol "CAJA"
      When intenta acceder al monitor de sistema administrativo
      Then el acceso administrativo es denegado por falta de permisos RBAC

  Rule: La revocación de sesiones activas en /admin/sistema exige PIN Supervisor Argon2id y registra auditoría

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El administrador revoca una sesión activa ajena con PIN Supervisor válido y auditoría
      Given un usuario autenticado con rol "ADMIN"
      And existe una sesión activa de otro operador en el sistema
      When revoca la sesión activa ajena ingresando el PIN Supervisor válido
      Then la sesión objetivo queda revocada inmediatamente
      And se registra un evento inmutable en la auditoría administrativa

    Scenario: La revocación con PIN Supervisor inválido es rechazada sin mutar estado
      Given un usuario autenticado con rol "ADMIN"
      And existe una sesión activa de otro operador en el sistema
      When intenta revocar la sesión activa ajena con un PIN Supervisor inválido
      Then la revocación es rechazada por autorización insuficiente
      And la sesión objetivo continúa activa

    Scenario: La auto-revocación de la propia sesión administrativa es rechazada por conflicto
      Given un usuario autenticado con rol "ADMIN"
      When intenta revocar su propia sesión administrativa actual con PIN Supervisor válido
      Then la auto-revocación es rechazada por conflicto
      And la sesión propia continúa activa
