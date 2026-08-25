import { useRef } from "react";

interface PhotoSlot {
  label: string;
  key: string;
}

interface PhotoGridProps {
  slots: PhotoSlot[];
  photos: Record<string, string>;
  onCapture: (key: string, dataUrl: string) => void;
  count: number;
  total: number;
}

export default function PhotoGrid({ slots, photos, onCapture, count, total }: PhotoGridProps) {
  return (
    <div className="to-photo-section">
      <div className="to-photo-header">
        <span className="to-section-label">FOTOS OBLIGATORIAS</span>
        <span className="to-photo-counter">{count} DE {total}</span>
      </div>
      <div className="to-photo-grid">
        {slots.map((slot) => (
          <PhotoSlotCell
            key={slot.key}
            slot={slot}
            photo={photos[slot.key]}
            onCapture={(dataUrl) => onCapture(slot.key, dataUrl)}
          />
        ))}
      </div>
    </div>
  );
}

function PhotoSlotCell({ slot, photo, onCapture }: { slot: PhotoSlot; photo?: string; onCapture: (dataUrl: string) => void }) {
  const inputRef = useRef<HTMLInputElement>(null);

  function handleFile(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const canvas = document.createElement("canvas");
        const max = 1024;
        let w = img.width, h = img.height;
        if (w > max || h > max) {
          const ratio = Math.min(max / w, max / h);
          w = Math.round(w * ratio);
          h = Math.round(h * ratio);
        }
        canvas.width = w; canvas.height = h;
        canvas.getContext("2d")!.drawImage(img, 0, 0, w, h);
        onCapture(canvas.toDataURL("image/jpeg", 0.7));
      };
      img.src = reader.result as string;
    };
    reader.readAsDataURL(file);
  }

  return (
    <button className={`to-photo-slot${photo ? " to-photo-slot--filled" : ""}`} onClick={() => inputRef.current?.click()}>
      {photo ? (
        <img src={photo} alt={slot.label} className="to-photo-slot-img" />
      ) : (
        <div className="to-photo-slot-empty">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5"><rect x="3" y="5" width="18" height="14" /><circle cx="12" cy="12" r="3" /><path d="M7 5V3h10v2" /></svg>
        </div>
      )}
      <span className="to-photo-slot-label">{slot.label}</span>
      <input ref={inputRef} type="file" accept="image/*" capture="environment" style={{ display: "none" }} onChange={handleFile} />
    </button>
  );
}
