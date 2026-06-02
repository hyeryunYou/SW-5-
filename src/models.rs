use serde::{Deserialize, Serialize};
use surrealdb_types::SurrealValue;

// DB에 저장/조회되는 구조체는 SurrealValue를 파생(serde 대신).
// 시각은 unix epoch 초(i64)로, 이벤트 시작시간은 클라이언트가 준 ISO 문자열 그대로 저장.
// 내부 record id 대신 우리가 만든 uuid(`key`)를 공개 id로 쓴다.

// ============ User ============
#[derive(Debug, SurrealValue)]
pub struct User {
    pub key: String,
    pub email: String,
    pub password_hash: String,
    pub display_name: String,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct UserResponse {
    pub id: String,
    pub email: String,
    pub display_name: String,
}

impl From<User> for UserResponse {
    fn from(u: User) -> Self {
        Self { id: u.key, email: u.email, display_name: u.display_name }
    }
}

// ============ 인증 요청/응답 ============
#[derive(Debug, Deserialize)]
pub struct RegisterReq {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
pub struct LoginReq {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user: UserResponse,
}

// ============ Calendar Event ============
// DB 저장(SurrealValue) + HTTP 응답(Serialize) 둘 다. owner는 응답에서 숨김.
#[derive(Debug, Serialize, SurrealValue)]
pub struct Event {
    pub key: String,
    #[serde(skip_serializing)]
    pub owner: String,
    pub title: String,
    pub description: Option<String>,
    pub start_time: String,
    pub end_time: Option<String>,
    pub all_day: bool,
    pub created_at: i64,
}

#[derive(Debug, Deserialize)]
pub struct EventInput {
    pub title: String,
    pub description: Option<String>,
    pub start_time: String,
    pub end_time: Option<String>,
    #[serde(default)]
    pub all_day: bool,
}

// ============ Image ============
#[derive(Debug, SurrealValue)]
pub struct Image {
    pub key: String,
    pub owner: String,
    pub filename: String,
    pub content_type: String,
    pub size: i64,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct ImageResponse {
    pub id: String,
    pub filename: String,
    pub content_type: String,
    pub size: i64,
    pub url: String,
}

impl From<Image> for ImageResponse {
    fn from(i: Image) -> Self {
        Self {
            url: format!("/api/images/{}/file", i.key),
            id: i.key,
            filename: i.filename,
            content_type: i.content_type,
            size: i.size,
        }
    }
}
