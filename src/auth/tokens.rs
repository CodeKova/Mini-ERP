use rusqlite::OptionalExtension;

use crate::db::Database;

use super::rbac::{AuthenticatedUser, Role};
use super::session::{generate_token, hash_token, now_unix_ts};
use super::AuthError;

pub const API_TOKEN_PREFIX: &str = "erp_tok_";

#[derive(Debug, Clone)]
pub struct ApiTokenInfo {
    pub id: i64,
    pub usuario_id: i64,
    pub username: String,
    pub nombre: String,
    pub token_prefix: String,
    pub creado_ts: i64,
    pub expira_ts: Option<i64>,
    pub ultimo_uso_ts: Option<i64>,
    pub revocada_ts: Option<i64>,
}

impl ApiTokenInfo {
    pub fn estado(&self, now_ts: i64) -> &'static str {
        if self.revocada_ts.is_some() {
            "revocado"
        } else if self.expira_ts.is_some_and(|exp| exp <= now_ts) {
            "expirado"
        } else {
            "activo"
        }
    }
}

fn build_raw_token() -> String {
    format!("{API_TOKEN_PREFIX}{}", generate_token())
}

fn extract_prefix(raw_token: &str) -> String {
    raw_token.chars().take(12).collect()
}

/// Emite un nuevo API token para un usuario `ADMIN` activo.
/// Retorna la metadata persistida y el secreto crudo (expuesto una única vez).
pub async fn create_api_token(
    db: &Database,
    usuario_id: i64,
    nombre: &str,
    ttl_dias: Option<u64>,
) -> Result<(ApiTokenInfo, String), AuthError> {
    let nombre_clean = nombre.trim().to_string();
    if nombre_clean.is_empty() || nombre_clean.len() > 100 {
        return Err(AuthError::InvalidInput(
            "El nombre del API token debe tener entre 1 y 100 caracteres".to_string(),
        ));
    }
    if let Some(dias) = ttl_dias {
        if dias == 0 || dias > 3650 {
            return Err(AuthError::InvalidInput(
                "ttl_dias debe estar entre 1 y 3650".to_string(),
            ));
        }
    }

    let user_row: Option<(String, String, i64)> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT username, rol, activo FROM usuarios WHERE id = ?1",
                    [usuario_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            Ok(res)
        })
        .await?;

    let (username, rol_str, activo) = user_row.ok_or(AuthError::Unauthorized)?;
    if activo != 1 {
        return Err(AuthError::Unauthorized);
    }
    if Role::parse(&rol_str) != Some(Role::Admin) {
        return Err(AuthError::Forbidden);
    }

    let raw_token = build_raw_token();
    let token_prefix = extract_prefix(&raw_token);
    let token_hash = hash_token(&raw_token);
    let creado_ts = now_unix_ts();
    let expira_ts = ttl_dias.map(|d| creado_ts + (d as i64) * 86_400);

    let nombre_db = nombre_clean.clone();
    let prefix_db = token_prefix.clone();
    let hash_db = token_hash.clone();

    let id = db
        .writer()
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO api_tokens (usuario_id, nombre, token_prefix, token_hash, creado_ts, expira_ts, ultimo_uso_ts, revocada_ts)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL)",
                rusqlite::params![
                    usuario_id,
                    nombre_db,
                    prefix_db,
                    hash_db,
                    creado_ts,
                    expira_ts
                ],
            )?;
            Ok(conn.last_insert_rowid())
        })
        .await?;

    Ok((
        ApiTokenInfo {
            id,
            usuario_id,
            username,
            nombre: nombre_clean,
            token_prefix,
            creado_ts,
            expira_ts,
            ultimo_uso_ts: None,
            revocada_ts: None,
        },
        raw_token,
    ))
}

