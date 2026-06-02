// 이미지 업로드 + 인증된 이미지 보기 예시.
import { useEffect, useState } from "react";
import { listImages, uploadImage, fetchImageObjectUrl } from "./api";

export default function Gallery() {
  const [images, setImages] = useState([]);
  const [urls, setUrls] = useState({}); // id -> blob URL

  useEffect(() => {
    listImages().then(setImages).catch((e) => alert(e.message));
  }, []);

  // 이미지 원본은 토큰이 필요하므로 fetch로 받아 blob URL을 만들어 표시
  useEffect(() => {
    images.forEach(async (img) => {
      if (!urls[img.id]) {
        const url = await fetchImageObjectUrl(img.url);
        setUrls((prev) => ({ ...prev, [img.id]: url }));
      }
    });
  }, [images]);

  async function handleUpload(e) {
    const file = e.target.files?.[0];
    if (!file) return;
    const meta = await uploadImage(file); // POST /api/images (multipart)
    setImages((prev) => [meta, ...prev]);
  }

  return (
    <div>
      <h2>내 이미지</h2>
      <input type="file" accept="image/*" onChange={handleUpload} />

      <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
        {images.map((img) => (
          <figure key={img.id}>
            {urls[img.id] ? (
              <img src={urls[img.id]} alt={img.filename} width={160} />
            ) : (
              <span>로딩...</span>
            )}
            <figcaption>{img.filename}</figcaption>
          </figure>
        ))}
      </div>
    </div>
  );
}
