use axum::extract::FromRequestParts;
use axum::http::header::COOKIE;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};

use crate::db::{Database, DbError};

use super::session::{validate_session, SESSION_COOKIE_NAME};
use super::AuthError;

/// Roles cerrados del sistema (`INV-SEC-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Caja,
    Vendedor,
}

impl Role {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ADMIN" => Some(Self::Admin),
            "CAJA" => Some(Self::Caja),
            "VENDEDOR" => Some(Self::Vendedor),
            _ => None,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Admin => "ADMIN",
            Self::Caja => "CAJA",
            Self::Vendedor => "VENDEDOR",
        }
    }

    /// Matriz de autorización RBAC por área funcional.
    pub fn can_access(&self, area: Area) -> bool {
        match self {
            Self::Admin => true,
            Self::Caja => matches!(area, Area::Caja | Area::Pos),
            Self::Vendedor => matches!(area, Area::Pos),
        }
    }
}

/// Áreas protegidas por RBAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Area {
    Admin,
    Caja,
    Pos,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: i64,
    pub username: String,
    pub rol: Role,
}

/// Permite que los extractores RBAC accedan a `Database` desde el estado de Axum.
pub trait HasDatabase {
    fn db(&self) -> &Database;
}

fn extract_session_cookie(parts: &Parts) -> Option<String> {
    let cookie_header = parts.headers.get(COOKIE)?.to_str().ok()?;
    for pair in cookie_header.split(';') {
        let trimmed = pair.trim();
        if let Some((name, value)) = trimmed.split_once('=') {
            if name.trim() == SESSION_COOKIE_NAME && !value.trim().is_empty() {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

fn auth_error_to_response(err: AuthError) -> Response {
    match err {
        AuthError::Unauthorized | AuthError::InvalidCredentials => {
            (StatusCode::UNAUTHORIZED, "Sesión inválida o no autenticado").into_response()
        }
        AuthError::Forbidden => {
            (StatusCode::FORBIDDEN, "Acceso denegado para su rol").into_response()
        }
        AuthError::Db(DbError::WriterBusyTimeout) => (
            StatusCode::SERVICE_UNAVAILABLE,
            "Servidor ocupado, reintente en unos segundos",
        )
            .into_response(),
        AuthError::HashError(_) | AuthError::Db(_) => {
            (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
        }
    }
}

async fn require_area<S>(parts: &Parts, state: &S, area: Area) -> Result<AuthenticatedUser, Response>
where
    S: HasDatabase + Sync,
{
    let token = extract_session_cookie(parts)
        .ok_or_else(|| auth_error_to_response(AuthError::Unauthorized))?;

    let user = validate_session(state.db(), &token)
        .await
        .map_err(auth_error_to_response)?;

    if !user.rol.can_access(area) {
        return Err(auth_error_to_response(AuthError::Forbidden));
    }

    Ok(user)
}

/// Extractor Axum que exige rol `ADMIN`.
pub struct RequireAdmin(pub AuthenticatedUser);

impl<S> FromRequestParts<S> for RequireAdmin
where
    S: HasDatabase + Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        require_area(parts, state, Area::Admin).await.map(Self)
    }
}

/// Extractor Axum que exige rol `ADMIN` o `CAJA`.
pub struct RequireCaja(pub AuthenticatedUser);

impl<S> FromRequestParts<S> for RequireCaja
where
    S: HasDatabase + Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        require_area(parts, state, Area::Caja).await.map(Self)
    }
}

/// Extractor Axum que exige rol `ADMIN`, `CAJA` o `VENDEDOR`.
pub struct RequirePos(pub AuthenticatedUser);

impl<S> FromRequestParts<S> for RequirePos
where
    S: HasDatabase + Send + Sync,
{
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        require_area(parts, state, Area::Pos).await.map(Self)
    }
}