/// Emite un API token buscando al usuario `ADMIN` por `username` (uso CLI).
pub async fn create_api_token_by_username(
    db: &Database,
    username: &str,
    nombre: &str,
    ttl_dias: Option<u64>,
) -> Result<(ApiTokenInfo, String), AuthError> {
    let uname = username.trim().to_string();
    let uid: Option<i64> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT id FROM usuarios WHERE username = ?1",
                    [uname],
                    |r| r.get(0),
                )
                .optional()?;
            Ok(res)
        })
        .await?;

    let usuario_id = uid.ok_or(AuthError::Unauthorized)?;
    create_api_token(db, usuario_id, nombre, ttl_dias).await
}

/// Valida un `Bearer` API token sobre `DbReader` verificando vigencia, revocación y rol `ADMIN` activo.
pub async fn validate_api_token(
    db: &Database,
    raw_token: &str,
) -> Result<(AuthenticatedUser, i64), AuthError> {
    let trimmed = raw_token.trim();
    if trimmed.is_empty() {
        return Err(AuthError::Unauthorized);
    }
    let token_hash = hash_token(trimmed);
    let now = now_unix_ts();

    type TokenRow = (i64, i64, String, String, i64, Option<i64>, Option<i64>);
    let row: Option<TokenRow> = db
        .reader()
        .query(move |conn| {
            let res = conn
                .query_row(
                    "SELECT t.id, u.id, u.username, u.rol, u.activo, t.expira_ts, t.revocada_ts
                     FROM api_tokens t
                     JOIN usuarios u ON u.id = t.usuario_id
                     WHERE t.token_hash = ?1",
                    [token_hash],
                    |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                        ))
                    },
                )
                .optional()?;
            Ok(res)
        })
        .await?;

    let (token_id, user_id, username, rol_str, activo, expira_ts, revocada_ts) =
        row.ok_or(AuthError::Unauthorized)?;

    if activo != 1 || revocada_ts.is_some() || expira_ts.is_some_and(|exp| exp <= now) {
        return Err(AuthError::Unauthorized);
    }

    let rol = Role::parse(&rol_str).ok_or(AuthError::Unauthorized)?;
    if rol != Role::Admin {
        return Err(AuthError::Forbidden);
    }

    Ok((
        AuthenticatedUser {
            user_id,
            username,
            rol,
        },
        token_id,
    ))
}

/// Lista API tokens registrados (opcionalmente filtrados por `usuario_id`) desde `DbReader`.
pub async fn list_api_tokens(
    db: &Database,
    usuario_id_opt: Option<i64>,
) -> Result<Vec<ApiTokenInfo>, AuthError> {
    let rows = db
        .reader()
        .query(move |conn| {
            let sql = if usuario_id_opt.is_some() {
                "SELECT t.id, t.usuario_id, u.username, t.nombre, t.token_prefix, t.creado_ts, t.expira_ts, t.ultimo_uso_ts, t.revocada_ts
                 FROM api_tokens t
                 JOIN usuarios u ON u.id = t.usuario_id
                 WHERE t.usuario_id = ?1
                 ORDER BY t.creado_ts DESC, t.id DESC"
            } else {
                "SELECT t.id, t.usuario_id, u.username, t.nombre, t.token_prefix, t.creado_ts, t.expira_ts, t.ultimo_uso_ts, t.revocada_ts
                 FROM api_tokens t
                 JOIN usuarios u ON u.id = t.usuario_id
                 ORDER BY t.creado_ts DESC, t.id DESC"
            };
            let mut stmt = conn.prepare(sql)?;
            let map_row = |r: &rusqlite::Row<'_>| {
                Ok(ApiTokenInfo {
                    id: r.get(0)?,
                    usuario_id: r.get(1)?,
                    username: r.get(2)?,
                    nombre: r.get(3)?,
                    token_prefix: r.get(4)?,
                    creado_ts: r.get(5)?,
                    expira_ts: r.get(6)?,
                    ultimo_uso_ts: r.get(7)?,
                    revocada_ts: r.get(8)?,
                })
            };
            let list = if let Some(uid) = usuario_id_opt {
                stmt.query_map([uid], map_row)?
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                stmt.query_map([], map_row)?
                    .collect::<Result<Vec<_>, _>>()?
            };
            Ok(list)
        })
        .await?;

    Ok(rows)
}

