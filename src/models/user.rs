use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct User {
    pub id: String,
    pub stellar_address: String,
    pub public_key: String,
    pub display_name: Option<String>,
    pub role: UserRole,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UserRole {
    User,
    Verifier,
    Admin,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub stellar_address: String,
    pub public_key: String,
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRequest {
    pub display_name: Option<String>,
}

impl User {
    pub fn is_admin(&self) -> bool {
        self.role == UserRole::Admin
    }

    pub fn is_verifier(&self) -> bool {
        self.role == UserRole::Verifier || self.role == UserRole::Admin
    }
}
