mod auth;
mod handlers;
mod models;

use std::env;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde::Serialize;
use surrealdb::engine::any::{self, Any};
use surrealdb::opt::auth::Root;
use surrealdb::Surreal;

// ==================== 공유 상태 ====================
#[derive(Clone)]
pub struct AppState {
    pub db: Surreal<Any>,
    pub upload_dir: String,
}

/// 현재 시각(unix epoch 초). chrono 없이 std만으로.
pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

// ==================== 에러 → HTTP 변환 ====================
// thiserror 없이 직접 구현.
#[derive(Debug)]
pub enum AppError {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
    EmailTaken,
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

// DB 에러는 ? 로 자동 흡수되어 500 처리된다.
impl From<surrealdb::Error> for AppError {
    fn from(e: surrealdb::Error) -> Self {
        AppError::Internal(format!("DB: {e}"))
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, "인증이 필요합니다".into()),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "권한이 없습니다".into()),
            AppError::NotFound => (StatusCode::NOT_FOUND, "찾을 수 없습니다".into()),
            AppError::EmailTaken => (StatusCode::CONFLICT, "이미 존재하는 이메일입니다".into()),
            AppError::Internal(m) => {
                eprintln!("internal error: {m}");
                (StatusCode::INTERNAL_SERVER_ERROR, "서버 오류".into())
            }
        };
        (status, Json(ErrorBody { error: msg })).into_response()
    }
}

// ==================== DB 연결 ====================
async fn init_db() -> Result<Surreal<Any>, Box<dyn std::error::Error + Send + Sync>> {
    let url = env::var("SURREAL_URL").unwrap_or_else(|_| "rocksdb://./data".into());
    let db = any::connect(&url).await?;

    // 원격 서버(ws/http)일 때만 로그인. 임베디드는 인증 없음.
    if url.starts_with("ws") || url.starts_with("http") {
        let username = env::var("SURREAL_USER").unwrap_or_else(|_| "root".into());
        let password = env::var("SURREAL_PASS").unwrap_or_else(|_| "root".into());
        db.signin(Root { username, password }).await?;
    }

    let ns = env::var("SURREAL_NS").unwrap_or_else(|_| "app".into());
    let dbname = env::var("SURREAL_DB").unwrap_or_else(|_| "app".into());
    db.use_ns(ns).use_db(dbname).await?;

    db.query("DEFINE INDEX IF NOT EXISTS user_email ON user FIELDS email UNIQUE")
        .await?;

    println!("connected to surrealdb at {url}");
    Ok(db)
}

#[tokio::main]
async fn main() {
    let secret = env::var("JWT_SECRET").unwrap_or_else(|_| "dev-secret-change-me".into());
    auth::init_keys(&secret);

    let upload_dir = env::var("UPLOAD_DIR").unwrap_or_else(|_| "./uploads".into());
    tokio::fs::create_dir_all(&upload_dir).await.expect("업로드 디렉토리 생성 실패");

    let db = init_db().await.expect("DB 연결 실패");
    let state = AppState { db, upload_dir };

    let app = Router::new()
        .route("/api/auth/register", post(handlers::register))
        .route("/api/auth/login", post(handlers::login))
        .route("/api/me", get(handlers::me))
        .route("/api/events", get(handlers::list_events).post(handlers::create_event))
        .route("/api/events/{id}", patch(handlers::update_event).delete(handlers::delete_event))
        .route("/api/images", get(handlers::list_images).post(handlers::upload_image))
        .route("/api/images/{id}/file", get(handlers::get_image_file))
        .route("/health", get(|| async { "ok" }))
        .with_state(state);

    let addr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("포트 바인딩 실패");
    println!("listening on http://{addr}");
    axum::serve(listener, app).await.expect("서버 실행 실패");
}
