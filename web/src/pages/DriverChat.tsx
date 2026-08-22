import { useState, useEffect, useRef } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import {
  intakeRequest, createDispatch,
  type IntakeEvent, type CreateDispatchBody,
} from "../api";

interface ChatMessage {
  role: "user" | "assistant";
  text: string;
  imageUrl?: string;
}

const MAX_PHOTO_DIMENSION = 1200;
const JPEG_QUALITY = 0.7;
const MAX_PHOTO_BYTES = 1_000_000;

function compressImage(file: File): Promise<{ mime_type: string; data: string; dataUrl: string }> {
  return new Promise((resolve, reject) => {
    const img = new Image();
    img.onload = () => {
      let { width, height } = img;
      if (width > MAX_PHOTO_DIMENSION || height > MAX_PHOTO_DIMENSION) {
        const ratio = Math.min(MAX_PHOTO_DIMENSION / width, MAX_PHOTO_DIMENSION / height);
        width = Math.round(width * ratio);
        height = Math.round(height * ratio);
      }
      const canvas = document.createElement("canvas");
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext("2d");
      if (!ctx) { reject(new Error("canvas")); return; }
      ctx.drawImage(img, 0, 0, width, height);
      let quality = JPEG_QUALITY;
      let dataUrl = canvas.toDataURL("image/jpeg", quality);
      while (dataUrl.length * 0.75 > MAX_PHOTO_BYTES && quality > 0.3) {
        quality -= 0.1;
        dataUrl = canvas.toDataURL("image/jpeg", quality);
      }
      resolve({ mime_type: "image/jpeg", data: dataUrl.split(",")[1], dataUrl });
    };
    img.onerror = () => reject(new Error("image"));
    img.src = URL.createObjectURL(file);
  });
}

