// 프론트엔드가 백엔드 API를 부르는 얇은 클라이언트.
// 백엔드만 만드는 입장에서 "프론트가 이렇게 부른다"는 계약을 보여주는 참고용.

// Vite proxy를 쓰면 BASE는 ''(상대경로)로 충분하다.
const BASE = "";

// 로그인 후 받은 토큰을 보관. 실제로는 React 상태나 안전한 저장소에 둔다.
let token = null;
export function setToken(t) {
  token = t;
}

// 모든 요청에 토큰 헤더를 붙이고, 에러를 통일해서 던지는 공통 래퍼.
async function request(path, { method = "GET", body, isForm = false } = {}) {
  const headers = {};
  if (token) headers["Authorization"] = `Bearer ${token}`;

  let payload = body;
  if (body && !isForm) {
    headers["Content-Type"] = "application/json";
    payload = JSON.stringify(body);
  }

  const res = await fetch(`${BASE}${path}`, { method, headers, body: payload });
  if (!res.ok) {
    const err = await res.json().catch(() => ({ error: res.statusText }));
    throw new Error(err.error || "요청 실패");
  }
  // 파일 같은 비-JSON 응답은 호출부에서 직접 처리
  return res;
}

// ---- 인증 ----
export async function register(email, password, displayName) {
  const res = await request("/api/auth/register", {
    method: "POST",
    body: { email, password, display_name: displayName },
  });
  const data = await res.json();
  setToken(data.token);
  return data.user;
}

export async function login(email, password) {
  const res = await request("/api/auth/login", {
    method: "POST",
    body: { email, password },
  });
  const data = await res.json();
  setToken(data.token);
  return data.user;
}

export async function me() {
  return (await request("/api/me")).json();
}

// ---- 달력 ----
export async function listEvents() {
  return (await request("/api/events")).json();
}

export async function createEvent(event) {
  // event 예: { title, start_time: "2026-06-10T09:00:00Z", all_day: false }
  return (await request("/api/events", { method: "POST", body: event })).json();
}

export async function updateEvent(id, event) {
  return (await request(`/api/events/${id}`, { method: "PATCH", body: event })).json();
}

export async function deleteEvent(id) {
  return (await request(`/api/events/${id}`, { method: "DELETE" })).json();
}

// ---- 이미지 ----
export async function uploadImage(file) {
  const form = new FormData();
  form.append("file", file); // 필드명 "file" 은 백엔드와 약속된 이름
  return (await request("/api/images", { method: "POST", body: form, isForm: true })).json();
}

export async function listImages() {
  return (await request("/api/images")).json();
}

// 이미지 원본은 인증이 필요하므로 <img src="/api/images/..."> 로 직접 못 박는다.
// 대신 fetch로 받아 blob URL을 만들어 보여준다.
export async function fetchImageObjectUrl(imageUrl) {
  const res = await request(imageUrl); // 예: "/api/images/<id>/file"
  const blob = await res.blob();
  return URL.createObjectURL(blob);
}
