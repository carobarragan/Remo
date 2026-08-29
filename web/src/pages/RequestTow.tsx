import { useState, useEffect, useRef, type FormEvent } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { MapContainer, TileLayer, Marker, useMapEvents, useMap } from "react-leaflet";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import Header from "../components/Header";
import VoiceInput from "../components/VoiceInput";
import IntakeCard from "../components/IntakeCard";
import { useLang } from "../i18n";
import {
  createDispatch, fetchDispatch, fetchCandidates, intakeRequest,
  type CandidateResponse, type DispatchResponse, type IntakeEvent,
  type CreateDispatchBody,
} from "../api";
import { getToken } from "../api/client";

import markerIcon2x from "leaflet/dist/images/marker-icon-2x.png";
import markerIcon from "leaflet/dist/images/marker-icon.png";
import markerShadow from "leaflet/dist/images/marker-shadow.png";
L.Icon.Default.mergeOptions({ iconRetinaUrl: markerIcon2x, iconUrl: markerIcon, shadowUrl: markerShadow });

type Mode = "chat" | "streaming" | "form";

interface ChatMessage {
  role: "user" | "assistant";
  text: string;
  imageUrl?: string;
}

interface Form {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
}

const CLASSES = ["car", "motorcycle", "heavy_vehicle"];
const FUELS = ["combustion", "electric", "plugin_hybrid"];
const DRIVETRAINS = ["fwd", "rwd", "awd"];
const TRANSMISSIONS = ["manual", "automatic"];

function ClickHandler({ onMove }: { onMove: (lat: number, lon: number) => void }) {
  useMapEvents({ click: (e) => onMove(e.latlng.lat, e.latlng.lng) });
  return null;
}

function FlyTo({ lat, lon }: { lat: number; lon: number }) {
  const map = useMap();
  useEffect(() => { map.flyTo([lat, lon], map.getZoom()); }, [lat, lon, map]);
  return null;
}