export default function DriverChat() {
  const { t } = useLang();
  const nav = useNavigate();
  const [searchParams] = useSearchParams();
  const isFreeMode = searchParams.get("mode") === "free";
  const { vehicle, setDispatch } = useDriver();

  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [textInput, setTextInput] = useState("");
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [serviceRequest, setServiceRequest] = useState<CreateDispatchBody | null>(null);
  const [processing, setProcessing] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [gpsCoords, setGpsCoords] = useState<{ lat: number; lon: number } | null>(null);
  const [greeted, setGreeted] = useState(false);

  const messagesEndRef = useRef<HTMLDivElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const [pendingImage, setPendingImage] = useState<{ mime_type: string; data: string } | null>(null);

  useEffect(() => {
    navigator.geolocation?.getCurrentPosition(
      (pos) => {
        setGpsCoords({ lat: pos.coords.latitude, lon: pos.coords.longitude });
        if (!greeted) {
          const loc = `${pos.coords.latitude.toFixed(4)}, ${pos.coords.longitude.toFixed(4)}`;
          const veh = vehicle ? `${vehicle.vehicle_class} (${vehicle.plate})` : "tu vehiculo";
          const greeting = isFreeMode
            ? `Hola! Soy el asistente de Remo. En que te puedo ayudar?`
            : `Hola! Te ubico en ${loc}. Que le paso al ${veh}?`;
          setMessages([{ role: "assistant", text: greeting }]);
          setGreeted(true);
        }
      },
      () => {
        if (!greeted) {
          const veh = vehicle ? `${vehicle.vehicle_class} (${vehicle.plate})` : "tu vehiculo";
          const greeting = isFreeMode
            ? `Hola! Soy el asistente de Remo. En que te puedo ayudar?`
            : `Hola! Que le paso al ${veh}?`;
          setMessages([{ role: "assistant", text: greeting }]);
          setGreeted(true);
        }
      }
    );
  }, []);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  const quickReplies = [
    { key: "quickNoStart", label: t("dr.chat.quickNoStart") },
    { key: "quickFlat", label: t("dr.chat.quickFlat") },
    { key: "quickCrash", label: t("dr.chat.quickCrash") },
    { key: "quickOther", label: t("dr.chat.quickOther") },
  ];

  async function sendMessage(text: string) {
    const hasImage = !!pendingImage;
    if ((!text.trim() && !hasImage) || processing) return;

    if (text.trim()) {
      setMessages((prev) => [...prev, { role: "user", text }]);
    }
    setTextInput("");
    setProcessing(true);

    const imagePayload = pendingImage ?? undefined;
    setPendingImage(null);
    let messageText = text.trim() || (hasImage ? "Adjunto foto" : "");

    // On first message, prepend vehicle context so AI doesn't ask for plate
    if (!conversationId && vehicle) {
      messageText = `[Contexto: mi vehiculo es ${vehicle.vehicle_class}, patente ${vehicle.plate}, combustible ${vehicle.fuel}, transmision ${vehicle.transmission}] ${messageText}`;
    }

    try {
      await intakeRequest(
        { message: messageText, location: gpsCoords, conversation_id: conversationId, image: imagePayload },
        (event: IntakeEvent) => {
          switch (event.type) {
            case "question":
              setConversationId(event.conversation_id);
              setMessages((prev) => [...prev, { role: "assistant", text: event.text }]);
              break;
            case "complete":
              setServiceRequest(event.request as CreateDispatchBody);
              setMessages((prev) => [...prev, { role: "assistant", text: t("dr.chat.requestTow") + "?" }]);
              break;
            case "error":
              setMessages((prev) => [...prev, { role: "assistant", text: "Hubo un problema. Intenta de nuevo." }]);
              break;
          }
        }
      );
    } catch {
      setMessages((prev) => [...prev, { role: "assistant", text: "Error de conexion." }]);
    } finally {
      setProcessing(false);
    }
  }

  async function handleConfirm() {
    if (!serviceRequest || confirming) return;
    setConfirming(true);
    try {
      const dispatch = await createDispatch(serviceRequest);
      setDispatch(dispatch);
      nav("/request/search");
    } catch {
      setMessages((prev) => [...prev, { role: "assistant", text: "No se pudo crear el despacho." }]);
    } finally {
      setConfirming(false);
    }
  }

  function handlePhoto(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    e.target.value = "";
    compressImage(file)
      .then(({ mime_type, data, dataUrl }) => {
        setPendingImage({ mime_type, data });
        setMessages((prev) => [...prev, { role: "user", text: "", imageUrl: dataUrl }]);
        sendMessage("Adjunto foto");
      })
      .catch(() => {});
  }

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    sendMessage(textInput);
  }

  return (
    <div className="dr-page dr-chat">
      <div className="dr-chat-header">
        <div className="dr-chat-header-avatar">R</div>
        <div className="dr-chat-header-info">
          <strong>{t("dr.chat.title")}</strong>
          <small>{t("dr.chat.online")}</small>
        </div>
        <a href="tel:911" className="dr-sos" style={{ marginLeft: "auto" }}>SOS</a>
      </div>

      <div className="dr-chat-messages">
        {messages.map((m, i) => (
          <div key={i} className={`dr-chat-bubble dr-chat-bubble--${m.role}`}>
            {m.imageUrl && <img src={m.imageUrl} alt="" style={{ maxWidth: "100%", borderRadius: 8 }} />}
            {m.text}
          </div>
        ))}

        {messages.length === 1 && !processing && !isFreeMode && (
          <div className="dr-chat-quick-replies">
            {quickReplies.map((qr) => (
              <button key={qr.key} className="dr-chat-quick-btn" onClick={() => sendMessage(qr.label)}>
                {qr.label}
              </button>
            ))}
          </div>
        )}

        {processing && (
          <div className="dr-chat-bubble dr-chat-bubble--assistant dr-chat-typing">
            <span className="dr-chat-typing-dot" />
            <span className="dr-chat-typing-dot" />
            <span className="dr-chat-typing-dot" />
          </div>
        )}

        {serviceRequest && !confirming && (
          <div className="dr-chat-action-buttons">
            <button className="dr-chat-action-btn" onClick={handleConfirm}>
              {t("dr.chat.requestTow")}
            </button>
            <button
              className="dr-chat-action-btn dr-chat-action-btn--secondary"
              onClick={() => {
                setMessages((prev) => [
                  ...prev,
                  { role: "user", text: "Cuanto sale?" },
                  { role: "assistant", text: "El costo depende de la distancia al taller. Normalmente entre $15.000 y $45.000. Si tu seguro cubre remolque, no pagas nada. Pedi la grua y te confirmamos el monto exacto antes de cargar." },
                ]);
              }}
            >
              {t("dr.chat.howMuch")}
            </button>
          </div>
        )}

        <div ref={messagesEndRef} />
      </div>

      <form className="dr-chat-input-bar" onSubmit={handleSubmit}>
        <input
          type="file"
          accept="image/*"
          capture="environment"
          ref={fileRef}
          style={{ display: "none" }}
          onChange={handlePhoto}
        />
        <button type="button" onClick={() => fileRef.current?.click()} style={{ background: "none", border: "none", fontSize: "1.25rem", cursor: "pointer" }}>
          📷
        </button>
        <input
          className="dr-chat-input"
          value={textInput}
          onChange={(e) => setTextInput(e.target.value)}
          placeholder={t("dr.chat.inputPlaceholder")}
          disabled={processing}
        />
        <button type="submit" className="dr-chat-send" disabled={processing || (!textInput.trim() && !pendingImage)}>
          ↑
        </button>
      </form>
    </div>
  );
}
