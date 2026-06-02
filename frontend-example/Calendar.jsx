// 백엔드 달력 API를 실제로 어떻게 쓰는지 보여주는 최소 React 예시.
// (백엔드 빌드와는 무관한 참고용 파일)
import { useEffect, useState } from "react";
import { listEvents, createEvent, deleteEvent } from "./api";

export default function Calendar() {
  const [events, setEvents] = useState([]);
  const [title, setTitle] = useState("");
  const [loading, setLoading] = useState(true);

  // 마운트 시 내 이벤트를 불러온다 → 백엔드에 GET /api/events
  useEffect(() => {
    listEvents()
      .then(setEvents)
      .catch((e) => alert(e.message))
      .finally(() => setLoading(false));
  }, []);

  async function handleAdd() {
    if (!title) return;
    // 백엔드에 POST /api/events → 저장 후 새 이벤트 반환
    const created = await createEvent({
      title,
      start_time: new Date().toISOString(),
      all_day: false,
    });
    setEvents((prev) => [...prev, created]);
    setTitle("");
  }

  async function handleDelete(id) {
    await deleteEvent(id); // DELETE /api/events/{id}
    setEvents((prev) => prev.filter((e) => e.id !== id));
  }

  if (loading) return <p>불러오는 중...</p>;

  return (
    <div>
      <h2>내 일정</h2>
      <input value={title} onChange={(e) => setTitle(e.target.value)} placeholder="일정 제목" />
      <button onClick={handleAdd}>추가</button>

      <ul>
        {events.map((ev) => (
          <li key={ev.id}>
            {new Date(ev.start_time).toLocaleString()} — {ev.title}
            <button onClick={() => handleDelete(ev.id)}>삭제</button>
          </li>
        ))}
      </ul>
    </div>
  );
}
