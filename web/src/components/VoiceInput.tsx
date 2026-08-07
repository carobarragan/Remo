import { useState, useRef, useCallback } from "react";

interface Props {
  onResult: (text: string) => void;
  disabled?: boolean;
}

const SpeechRecognition =
  (window as any).SpeechRecognition || (window as any).webkitSpeechRecognition;

export default function VoiceInput({ onResult, disabled }: Props) {
  const [listening, setListening] = useState(false);
  const [interim, setInterim] = useState("");
  const recogRef = useRef<any>(null);

  const supported = !!SpeechRecognition;

  const toggle = useCallback(() => {
    if (!supported) return;

    if (listening && recogRef.current) {
      recogRef.current.stop();
      setListening(false);
      return;
    }

    const recognition = new SpeechRecognition();
    recognition.lang = "es-AR";
    recognition.continuous = false;
    recognition.interimResults = true;
    recogRef.current = recognition;

    recognition.onresult = (event: any) => {
      let final_text = "";
      let interim_text = "";
      for (let i = 0; i < event.results.length; i++) {
        const result = event.results[i];
        if (result.isFinal) {
          final_text += result[0].transcript;
        } else {
          interim_text += result[0].transcript;
        }
      }
      setInterim(interim_text);
      if (final_text) {
        setInterim("");
        onResult(final_text);
      }
    };

    recognition.onend = () => setListening(false);
    recognition.onerror = () => setListening(false);

    recognition.start();
    setListening(true);
  }, [listening, onResult, supported]);

  if (!supported) return null;

  return (
    <div className="voice-input">
      <button
        type="button"
        className={`voice-btn ${listening ? "voice-btn--active" : ""}`}
        onClick={toggle}
        disabled={disabled}
        aria-label={listening ? "Parar grabación" : "Hablar"}
      >
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none"
          stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/>
          <path d="M19 10v2a7 7 0 0 1-14 0v-2"/>
          <line x1="12" y1="19" x2="12" y2="23"/>
          <line x1="8" y1="23" x2="16" y2="23"/>
        </svg>
      </button>
      {listening && interim && (
        <p className="voice-interim">{interim}</p>
      )}
    </div>
  );
}
