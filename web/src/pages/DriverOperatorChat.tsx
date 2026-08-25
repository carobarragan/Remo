import { useState, useEffect, useRef } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { useDriver } from "../contexts/DriverContext";
import { fetchMessages, sendMessage, fetchOperatorProfile } from "../api";
import type { MessageResponse, OperatorProfileResponse } from "../api";

export default function DriverOperatorChat() {
  const nav = useNavigate();
  const { id } = useParams<{ id: string }>();
  const { dispatch } = useDriver();
  const [messages, setMessages] = useState<MessageResponse[]>([]);
  const [operator, setOperator] = useState<OperatorProfileResponse | null>(null);
  const [text, setText] = useState("");
  const [sending, setSending] = useState(false);
  const bottomRef = useRef<HTMLDivElement>(null);

  const operatorName = operator?.name ?? dispatch?.assigned_operator_name ?? "Operador";
  const unitPlate = operator?.unit_plate ?? dispatch?.assigned_unit_plate ?? "";
  const towType = operator?.unit_tow_type ?? dispatch?.assigned_unit_tow_type ?? "";

  useEffect(() => {
    if (!id) return;
    fetchMessages(id).then(setMessages).catch(() => {});
    fetchOperatorProfile(id).then(setOperator).catch(() => {});
    const poll = setInterval(() => {
      fetchMessages(id).then(setMessages).catch(() => {});
    }, 3000);
    return () => clearInterval(poll);
  }, [id]);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  const handleSend = async (body: string) => {
    if (!id || !body.trim()) return;
    setSending(true);
    try {
      const msg = await sendMessage(id, body.trim());
      setMessages((prev) => [...prev, msg]);
      setText("");
    } catch { /* toast */ }
    setSending(false);
  };

  const quickReplies = ["Ya te veo", "Voy a estar afuera del auto"];

  const formatTime = (ts: number) => {
    const d = new Date(ts);
    return `${d.getHours().toString().padStart(2, "0")}:${d.getMinutes().toString().padStart(2, "0")}`;
  };

  return (
    <div className="dr-page dr-opchat">
      {/* Header */}
      <div className="dr-opchat-header">
        <button className="dr-opchat-back" onClick={() => nav(`/tracking/${id}`)}>
          {"<"}
        </button>
        <div className="dr-opchat-header-info">
          <strong
            className="dr-opchat-header-name"
            onClick={() => nav(`/tracking/${id}/operator`)}
          >
            {operatorName}
          </strong>
          <span className="dr-opchat-header-meta">
            <span className="dr-status-dot dr-status-dot--green" />
            {towType.toUpperCase()} {unitPlate ? `· ${unitPlate}` : ""}
          </span>
        </div>
        <a href="tel:+54911" className="dr-opchat-call">
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M22 16.92v3a2 2 0 01-2.18 2 19.79 19.79 0 01-8.63-3.07 19.5 19.5 0 01-6-6 19.79 19.79 0 01-3.07-8.67A2 2 0 014.11 2h3a2 2 0 012 1.72c.127.96.361 1.903.7 2.81a2 2 0 01-.45 2.11L8.09 9.91a16 16 0 006 6l1.27-1.27a2 2 0 012.11-.45c.907.339 1.85.573 2.81.7A2 2 0 0122 16.92z"/></svg>
        </a>
      </div>

      {/* Messages */}
      <div className="dr-opchat-messages">
        {messages.length > 0 && (
          <div className="dr-opchat-date">HOY {formatTime(messages[0].dttm_created)}</div>
        )}

        {messages.map((m) => (
          <div
            key={m.id}
            className={`dr-opchat-bubble dr-opchat-bubble--${m.sender_role === "tow_operator" ? "operator" : "driver"}`}
          >
            {m.photo_data ? (
              <div className="dr-opchat-photo-placeholder">
                <div className="dr-opchat-photo-hatching" />
                <span className="dr-opchat-photo-label">FOTO</span>
              </div>
            ) : (
              m.body
            )}
          </div>
        ))}

        {/* System disclaimer */}
        <div className="dr-opchat-system">
          Remo lee este chat para avisarle al despacho si algo cambia.
        </div>
        <div ref={bottomRef} />
      </div>

      {/* Quick replies */}
      <div className="dr-opchat-quick">
        {quickReplies.map((qr) => (
          <button key={qr} className="dr-opchat-quick-btn" onClick={() => handleSend(qr)}>
            {qr}
          </button>
        ))}
      </div>

      {/* Input bar */}
      <form
        className="dr-opchat-input-bar"
        onSubmit={(e) => {
          e.preventDefault();
          handleSend(text);
        }}
      >
        <input
          className="dr-opchat-input"
          placeholder="Mensaje..."
          value={text}
          onChange={(e) => setText(e.target.value)}
          disabled={sending}
        />
        <button type="button" className="dr-opchat-camera">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M23 19a2 2 0 01-2 2H3a2 2 0 01-2-2V8a2 2 0 012-2h4l2-3h6l2 3h4a2 2 0 012 2z"/><circle cx="12" cy="13" r="4"/></svg>
        </button>
        <button type="submit" className="dr-opchat-send" disabled={sending}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><path d="M3.478 2.405a.75.75 0 00-.926.94l2.432 7.905H13.5a.75.75 0 010 1.5H4.984l-2.432 7.905a.75.75 0 00.926.94l18.04-8.25a.75.75 0 000-1.39L3.478 2.405z"/></svg>
        </button>
      </form>
    </div>
  );
}
