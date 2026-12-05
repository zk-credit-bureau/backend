use sqlx::PgPool;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::{CreateUserRequest, User, UserRole};

pub async fn create_user(pool: &PgPool, req: &CreateUserRequest) -> Result<User, AppError> {
    let id = Uuid::new_v4();
    let now = chrono::Utc::now();

    let row = sqlx::query_as!(
        UserRow,
        r#"
        INSERT INTO users (id, stellar_address, public_key, display_name, role, created_at, updated_at)
        VALUES ($1, $2, $3, $4, 'user', $5, $5)
        RETURNING id, stellar_address, public_key, display_name, role, created_at, updated_at
        "#,
        id,
        req.stellar_address,
        req.public_key,
        req.display_name,
        now,
        )
        .fetch_one(pool)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(ref db_err) if db_err.constraint() == Some("users_stellar_address_key") => {
                AppError::ConflictError("User with this stellar address already exists".into())
            }
            _ => AppError::InternalError(e.to_string()),
        })?;

    Ok(row.into_user())
}

pub async fn get_user_by_id(pool: &PgPool, user_id: Uuid) -> Result<User, AppError> {
    let row = sqlx::query_as!(
        UserRow,
        "SELECT id, stellar_address, public_key, display_name, role, created_at, updated_at FROM users WHERE id = $1",
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("User not found".into()))?;

    Ok(row.into_user())
}

pub async fn get_user_by_address(pool: &PgPool, stellar_address: &str) -> Result<Option<User>, AppError> {
    let row = sqlx::query_as!(
        UserRow,
        "SELECT id, stellar_address, public_key, display_name, role, created_at, updated_at FROM users WHERE stellar_address = $1",
        stellar_address,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok(row.map(|r| r.into_user()))
}

pub async fn update_user_display_name(pool: &PgPool, user_id: Uuid, display_name: Option<&str>) -> Result<User, AppError> {
    let now = chrono::Utc::now();
    let row = sqlx::query_as!(
        UserRow,
        r#"
        UPDATE users SET display_name = $1, updated_at = $2
        WHERE id = $3
        RETURNING id, stellar_address, public_key, display_name, role, created_at, updated_at
        "#,
        display_name,
        now,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("User not found".into()))?;

    Ok(row.into_user())
}

pub async fn update_user_role(pool: &PgPool, user_id: Uuid, role: &UserRole) -> Result<User, AppError> {
    let role_str = match role {
        UserRole::User => "user",
        UserRole::Verifier => "verifier",
        UserRole::Admin => "admin",
    };
    let now = chrono::Utc::now();
    let row = sqlx::query_as!(
        UserRow,
        r#"
        UPDATE users SET role = $1, updated_at = $2
        WHERE id = $3
        RETURNING id, stellar_address, public_key, display_name, role, created_at, updated_at
        "#,
        role_str,
        now,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?
    .ok_or_else(|| AppError::NotFound("User not found".into()))?;

    Ok(row.into_user())
}

pub async fn list_users(pool: &PgPool, offset: i64, limit: i64) -> Result<(Vec<User>, i64), AppError> {
    let count: i64 = sqlx::query_scalar!("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .map_err(|e| AppError::InternalError(e.to_string()))?
        .unwrap_or(0);

    let rows = sqlx::query_as!(
        UserRow,
        "SELECT id, stellar_address, public_key, display_name, role, created_at, updated_at FROM users ORDER BY created_at DESC LIMIT $1 OFFSET $2",
        limit,
        offset,
    )
    .fetch_all(pool)
    .await
    .map_err(|e| AppError::InternalError(e.to_string()))?;

    Ok((rows.into_iter().map(|r| r.into_user()).collect(), count))
}

struct UserRow {
    id: Uuid,
    stellar_address: String,
    public_key: String,
    display_name: Option<String>,
    role: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

impl UserRow {
    fn into_user(self) -> User {
        User {
            id: self.id.to_string(),
            stellar_address: self.stellar_address,
            public_key: self.public_key,
            display_name: self.display_name,
            role: match self.role.as_str() {
                "admin" => UserRole::Admin,
                "verifier" => UserRole::Verifier,
                _ => UserRole::User,
            },
            created_at: self.created_at.timestamp(),
            updated_at: self.updated_at.timestamp(),
        }
    }
}
