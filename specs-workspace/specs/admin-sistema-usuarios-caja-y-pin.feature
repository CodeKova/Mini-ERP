Feature: Gestión de usuarios CAJA y rotación de PIN Supervisor en Sistema
  Como administrador de erp-mini
  Quiero gestionar usuarios CAJA y rotar mi PIN Supervisor desde /admin/sistema
  Para operar mostrador y caja con seguridad Argon2id y auditoría sin intervenir la base de datos

  Rule: El administrador gestiona usuarios CAJA desde /admin/sistema con PIN Supervisor Argon2id y auditoría

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: La vista de Sistema expone gestión de operadores CAJA y rotación de PIN sin filtrar secretos
      Given un usuario autenticado con rol "ADMIN"
      When solicita la vista de "Sistema"
      Then la vista expone la gestión de operadores CAJA con diálogos modales nativos
      And la vista expone el control para rotar el PIN Supervisor
      And la tabla de sesiones activas oculta credenciales criptográficas

    Scenario: El administrador crea un operador CAJA con PIN Supervisor válido y auditoría
      Given un usuario autenticado con rol "ADMIN"
      When crea un operador CAJA "caja_turno2" ingresando PIN Supervisor válido
      Then el operador CAJA "caja_turno2" queda registrado activo
      And el operador CAJA "caja_turno2" puede iniciar sesión
      And se registra auditoría administrativa para "CREAR_USUARIO_CAJA"

    Scenario: Desactivar un operador CAJA revoca sus sesiones activas y bloquea nuevos ingresos
      Given un usuario autenticado con rol "ADMIN"
      And existe una sesión activa de otro operador en el sistema
      When desactiva al operador CAJA "otro_caja" ingresando el PIN Supervisor válido
      Then el operador CAJA "otro_caja" queda inactivo con sus sesiones previas revocadas
      And el operador CAJA "otro_caja" tiene bloqueado iniciar sesión
      And se registra auditoría administrativa para "DESACTIVAR_USUARIO_CAJA"

    Scenario: Resetear la contraseña de un operador CAJA actualiza credencial y revoca sesiones previas
      Given un usuario autenticado con rol "ADMIN"
      And existe una sesión activa de otro operador en el sistema
      When resetea la contraseña del operador CAJA "otro_caja" con PIN Supervisor válido
      Then las sesiones previas de "otro_caja" quedan revocadas
      And el operador CAJA "otro_caja" autentica con la nueva contraseña
      And se registra auditoría administrativa para "RESETEAR_PASSWORD_CAJA"

    Scenario: Un operador CAJA tiene vedada la gestión de usuarios y rotación de PIN Supervisor
      Given un usuario autenticado con rol "CAJA"
      When intenta gestionar operadores CAJA desde el panel administrativo
      Then el acceso administrativo es denegado por falta de permisos RBAC

    Scenario: La creación de operador CAJA con PIN Supervisor inválido es rechazada
      Given un usuario autenticado con rol "ADMIN"
      When intenta crear un operador CAJA con PIN Supervisor inválido
      Then la operación administrativa es rechazada por autorización insuficiente

    Scenario: La creación de operador CAJA con username duplicado es rechazada por conflicto
      Given un usuario autenticado con rol "ADMIN"
      And existe una sesión activa de otro operador en el sistema
      When intenta crear un operador CAJA duplicado "otro_caja" con PIN Supervisor válido
      Then la operación administrativa es rechazada por conflicto

    Scenario: El CRUD de operadores CAJA rechaza mutar una cuenta con rol ADMIN
      Given un usuario autenticado con rol "ADMIN"
      When intenta desactivar la cuenta administrativa "user_admin" desde el CRUD de operadores CAJA
      Then la operación administrativa es rechazada por autorización insuficiente

  Rule: El administrador rota su PIN Supervisor Argon2id desde /admin/sistema validando credenciales

    Background:
      Given un núcleo de persistencia iniciado sobre disco real

    Scenario: El administrador rota su PIN Supervisor vigente con credenciales válidas
      Given un usuario autenticado con rol "ADMIN"
      When rota su PIN Supervisor vigente hacia "5678" con credenciales válidas
      Then el nuevo PIN Supervisor "5678" queda activo
      And el PIN Supervisor anterior deja de ser válido
      And se registra auditoría administrativa para "ROTAR_PIN_SUPERVISOR"

    Scenario: La rotación de PIN Supervisor con credencial actual inválida es rechazada sin mutar estado
      Given un usuario autenticado con rol "ADMIN"
      When intenta rotar su PIN Supervisor con una credencial actual inválida
      Then la operación administrativa es rechazada por autorización insuficiente
      And el PIN Supervisor anterior continúa vigente

    Scenario: La rotación de PIN Supervisor con formato inválido es rechazada sin mutar estado
      Given un usuario autenticado con rol "ADMIN"
      When intenta rotar su PIN Supervisor hacia un valor inválido "12a"
      Then la operación administrativa es rechazada por validación de formato
      And el PIN Supervisor anterior continúa vigente
