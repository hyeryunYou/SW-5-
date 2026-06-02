// 세 기능(계정 / 달력 / 이미지)의 핸들러를 한 파일에 모았다.
use axum::extract::{Multipart, Path, State};
use axum::http::header;
use axum::response::IntoResponse;
use axum::Json;
use serde::Serialize;
use uuid::Uuid;

use crate::auth::{create_token, hash_password, verify_password, AuthUser};
use crate::models::*;
use crate::{now_unix, AppError, AppResult, AppState};

#[derive(Serialize)]
pub struct Deleted {
    pub deleted: bool,
}

// ==================== 계정 ====================

/// POST /api/auth/register
pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterReq>,
) -> AppResult<Json<AuthResponse>> {
    if req.password.len() < 8 {
        return Err(AppError::BadRequest("비밀번호는 8자 이상이어야 합니다".into()));
    }

    let mut existing = state
        .db
        .query("SELECT * FROM user WHERE email = $email")
        .bind(("email", req.email.clone()))
        .await?;
    let found: Option<User> = existing.take(0)?;
    if found.is_some() {
        return Err(AppError::EmailTaken);
    }

    let key = Uuid::new_v4().to_string();
    let user = User {
        key: key.clone(),
        email: req.email,
        password_hash: hash_password(&req.password)?,
        display_name: req.display_name,
        created_at: now_unix(),
    };

    let created: Option<User> = state.db.create(("user", key.clone())).content(user).await?;
    let user = created.ok_or_else(|| AppError::Internal("user 생성 실패".into()))?;

    let token = create_token(&key)?;
    Ok(Json(AuthResponse { token, user: user.into() }))
}

/// POST /api/auth/login
pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> AppResult<Json<AuthResponse>> {
    let mut res = state
        .db
        .query("SELECT * FROM user WHERE email = $email")
        .bind(("email", req.email))
        .await?;
    let user: Option<User> = res.take(0)?;
    let user = user.ok_or(AppError::Unauthorized)?;

    if !verify_password(&req.password, &user.password_hash) {
        return Err(AppError::Unauthorized);
    }

    let token = create_token(&user.key)?;
    Ok(Json(AuthResponse { token, user: user.into() }))
}

/// GET /api/me
pub async fn me(State(state): State<AppState>, user: AuthUser) -> AppResult<Json<UserResponse>> {
    let found: Option<User> = state.db.select(("user", user.user_key.as_str())).await?;
    let found = found.ok_or(AppError::NotFound)?;
    Ok(Json(found.into()))
}

// ==================== 달력 ====================

/// GET /api/events
pub async fn list_events(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<Event>>> {
    let mut res = state
        .db
        .query("SELECT * FROM event WHERE owner = $owner ORDER BY start_time ASC")
        .bind(("owner", user.user_key))
        .await?;
    let events: Vec<Event> = res.take(0)?;
    Ok(Json(events))
}

/// POST /api/events
pub async fn create_event(
    State(state): State<AppState>,
    user: AuthUser,
    Json(input): Json<EventInput>,
) -> AppResult<Json<Event>> {
    let key = Uuid::new_v4().to_string();
    let event = Event {
        key: key.clone(),
        owner: user.user_key,
        title: input.title,
        description: input.description,
        start_time: input.start_time,
        end_time: input.end_time,
        all_day: input.all_day,
        created_at: now_unix(),
    };
    let created: Option<Event> = state.db.create(("event", key)).content(event).await?;
    Ok(Json(created.ok_or_else(|| AppError::Internal("event 생성 실패".into()))?))
}

/// PATCH /api/events/{id}  — 소유자만
pub async fn update_event(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
    Json(input): Json<EventInput>,
) -> AppResult<Json<Event>> {
    let existing: Option<Event> = state.db.select(("event", id.as_str())).await?;
    let existing = existing.ok_or(AppError::NotFound)?;
    if existing.owner != user.user_key {
        return Err(AppError::Forbidden);
    }

    let patch = Event {
        key: existing.key,
        owner: existing.owner,
        title: input.title,
        description: input.description,
        start_time: input.start_time,
        end_time: input.end_time,
        all_day: input.all_day,
        created_at: existing.created_at,
    };
    let updated: Option<Event> = state.db.update(("event", id.as_str())).content(patch).await?;
    Ok(Json(updated.ok_or(AppError::NotFound)?))
}

/// DELETE /api/events/{id}  — 소유자만
pub async fn delete_event(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<Json<Deleted>> {
    let existing: Option<Event> = state.db.select(("event", id.as_str())).await?;
    let existing = existing.ok_or(AppError::NotFound)?;
    if existing.owner != user.user_key {
        return Err(AppError::Forbidden);
    }
    let _: Option<Event> = state.db.delete(("event", id.as_str())).await?;
    Ok(Json(Deleted { deleted: true }))
}

// ==================== 이미지 ====================

/// POST /api/images  (multipart, 필드명 "file")
pub async fn upload_image(
    State(state): State<AppState>,
    user: AuthUser,
    mut multipart: Multipart,
) -> AppResult<Json<ImageResponse>> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("multipart 오류: {e}")))?
    {
        let filename = field.file_name().map(|s| s.to_string()).unwrap_or_else(|| "unnamed".into());
        let content_type =
            field.content_type().map(|s| s.to_string()).unwrap_or_else(|| "application/octet-stream".into());

        if !content_type.starts_with("image/") {
            return Err(AppError::BadRequest("이미지 파일만 업로드할 수 있습니다".into()));
        }

        let data = field
            .bytes()
            .await
            .map_err(|e| AppError::BadRequest(format!("파일 읽기 실패: {e}")))?;

        let key = Uuid::new_v4().to_string();
        let path = format!("{}/{}", state.upload_dir, key);
        tokio::fs::write(&path, &data)
            .await
            .map_err(|e| AppError::Internal(format!("저장 실패: {e}")))?;

        let image = Image {
            key: key.clone(),
            owner: user.user_key.clone(),
            filename,
            content_type,
            size: data.len() as i64,
            created_at: now_unix(),
        };
        let created: Option<Image> = state.db.create(("image", key)).content(image).await?;
        let image = created.ok_or_else(|| AppError::Internal("image 메타 생성 실패".into()))?;
        return Ok(Json(image.into()));
    }
    Err(AppError::BadRequest("file 필드가 없습니다".into()))
}

/// GET /api/images
pub async fn list_images(
    State(state): State<AppState>,
    user: AuthUser,
) -> AppResult<Json<Vec<ImageResponse>>> {
    let mut res = state
        .db
        .query("SELECT * FROM image WHERE owner = $owner ORDER BY created_at DESC")
        .bind(("owner", user.user_key))
        .await?;
    let images: Vec<Image> = res.take(0)?;
    Ok(Json(images.into_iter().map(Into::into).collect()))
}

/// GET /api/images/{id}/file  — 원본 바이트
pub async fn get_image_file(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<String>,
) -> AppResult<impl IntoResponse> {
    let image: Option<Image> = state.db.select(("image", id.as_str())).await?;
    let image = image.ok_or(AppError::NotFound)?;
    if image.owner != user.user_key {
        return Err(AppError::Forbidden);
    }
    let path = format!("{}/{}", state.upload_dir, id);
    let bytes = tokio::fs::read(&path).await.map_err(|_| AppError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, image.content_type)], bytes))
}
