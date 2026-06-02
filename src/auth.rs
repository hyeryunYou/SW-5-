use std::sync::OnceLock;

use argon2::password_hash::{rand_core::OsRng, PasswordHash, SaltString};
use argon2::{Argon2, PasswordHasher, PasswordVerifier};
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

use crate::{now_unix, AppError};

struct Keys {
    encoding: EncodingKey,
    decoding: DecodingKey,
}
static KEYS: OnceLock<Keys> = OnceLock::new();

pub fn init_keys(secret: &str) {
    let _ = KEYS.set(Keys {
        encoding: EncodingKey::from_secret(secret.as_bytes()),
        decoding: DecodingKey::from_secret(secret.as_bytes()),
    });
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: String,
    exp: usize,
}

pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| AppError::Internal(format!("hash 실패: {e}")))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(parsed) => Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok(),
        Err(_) => false,
    }
}

/// user 키로 7일짜리 JWT 발급.
pub fn create_token(user_key: &str) -> Result<String, AppError> {
    let exp = (now_unix() + 7 * 24 * 3600) as usize;
    let claims = Claims { sub: user_key.to_string(), exp };
    let keys = KEYS.get().expect("keys not initialized");
    encode(&Header::default(), &claims, &keys.encoding)
        .map_err(|e| AppError::Internal(format!("jwt 발급 실패: {e}")))
}

/// 핸들러 인자에 `user: AuthUser`만 넣으면 Bearer 토큰을 자동 검증한다.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_key: String,
}

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(AppError::Unauthorized)?;
        let token = header.strip_prefix("Bearer ").ok_or(AppError::Unauthorized)?;

        let keys = KEYS.get().expect("keys not initialized");
        let data = decode::<Claims>(token, &keys.decoding, &Validation::default())
            .map_err(|_| AppError::Unauthorized)?;

        Ok(AuthUser { user_key: data.claims.sub })
    }
}