/// Lista API tokens filtrando opcionalmente por `username`.
pub async fn list_api_tokens_by_username(
    db: &Database,
    username: Option<&str>,
) -> Result<Vec<ApiTokenInfo>, AuthError> {
    let uid_opt = match username {
        Some(uname) => {
            let u = uname.trim().to_string();
            let uid: Option<i64> = db
                .reader()
                .query(move |conn| {
                    let res = conn
                        .query_row("SELECT id FROM usuarios WHERE username = ?1", [u], |r| r.get(0))
                        .optional()?;
                    Ok(res)
                })
                .await?;
            Some(uid.ok_or(AuthError::Unauthorized)?)
        }
        None => None,
    };
    list_api_tokens(db, uid_opt).await
}

/// Revoca un API token por ID. Retorna `true` si se revocó ahora, `false` si no existía o ya estaba revocado.
pub async fn revoke_api_token(db: &Database, token_id: i64) -> Result<bool, AuthError> {
    let now = now_unix_ts();
    let changed = db
        .writer()
        .execute(move |conn| {
            let rows = conn.execute(
                "UPDATE api_tokens SET revocada_ts = ?1 WHERE id = ?2 AND revocada_ts IS NULL",
                rusqlite::params![now, token_id],
            )?;
            Ok(rows > 0)
        })
        .await?;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::session::{create_user, reset_admin};
    use tempfile::TempDir;

    #[tokio::test]
    async fn api_token_ciclo_de_vida_y_hash_sha256() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("tokens.db"), 5000).unwrap();
        reset_admin(&db, "admin", "secret123").unwrap();

        let (info, raw) = create_api_token_by_username(&db, "admin", "sync-proveedor", Some(30))
            .await
            .unwrap();
        assert!(raw.starts_with(API_TOKEN_PREFIX));
        assert_eq!(info.token_prefix, raw.chars().take(12).collect::<String>());
        assert!(info.expira_ts.is_some());

        // Verificar que en SQLite solo se guarda el hash SHA-256, nunca el secreto crudo
        let stored_hash: String = db
            .reader()
            .query({
                let tid = info.id;
                move |conn| {
                    Ok(conn.query_row(
                        "SELECT token_hash FROM api_tokens WHERE id = ?1",
                        [tid],
                        |r| r.get(0),
                    )?)
                }
            })
            .await
            .unwrap();
        assert_eq!(stored_hash, hash_token(&raw));
        assert_ne!(stored_hash, raw);

        // Validación positiva
        let (user, tid) = validate_api_token(&db, &raw).await.unwrap();
        assert_eq!(user.rol, Role::Admin);
        assert_eq!(tid, info.id);

        // Revocación
        assert!(revoke_api_token(&db, info.id).await.unwrap());
        assert!(matches!(
            validate_api_token(&db, &raw).await,
            Err(AuthError::Unauthorized)
        ));
    }

    #[tokio::test]
    async fn api_token_prohibido_para_roles_no_admin_y_revocado_en_reset_admin() {
        let dir = TempDir::new().unwrap();
        let db = Database::open(dir.path().join("tokens_rbac.db"), 5000).unwrap();
        reset_admin(&db, "admin", "secret123").unwrap();

        let caja_id = create_user(&db, "cajero1", "clave", None, Role::Caja)
            .await
            .unwrap();
        assert!(matches!(
            create_api_token(&db, caja_id, "no-deberia", None).await,
            Err(AuthError::Forbidden)
        ));

        let (_info, raw) = create_api_token_by_username(&db, "admin", "agente-local", None)
            .await
            .unwrap();
        assert!(validate_api_token(&db, &raw).await.is_ok());

        reset_admin(&db, "admin", "nueva_clave_456").unwrap();
        assert!(matches!(
            validate_api_token(&db, &raw).await,
            Err(AuthError::Unauthorized)
        ));
    }
}
