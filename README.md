# myapp-backend (Rust + Axum + SurrealDB)

사용자 계정 / 달력 / 이미지 기능을 가진 JSON API 백엔드. 프론트엔드(React)는 이
API를 fetch로 호출하기만 하면 된다.

## 디렉토리 구조

```
myapp-backend/
├─ Cargo.toml
├─ .env.example         # 복사해서 .env 로 사용
├─ src/
│  ├─ main.rs           # 라우터 + 서버부팅 + 공유상태 + 에러 + DB연결
│  ├─ auth.rs           # 비밀번호 해시, JWT, 인증 추출기
│  ├─ models.rs         # DB 구조체 + 요청/응답 DTO
│  └─ handlers.rs       # 계정/달력/이미지 핸들러 (한 파일)
└─ frontend-example/    # 프론트가 어떻게 부르는지 참고용 (백엔드 빌드엔 무관)
```

> SurrealDB 3.0부터 DB 구조체는 serde 대신 `surrealdb-types`의 `SurrealValue`를
> 파생한다. 날짜는 타입 호환 이슈를 피해 ISO-8601 **문자열**로 저장한다.

## 1. 사전 준비

- Rust 설치: https://rustup.rs (SDK가 Rust 1.89+ 요구)
- DB는 세 가지 중 선택. `.env`의 `SURREAL_URL`로 전환한다.
  - `rocksdb://./data` — **별도 서버 불필요**, 디스크에 저장 (기본값, 추천)
  - `mem://` — 인메모리, 재시작 시 초기화 (빠른 테스트)
  - `ws://127.0.0.1:8000` — 별도 SurrealDB 서버에 접속

> 별도 서버로 쓰려면: `curl -sSf https://install.surrealdb.com | sh` 로 설치 후
> `surreal start --user root --pass root rocksdb://mydata` 실행.

## 2. 실행

```bash
cargo run                   # 개발 실행 (http://localhost:3000)
```

환경변수 없이도 기본값(임베디드 rocksdb, dev용 JWT 키)으로 바로 뜬다.
바꾸려면 실행 전에 export 하면 된다(`.env.example`에 목록 정리):

```bash
export JWT_SECRET="긴-랜덤-문자열"
export SURREAL_URL="mem://"      # 예: 인메모리로
cargo run
```

처음엔 의존성 컴파일에 시간이 좀 걸린다(rocksdb 포함). 이후엔 빠르다.

## 3. API 계약 (프론트와의 약속)

| 메서드 | 경로 | 인증 | 설명 |
|--------|------|------|------|
| POST | `/api/auth/register` | - | 회원가입 → `{token, user}` |
| POST | `/api/auth/login` | - | 로그인 → `{token, user}` |
| GET | `/api/me` | ✅ | 내 정보 |
| GET | `/api/events` | ✅ | 내 이벤트 목록 |
| POST | `/api/events` | ✅ | 이벤트 생성 |
| PATCH | `/api/events/{id}` | ✅ | 이벤트 수정 |
| DELETE | `/api/events/{id}` | ✅ | 이벤트 삭제 |
| GET | `/api/images` | ✅ | 내 이미지 메타 목록 |
| POST | `/api/images` | ✅ | 이미지 업로드(multipart, 필드명 `file`) |
| GET | `/api/images/{id}/file` | ✅ | 이미지 원본 바이트 |

인증이 필요한 요청은 헤더에 `Authorization: Bearer <token>`를 넣는다.

## 4. curl로 빠르게 테스트

```bash
# 회원가입 (토큰 받기)
curl -s -X POST localhost:3000/api/auth/register \
  -H 'Content-Type: application/json' \
  -d '{"email":"a@b.com","password":"password123","display_name":"홍길동"}'

# 위에서 받은 token을 변수에 넣고
TOKEN="여기에_토큰"

# 이벤트 생성
curl -s -X POST localhost:3000/api/events \
  -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' \
  -d '{"title":"회의","start_time":"2026-06-10T09:00:00Z","all_day":false}'

# 내 이벤트 목록
curl -s localhost:3000/api/events -H "Authorization: Bearer $TOKEN"

# 이미지 업로드
curl -s -X POST localhost:3000/api/images \
  -H "Authorization: Bearer $TOKEN" \
  -F "file=@./some.png"
```

## 5. 프론트엔드(React) 연동

개발 중엔 프론트(`localhost:5173`)와 백엔드(`localhost:3000`) 포트가 달라서
CORS 문제가 생긴다. 두 가지 해결책:

- **권장: Vite proxy** — 프론트의 `vite.config.js`에서 `/api`를 백엔드로 넘긴다.
  그러면 프론트는 그냥 `/api/...`로 호출하고 CORS 신경 안 써도 된다.

  ```js
  // vite.config.js
  export default {
    server: {
      proxy: { '/api': 'http://localhost:3000' }
    }
  }
  ```

- **대안: CORS 직접 허용** — 이 백엔드는 의존성을 줄이려고 CORS 레이어를 빼놨다.
  프록시 없이 다른 출처에서 직접 부르려면 `tower-http`를 추가하고 `main.rs`에
  `CorsLayer`를 한 줄 붙이면 된다:

  ```rust
  // Cargo.toml: tower-http = { version = "0.6", features = ["cors"] }
  use tower_http::cors::{Any, CorsLayer};
  let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);
  let app = Router::new()/* ...라우트... */.layer(cors).with_state(state);
  ```

`frontend-example/` 폴더의 `api.js`, `useEvents.jsx`를 참고. 토큰은 로그인 후
받아서 보관(예: 메모리 상태나 httpOnly 쿠키)하고 매 요청 헤더에 실어 보낸다.

## 6. 배포 (실제 사용)

```bash
cargo build --release          # target/release/myapp-backend 바이너리 생성
```

나온 바이너리 하나 + `.env` + (rocksdb면) `./data` 디렉토리만 서버에 올리면 된다.
프론트는 `npm run build`로 정적 파일을 만들어 Nginx/CDN/정적호스팅에 올리고,
`/api` 요청만 이 백엔드로 라우팅하면 끝.

### Docker 예시

```dockerfile
FROM rust:1.89 as builder
WORKDIR /app
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=builder /app/target/release/myapp-backend .
COPY .env .
EXPOSE 3000
CMD ["./myapp-backend"]
```

## 다음에 기능 추가할 때

새 기능은 보통 이 3단계로 들어간다:
1. `models.rs`에 DB 구조체(`#[derive(SurrealValue)]`) + 입출력 DTO 추가
2. `handlers.rs`에 새 핸들러 함수 추가
3. `main.rs`의 라우터에 `.route(...)` 추가

인증이 필요하면 핸들러 인자에 `user: AuthUser`만 넣으면 자동 검증된다.

> 참고: 이 코드는 surrealdb 3.1.x 기준이다. 3.0에서 타입 시스템이 바뀌었으니
> (serde → SurrealValue), 빌드 에러가 나면 해당 부분을 현재 버전 문서에 맞춰
> 조정하면 된다. `cargo build`로 먼저 한번 돌려보자.
