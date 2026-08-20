import { useEffect, useRef, useState } from "react";
import { motion, AnimatePresence } from "framer-motion";
import { useLang } from "../i18n";
import { feedbackChat, createReview, type IntakeMessage } from "../api";
import ReactionCards from "./ReactionCards";

interface ChatMessage {
  role: "user" | "assistant";
  text: string;
}

interface ExtractedReview {
  sentiment: string;
  score: number;
  tags: string[];
  summary?: string;
}

interface Props {
  dispatchId: string;
  unitId?: string;
  onComplete?: () => void;
}

const msgVariant = {
  hidden: { opacity: 0, y: 10 },
  visible: { opacity: 1, y: 0 },
};

export default function ReviewChat({ dispatchId, unitId, onComplete }: Props) {
  const { t } = useLang();
  const [messages, setMessages] = useState<ChatMessage[]>([
    { role: "assistant", text: "Contanos como te fue con el servicio. Tu opinion nos ayuda a mejorar." },
  ]);
  const [input, setInput] = useState("");
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [processing, setProcessing] = useState(false);
  const [selectedReactions, setSelectedReactions] = useState<string[]>([]);
  const [extractedReview, setExtractedReview] = useState<ExtractedReview | null>(null);
  const [submitting, setSubmitting] = useState(false);
  const [submitted, setSubmitted] = useState(false);
  const messagesEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
  }, [messages]);

  function toggleReaction(label: string) {
    setSelectedReactions((prev) =>
      prev.includes(label) ? prev.filter((l) => l !== label) : [...prev, label]
    );
  }

  async function sendMessage(text: string) {
    if (!text.trim() || processing) return;
    setMessages((prev) => [...prev, { role: "user", text }]);
    setInput("");
    setProcessing(true);

    const msg: IntakeMessage = {
      message: text,
      location: null,
      conversation_id: conversationId,
    };

    try {
      await feedbackChat(msg, (event: unknown) => {
        const ev = event as Record<string, unknown>;
        if (ev.type === "question") {
          if (ev.conversation_id) setConversationId(ev.conversation_id as string);
          setMessages((prev) => [...prev, { role: "assistant", text: ev.text as string }]);
        } else if (ev.type === "review_complete") {
          const data = ev.data as ExtractedReview;
          setExtractedReview(data);
          setMessages((prev) => [
            ...prev,
            { role: "assistant", text: "Revisa tu opinion antes de enviarla." },
          ]);
        } else if (ev.type === "error") {
          setMessages((prev) => [
            ...prev,
            { role: "assistant", text: "Algo salio mal. Podes enviar tu opinion con las reactions de abajo." },
          ]);
        }
      });
    } catch {
      setMessages((prev) => [
        ...prev,
        { role: "assistant", text: "Hubo un problema. Podes enviar tu opinion con las reactions." },
      ]);
    } finally {
      setProcessing(false);
    }
  }

  async function handleSubmit() {
    setSubmitting(true);
    try {
      const positiveLabels = new Set(["Llego volando", "Muy copado", "Me salvo", "Todo perfecto"]);
      const negativeLabels = new Set(["No me gusto el trato"]);

      const tags = selectedReactions.length > 0 ? selectedReactions : (extractedReview?.tags ?? []);
      const hasPositive = selectedReactions.some((l) => positiveLabels.has(l));
      const hasNegative = selectedReactions.some((l) => negativeLabels.has(l));

      let sentiment = extractedReview?.sentiment ?? "neutral";
      if (selectedReactions.length > 0) {
        sentiment = hasNegative ? "negative" : hasPositive ? "positive" : "neutral";
      }

      const score = extractedReview?.score ?? (sentiment === "positive" ? 5 : sentiment === "negative" ? 2 : 3);

      await createReview({
        dispatch_id: dispatchId,
        unit_id: unitId,
        sentiment,
        score,
        tags,
        summary: extractedReview?.summary,
        conversation: messages,
      });

      setSubmitted(true);
      onComplete?.();
    } catch {
      setMessages((prev) => [...prev, { role: "assistant", text: "No se pudo guardar. Intenta de nuevo." }]);
    } finally {
      setSubmitting(false);
    }
  }

  if (submitted) {
    return (
      <motion.div
        className="review-chat"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
      >
        <p style={{ textAlign: "center", color: "var(--ok)", fontWeight: 600, fontFamily: "var(--font-mono)", fontSize: "13px", letterSpacing: "0.06em" }}>
          Opinion registrada
        </p>
      </motion.div>
    );
  }

  return (
    <div className="review-chat">
      <div className="review-chat__messages">
        <AnimatePresence initial={false}>
          {messages.map((m, i) => (
            <motion.div
              key={i}
              className={`rq-msg rq-msg--${m.role}`}
              variants={msgVariant}
              initial="hidden"
              animate="visible"
              transition={{ duration: 0.3, ease: [0.16, 1, 0.3, 1] }}
            >
              {m.text}
            </motion.div>
          ))}
        </AnimatePresence>
        {processing && (
          <motion.div
            className="rq-msg rq-msg--assistant rq-msg--thinking"
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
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

      <div className="review-chat__input">
        <input
          type="text"
          placeholder={t("fb.chatPlaceholder")}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && sendMessage(input)}
          disabled={processing}
        />
        <button
          type="button"
          onClick={() => sendMessage(input)}
          disabled={processing || !input.trim()}
        >
          {t("fb.send")}
        </button>
      </div>

      <ReactionCards selected={selectedReactions} onToggle={toggleReaction} />

      <AnimatePresence>
        {(selectedReactions.length > 0 || extractedReview) && (
          <motion.button
            type="button"
            className="review-chat__submit rq-submit"
            onClick={handleSubmit}
            disabled={submitting}
            initial={{ opacity: 0, y: 8 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0 }}
            whileTap={{ scale: 0.96 }}
          >
            {submitting ? "Enviando..." : t("fb.submit")}
          </motion.button>
        )}
      </AnimatePresence>
    </div>
  );
}