export default function RequestTow() {
  const { t } = useLang();
  const [mode, setMode] = useState<Mode>("chat");

  // Chat state
  const [messages, setMessages] = useState<ChatMessage[]>([
    { role: "assistant", text: "¡Hola! Soy el asistente de Remo. ¿Necesitás solicitar una grúa?" },
  ]);
  const [textInput, setTextInput] = useState("");
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [fields, setFields] = useState<Record<string, string | null>>({});
  const [serviceRequest, setServiceRequest] = useState<any>(null);
  const [processing, setProcessing] = useState(false);
  const [confirming, setConfirming] = useState(false);

  // Photo / auto-scroll
  const fileRef = useRef<HTMLInputElement>(null);
  const messagesEndRef = useRef<HTMLDivElement>(null);
  const [pendingImage, setPendingImage] = useState<{ mime_type: string; data: string } | null>(null);

  // GPS
  const [gpsCoords, setGpsCoords] = useState<{ lat: number; lon: number } | null>(null);
  const [locationConfirmed, setLocationConfirmed] = useState(false);

  // Form state (fallback)
  const [form, setForm] = useState<Form>({
    plate: "", class: "car", fuel: "combustion", drivetrain: "fwd",
    transmission: "manual", low_clearance: false,
    incident_lat: -34.6037, incident_lon: -58.3816,
  });
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<DispatchResponse | null>(null);
  const [candidates, setCandidates] = useState<CandidateResponse[]>([]);
  const [candLoading, setCandLoading] = useState(false);
  const [err, setErr] = useState("");
  const [candErr, setCandErr] = useState("");
  const [gpsLoading, setGpsLoading] = useState(false);
  const [gpsErr, setGpsErr] = useState("");
  const [needsLogin, setNeedsLogin] = useState(false);
  const [showLocPicker, setShowLocPicker] = useState(false);
  const [fetchingGps, setFetchingGps] = useState(false);

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f, [k]: v }));

  // Auto-scroll when NEW messages arrive (skip initial mount)
  const mountedRef = useRef(false);
  useEffect(() => {
    if (!mountedRef.current) { mountedRef.current = true; return; }
    messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  // Request GPS on mount
  useEffect(() => {
    if (navigator.geolocation) {
      navigator.geolocation.getCurrentPosition(
        (pos) => { setGpsCoords({ lat: pos.coords.latitude, lon: pos.coords.longitude }); setLocationConfirmed(true); },
        () => {} // silently fail
      );
    }
  }, []);

  // ── Photo handler ────────────────────────────────────────────────
  const MAX_PHOTO_DIMENSION = 1200;
  const JPEG_QUALITY = 0.7;
  const MAX_PHOTO_BYTES = 1_000_000; // 1 MB after compression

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
        if (!ctx) { reject(new Error("canvas not supported")); return; }
        ctx.drawImage(img, 0, 0, width, height);

        let quality = JPEG_QUALITY;
        let dataUrl = canvas.toDataURL("image/jpeg", quality);
        // Reduce quality until under size limit
        while (dataUrl.length * 0.75 > MAX_PHOTO_BYTES && quality > 0.3) {
          quality -= 0.1;
          dataUrl = canvas.toDataURL("image/jpeg", quality);
        }
        const base64 = dataUrl.split(",")[1];
        resolve({ mime_type: "image/jpeg", data: base64, dataUrl });
      };
      img.onerror = () => reject(new Error("No se pudo leer la imagen"));
      img.src = URL.createObjectURL(file);
    });
  }

  function handlePhoto(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    // reset so the same file can be picked again
    e.target.value = "";

    compressImage(file)
      .then(({ mime_type, data, dataUrl }) => {
        const img = { mime_type, data };
        setPendingImage(img);
        setMessages((prev) => [...prev, { role: "user", text: "", imageUrl: dataUrl }]);
        sendPhotoOnly(img);
      })
      .catch(() => {
        setMessages((prev) => [
          ...prev,
          { role: "assistant", text: "No se pudo procesar la imagen. Probá con otra foto." },
        ]);
      });
  }

  async function sendPhotoOnly(image: { mime_type: string; data: string }) {
    if (processing) return;
    setProcessing(true);
    setMode("streaming");
    setPendingImage(null);
    try {
      await intakeRequest(
        { message: "Adjunto foto", location: gpsCoords, conversation_id: conversationId, image },
        (event: IntakeEvent) => {
          switch (event.type) {
            case "field":
              setFields((prev) => ({ ...prev, [event.key]: event.value }));
              break;
            case "question":
              setConversationId(event.conversation_id);
              setMessages((prev) => [...prev, { role: "assistant", text: event.text }]);
              if (/ubica|d[oó]nde|localiz/i.test(event.text)) setShowLocPicker(true);
              break;
            case "complete":
              setServiceRequest(event.request);
              break;
            case "error":
              if (event.partial) {
                const p = event.partial as Record<string, any>;
                setForm((f) => ({
                  ...f,
                  plate: p.plate || f.plate,
                  class: p.class || f.class,
                  fuel: p.fuel || f.fuel,
                  drivetrain: p.drivetrain || f.drivetrain,
                  transmission: p.transmission || f.transmission,
                  low_clearance: p.low_clearance ?? f.low_clearance,
                }));
              }
              setMode("form");
              break;
          }
        }
      );
    } catch {
      setMessages((prev) => [
        ...prev,
        { role: "assistant", text: "Ups, hubo un problema con la foto. Intentá de nuevo." },
      ]);
    } finally {
      setProcessing(false);
    }
  }

  // ── Location picker ─────────────────────────────────────────────
  function sendGpsLocation() {
    if (fetchingGps) return;
    setFetchingGps(true);
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        const lat = pos.coords.latitude.toFixed(4);
        const lon = pos.coords.longitude.toFixed(4);
        setGpsCoords({ lat: pos.coords.latitude, lon: pos.coords.longitude });
        setLocationConfirmed(true);
        setShowLocPicker(false);
        setFetchingGps(false);
        sendMessage(`Mi ubicacion actual: ${lat}, ${lon}`);
      },
      () => {
        setFetchingGps(false);
        sendMessage("No pude obtener mi ubicacion por GPS");
      }
    );
  }

  function chooseTypeLocation() {
    setShowLocPicker(false);
    setTextInput("");
    // Focus the input - user types the address
  }

  // ── Chat functions ───────────────────────────────────────────────
  async function sendMessage(text: string) {
    const hasImage = !!pendingImage;
    if ((!text.trim() && !hasImage) || processing) return;

    if (text.trim()) {
      setMessages((prev) => [...prev, { role: "user", text }]);
    }
    setTextInput("");
    setProcessing(true);
    setMode("streaming");

    const imagePayload = pendingImage ?? undefined;
    setPendingImage(null);
    const messageText = text.trim() || (hasImage ? "Adjunto foto" : "");

    try {
      await intakeRequest(
        { message: messageText, location: gpsCoords, conversation_id: conversationId, image: imagePayload },
        (event: IntakeEvent) => {
          switch (event.type) {
            case "field":
              setFields((prev) => ({ ...prev, [event.key]: event.value }));
              break;
            case "question":
              setConversationId(event.conversation_id);
              setMessages((prev) => [...prev, { role: "assistant", text: event.text }]);
              if (/ubica|d[oó]nde|localiz/i.test(event.text)) setShowLocPicker(true);
              break;
            case "complete":
              setServiceRequest(event.request);
              break;
            case "error":
              if (event.partial) {
                const p = event.partial as Record<string, any>;
                setForm((f) => ({
                  ...f,
                  plate: p.plate || f.plate,
                  class: p.class || f.class,
                  fuel: p.fuel || f.fuel,
                  drivetrain: p.drivetrain || f.drivetrain,
                  transmission: p.transmission || f.transmission,
                  low_clearance: p.low_clearance ?? f.low_clearance,
                }));
              }
              setMode("form");
              break;
          }
        }
      );
    } catch {
      setMessages((prev) => [
        ...prev,
        { role: "assistant", text: "Ups, hubo un problema. Intentá de nuevo en unos segundos." },
      ]);
    } finally {
      setProcessing(false);
    }
  }

  async function handleConfirm() {
    if (!serviceRequest) return;
    if (!getToken()) {
      setNeedsLogin(true);
      return;
    }
    if (!locationConfirmed) {
      setErr(t("rq.needLocation"));
      return;
    }
    setNeedsLogin(false);
    setConfirming(true);
    try {
      const dispatch = await createDispatch(serviceRequest as CreateDispatchBody);
      setResult(dispatch);
      if (dispatch.status === "requested") {
        setCandLoading(true);
        try {
          setCandidates(await fetchCandidates(dispatch.id));
        } catch {
          setCandErr(t("rq.candError"));
        } finally {
          setCandLoading(false);
        }
      }
    } catch (ex) {
      setErr(ex instanceof Error ? ex.message : String(ex));
    } finally {
      setConfirming(false);
    }
  }

  // ── Polling for dispatch status updates ─────────────────────────
  const POLL_STATUSES = ["requested", "offered"];
  const ASSIGNED_STATUSES = ["assigned", "on_route", "on_site", "towing", "delivered", "entered_shop", "exited_shop"];

  useEffect(() => {
    if (!result || !POLL_STATUSES.includes(result.status)) return;
    const interval = setInterval(async () => {
      try {
        const updated = await fetchDispatch(result.id);
        setResult(updated);
      } catch { /* silently retry next tick */ }
    }, 5000);
    return () => clearInterval(interval);
  }, [result?.id, result?.status]);

  const isAssigned = result ? ASSIGNED_STATUSES.includes(result.status) : false;

  // ── Form functions (existing logic) ──────────────────────────────
  function useMyLocation() {
    if (!navigator.geolocation) { setGpsErr(t("rq.gpsError")); return; }
    setGpsLoading(true); setGpsErr("");
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        set("incident_lat", parseFloat(pos.coords.latitude.toFixed(4)));
        set("incident_lon", parseFloat(pos.coords.longitude.toFixed(4)));
        setLocationConfirmed(true);
        setGpsLoading(false);
      },
      () => { setGpsErr(t("rq.gpsError")); setGpsLoading(false); }
    );
  }

  function onMapClick(lat: number, lon: number) {
    set("incident_lat", parseFloat(lat.toFixed(4)));
    set("incident_lon", parseFloat(lon.toFixed(4)));
    setLocationConfirmed(true);
  }

  async function submitForm(e: FormEvent) {
    e.preventDefault();
    if (!locationConfirmed) { setErr(t("rq.needLocation")); return; }
    setBusy(true); setErr(""); setResult(null); setCandidates([]); setCandErr("");
    try {
      const dispatch = await createDispatch(form);
      setResult(dispatch);
      if (dispatch.status === "requested") {
        setCandLoading(true);
        try { setCandidates(await fetchCandidates(dispatch.id)); }
        catch { setCandErr(t("rq.candError")); }
        finally { setCandLoading(false); }
      }
    } catch (ex) {
      setErr(ex instanceof Error ? ex.message : String(ex));
    } finally { setBusy(false); }
  }

  // ── Render ───────────────────────────────────────────────────────
  return (
    <div className="page-request">
      <Header tag="REQUEST" />
      <main>
        <div className="rq-hero wrap">
          <div className="rq-hero-text">
            <p className="lbl">{t("rq.demoNote")}</p>
            <h1>{t("rq.title")}</h1>
            <p className="sub">{t("rq.subtitle")}</p>
          </div>
        </div>

        {/* ── Chat Mode ──────────────────────────────── */}
        {mode === "chat" && !result && (
          <div className="rq-chat">
            <div className="rq-chat-prompt">
              <div className="rq-ai-header">
                <div className="rq-ai-avatar">AI</div>
                <div className="rq-ai-meta">
                  <span className="rq-ai-name">Remo Asistente</span>
                  <span className="rq-ai-status">
                    <span className="rq-ai-status-dot" />
                    en linea
                  </span>
                </div>
              </div>

              <div className="rq-messages">
                <AnimatePresence initial={false}>
                  {messages.map((m, i) => (
                    <motion.div
                      key={i}
                      className={`rq-msg rq-msg--${m.role}`}
                      initial={{ opacity: 0, y: 12 }}
                      animate={{ opacity: 1, y: 0 }}
                      transition={{ duration: 0.35, ease: [0.16, 1, 0.3, 1] }}
                    >
                      {m.text}
                      {m.imageUrl && <img src={m.imageUrl} alt="uploaded" className="rq-msg__img" />}
                    </motion.div>
                  ))}
                </AnimatePresence>
                {processing && (
                  <motion.div
                    className="rq-msg rq-msg--thinking"
                    initial={{ opacity: 0 }}
                    animate={{ opacity: 1 }}
                  >
                    <div className="rq-typing">
                      <span className="rq-typing-dot" />
                      <span className="rq-typing-dot" />
                      <span className="rq-typing-dot" />
                    </div>
                  </motion.div>
                )}
                <div ref={messagesEndRef} />
              </div>

              <input
                ref={fileRef}
                type="file"
                accept="image/*"
                capture="environment"
                style={{ display: "none" }}
                onChange={handlePhoto}
              />

              <AnimatePresence>
                {showLocPicker && !processing && (
                  <motion.div
                    className="rq-loc-picker"
                    initial={{ opacity: 0, y: 12 }}
                    animate={{ opacity: 1, y: 0 }}
                    exit={{ opacity: 0, y: 12 }}
                    transition={{ duration: 0.25, ease: [0.16, 1, 0.3, 1] }}
                  >
                    <span className="rq-loc-picker__label">Como queres compartir tu ubicacion?</span>
                    <div className="rq-loc-picker__options">
                      <button
                        type="button"
                        className="rq-loc-picker__btn rq-loc-picker__btn--gps"
                        onClick={sendGpsLocation}
                        disabled={fetchingGps}
                      >
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                          <circle cx="12" cy="12" r="4"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>
                        </svg>
                        {fetchingGps ? "Obteniendo..." : "Ubicacion actual"}
                      </button>
                      <button
                        type="button"
                        className="rq-loc-picker__btn rq-loc-picker__btn--type"
                        onClick={chooseTypeLocation}
                      >
                        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                          <path d="M4 7h16M4 12h10M4 17h12"/>
                        </svg>
                        Escribir direccion
                      </button>
                    </div>
                  </motion.div>
                )}
              </AnimatePresence>

              <div className="rq-input-dock">
                <div className="rq-input-bar">
                  <button
                    type="button"
                    className="rq-input-icon"
                    aria-label="Adjuntar foto"
                    onClick={() => fileRef.current?.click()}
                    disabled={processing}
                  >
                    <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/>
                      <circle cx="12" cy="13" r="4"/>
                    </svg>
                  </button>
                  <input
                    type="text"
                    placeholder="Escribi tu mensaje..."
                    value={textInput}
                    onChange={(e) => setTextInput(e.target.value)}
                    onKeyDown={(e) => e.key === "Enter" && sendMessage(textInput)}
                    disabled={processing}
                  />
                  <VoiceInput onResult={sendMessage} disabled={processing} />
                  <button
                    type="button"
                    className="rq-input-send"
                    onClick={() => sendMessage(textInput)}
                    disabled={processing || !textInput.trim()}
                    aria-label="Enviar"
                  >
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                      <line x1="22" y1="2" x2="11" y2="13"/>
                      <polygon points="22 2 15 22 11 13 2 9 22 2"/>
                    </svg>
                  </button>
                </div>
                <button
                  type="button"
                  className="rq-link-form"
                  onClick={() => setMode("form")}
                >
                  formulario manual
                </button>
              </div>
            </div>
          </div>
        )}

        {/* ── Streaming Mode ─────────────────────────── */}
        {mode === "streaming" && !result && (
          <div className="rq-streaming">
            <div className="rq-ai-header">
              <div className="rq-ai-avatar">AI</div>
              <div className="rq-ai-meta">
                <span className="rq-ai-name">Remo Asistente</span>
                <span className="rq-ai-status">
                  <span className="rq-ai-status-dot" />
                  {processing ? "procesando" : "en linea"}
                </span>
              </div>
            </div>

            <div className="rq-messages">
              <AnimatePresence initial={false}>
                {messages.map((m, i) => (
                  <motion.div
                    key={i}
                    className={`rq-msg rq-msg--${m.role}`}
                    initial={{ opacity: 0, y: 12 }}
                    animate={{ opacity: 1, y: 0 }}
                    transition={{ duration: 0.35, ease: [0.16, 1, 0.3, 1] }}
                  >
                    {m.text}
                    {m.imageUrl && <img src={m.imageUrl} alt="uploaded" className="rq-msg__img" />}
                  </motion.div>
                ))}
              </AnimatePresence>
              {processing && (
                <motion.div
                  className="rq-msg rq-msg--thinking"
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                >
                  <div className="rq-typing">
                    <span className="rq-typing-dot" />
                    <span className="rq-typing-dot" />
                    <span className="rq-typing-dot" />
                  </div>
                </motion.div>
              )}
              <div ref={messagesEndRef} />
            </div>

            <IntakeCard
              fields={fields}
              request={serviceRequest}
              onConfirm={handleConfirm}
              confirming={confirming}
            />

            {needsLogin && (
              <motion.div
                className="rq-login-prompt"
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
              >
                <p>Para confirmar el despacho necesitas iniciar sesion.</p>
                <a href="/login?redirect=/request" className="rq-login-link">Iniciar sesion</a>
              </motion.div>
            )}

            {!processing && !serviceRequest && conversationId && (
              <>
                <AnimatePresence>
                  {showLocPicker && (
                    <motion.div
                      className="rq-loc-picker"
                      initial={{ opacity: 0, y: 12 }}
                      animate={{ opacity: 1, y: 0 }}
                      exit={{ opacity: 0, y: 12 }}
                      transition={{ duration: 0.25, ease: [0.16, 1, 0.3, 1] }}
                    >
                      <span className="rq-loc-picker__label">Como queres compartir tu ubicacion?</span>
                      <div className="rq-loc-picker__options">
                        <button
                          type="button"
                          className="rq-loc-picker__btn rq-loc-picker__btn--gps"
                          onClick={sendGpsLocation}
                          disabled={fetchingGps}
                        >
                          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                            <circle cx="12" cy="12" r="4"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>
                          </svg>
                          {fetchingGps ? "Obteniendo..." : "Ubicacion actual"}
                        </button>
                        <button
                          type="button"
                          className="rq-loc-picker__btn rq-loc-picker__btn--type"
                          onClick={chooseTypeLocation}
                        >
                          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                            <path d="M4 7h16M4 12h10M4 17h12"/>
                          </svg>
                          Escribir direccion
                        </button>
                      </div>
                    </motion.div>
                  )}
                </AnimatePresence>
                <div className="rq-input-dock">
                  <div className="rq-chat-text rq-chat-reply">
                    <input
                      type="text"
                      placeholder={showLocPicker ? "Escribi la direccion..." : "Responde aca..."}
                      value={textInput}
                      onChange={(e) => setTextInput(e.target.value)}
                      onKeyDown={(e) => e.key === "Enter" && sendMessage(textInput)}
                    />
                    <button type="button" onClick={() => sendMessage(textInput)} disabled={!textInput.trim()}>
                      Enviar
                    </button>
                  </div>
                </div>
              </>
            )}

            {err && <p className="msg error">{err}</p>}
          </div>
        )}

        {/* ── Form Mode (fallback) ───────────────────── */}
        {mode === "form" && !result && (
          <div className="rq-body wrap">
            <button type="button" className="rq-link-form" onClick={() => setMode("chat")}>
              ← Volver al asistente
            </button>

            <form className="rq-form" onSubmit={submitForm}>
              <div className="rq-section" style={{ "--i": 0 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">01</span>
                  <span className="rq-sec-nm lbl">{t("rq.plate")}</span>
                </div>
                <div className="rq-field-full">
                  <input value={form.plate} onChange={(e) => set("plate", e.target.value)} placeholder="AA 000 BB" />
                </div>
              </div>

              <div className="rq-section" style={{ "--i": 1 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">02</span>
                  <span className="rq-sec-nm lbl">{t("rq.class")}</span>
                </div>
                <div className="rq-grid4">
                  <div className="rq-field">
                    <label className="lbl">{t("rq.class")}</label>
                    <select value={form.class} onChange={(e) => set("class", e.target.value)}>
                      {CLASSES.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.fuel")}</label>
                    <select value={form.fuel} onChange={(e) => set("fuel", e.target.value)}>
                      {FUELS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.drivetrain")}</label>
                    <select value={form.drivetrain} onChange={(e) => set("drivetrain", e.target.value)}>
                      {DRIVETRAINS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.transmission")}</label>
                    <select value={form.transmission} onChange={(e) => set("transmission", e.target.value)}>
                      {TRANSMISSIONS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                </div>
                <label className="rq-check">
                  <input type="checkbox" checked={form.low_clearance} onChange={(e) => set("low_clearance", e.target.checked)} />
                  {t("rq.low")}
                </label>
              </div>

              <div className="rq-section rq-section-loc" style={{ "--i": 2 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">03</span>
                  <span className="rq-sec-nm lbl">{t("rq.loc")}</span>
                </div>
                <div className="rq-loc-bar">
                  <button type="button" className="rq-gps-btn" onClick={useMyLocation} disabled={gpsLoading}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <circle cx="12" cy="12" r="4"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>
                    </svg>
                    {gpsLoading ? t("rq.gpsLoading") : t("rq.gps")}
                  </button>
                  <span className="rq-coords m">
                    {form.incident_lat.toFixed(4)}, {form.incident_lon.toFixed(4)}
                  </span>
                </div>
                {gpsErr && <p className="msg error">{gpsErr}</p>}
                <p className="rq-map-hint">{t("rq.mapHint")}</p>
              </div>

              <button type="submit" className="rq-submit" disabled={busy}>
                {busy ? <span className="rq-spinner" /> : (
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M5 12h14M12 5l7 7-7 7"/>
                  </svg>
                )}
                {busy ? t("rq.sending") : t("rq.submit")}
              </button>
            </form>

            <div className="rq-map-col">
              <div className="rq-map-wrap">
                <div className="rq-map-head">
                  <span className="lbl">{t("rq.loc")}</span>
                  <span className="rq-map-live">
                    <span className="rq-dot-pulse" />
                    <span className="lbl">GPS</span>
                  </span>
                </div>
                <div className="rq-map">
                  <MapContainer center={[form.incident_lat, form.incident_lon]} zoom={14} scrollWheelZoom={true} style={{ height: "100%", width: "100%" }}>
                    <TileLayer
                      attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OSM</a>'
                      url="https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png"
                    />
                    <Marker position={[form.incident_lat, form.incident_lon]} />
                    <ClickHandler onMove={onMapClick} />
                    <FlyTo lat={form.incident_lat} lon={form.incident_lon} />
                  </MapContainer>
                </div>
              </div>
            </div>
          </div>
        )}

        {err && mode !== "form" && <div className="wrap"><p className="msg error">{err}</p></div>}

        {/* ── Results (shared by all modes) ──────────── */}
        {result && (
          <div className="rq-results wrap">
            <div className={`rq-result-card rq-anim-up ${isAssigned ? "rq-result-card--assigned" : ""}`}>
              <div className="rq-result-head">
                <div>
                  <span className={`rq-result-badge ${isAssigned ? "rq-result-badge--ok" : ""}`}>{result.status}</span>
                  <h2>{isAssigned ? t("rq.onTheWay") : t("rq.searching")}</h2>
                </div>
                <span className="rq-result-id m">{result.id.slice(0, 8)}</span>
              </div>
              <div className="rq-result-body">
                {!isAssigned && (
                  <div className="rq-searching">
                    <span className="rq-spinner" />
                    <p className="sub">{t("rq.searchingSub")}</p>
                  </div>
                )}
                {isAssigned && (
                  <>
                    <div className="rq-confirmation">
                      <div className="rq-confirmation-icon">
                        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="var(--c-accent)" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                          <path d="M20 6L9 17l-5-5"/>
                        </svg>
                      </div>
                      <p className="rq-thank-you">{t("rq.thankYou")}</p>
                      <p className="sub">{t("rq.onTheWaySub")}</p>
                    </div>
                    {result.assigned_unit_plate && (
                      <div className="rq-result-row">
                        <span className="rq-rk">{t("rq.unitPlate")}</span>
                        <span className="rq-chip">{result.assigned_unit_plate}</span>
                      </div>
                    )}
                    {result.assigned_operator_email && (
                      <div className="rq-result-row">
                        <span className="rq-rk">{t("rq.operator")}</span>
                        <span className="m">{result.assigned_operator_email}</span>
                      </div>
                    )}
                  </>
                )}
                <div className="rq-result-row">
                  <span className="rq-rk">{t("rq.reqTow")}</span>
                  <span className="rq-chips">
                    {result.vehicle.required_tow_types.map((x) => <span className="rq-chip" key={x}>{x}</span>)}
                  </span>
                </div>
              </div>
            </div>

            {!isAssigned && (
              <div className="rq-cand-card rq-anim-up" style={{ "--delay": "0.12s" } as React.CSSProperties}>
                <div className="rq-cand-head">
                  <h2>{t("rq.candTitle")}</h2>
                  {!candLoading && candidates.length > 0 && (
                    <span className="rq-cand-count m">{candidates.length}</span>
                  )}
                </div>
                {candLoading && (
                  <div className="rq-cand-loading">
                    <span className="rq-spinner" />
                    <span>{t("rq.candLoading")}</span>
                  </div>
                )}
                {!candLoading && candErr && <p className="msg error">{candErr}</p>}
                {!candLoading && !candErr && candidates.length === 0 && <p className="rq-cand-empty">{t("rq.candNone")}</p>}
                {!candLoading && candidates.length > 0 && (
                  <div className="rq-cand-list">
                    {candidates.map((c, i) => (
                      <div key={c.unit_id} className={`rq-cand-row ${i === 0 ? "rq-cand-best" : ""}`} style={{ "--j": i } as React.CSSProperties}>
                        <span className="rq-cand-rank m">{String(i + 1).padStart(2, "0")}</span>
                        <div className="rq-cand-info">
                          <span className="rq-cand-plate m">{c.plate}</span>
                          <span className="rq-chip">{c.tow_type}</span>
                        </div>
                        <span className="rq-cand-eta m">
                          {c.eta_seconds >= 60 ? `${Math.round(c.eta_seconds / 60)} ${t("rq.candMin")}` : `${c.eta_seconds} ${t("rq.candSec")}`}
                        </span>
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </div>
        )}
      </main>
    </div>
  );
}
