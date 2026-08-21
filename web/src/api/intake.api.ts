import { authHeaders } from "./client";

const BASE = import.meta.env.VITE_API_URL ?? "/api/v1";

export interface IntakeMessage {
  message: string;
  location: { lat: number; lon: number } | null;
  conversation_id: string | null;
  image?: { mime_type: string; data: string };
}

export interface IntakeFieldEvent {
  type: "field";
  key: string;
  value: string;
}

export interface IntakeQuestionEvent {
  type: "question";
  text: string;
  conversation_id: string;
}

export interface IntakeCompleteEvent {
  type: "complete";
  request: {
    plate: string;
    class: string;
    fuel: string;
    drivetrain: string;
    transmission: string;
    low_clearance: boolean;
    incident_lat: number;
    incident_lon: number;
    summary?: string;
  };
}

export interface IntakeErrorEvent {
  type: "error";
  fallback: boolean;
  partial?: Record<string, unknown>;
}

export type IntakeEvent =
  | { type: "thinking"; text: string }
  | IntakeFieldEvent
  | IntakeQuestionEvent
  | IntakeCompleteEvent
  | IntakeErrorEvent;

const INTAKE_TIMEOUT_MS = 30_000;

export async function intakeRequest(
  msg: IntakeMessage,
  onEvent: (event: IntakeEvent) => void
): Promise<void> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), INTAKE_TIMEOUT_MS);

  let res: Response;
  try {
    res = await fetch(`${BASE}/intake`, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        ...authHeaders(),
      },
      body: JSON.stringify(msg),
      signal: controller.signal,
    });
  } catch {
    clearTimeout(timer);
    onEvent({ type: "error", fallback: true });
    return;
  }

  if (!res.ok) {
    clearTimeout(timer);
    onEvent({ type: "error", fallback: true });
    return;
  }

  clearTimeout(timer);

  const reader = res.body?.getReader();
  if (!reader) {
    onEvent({ type: "error", fallback: true });
    return;
  }

  const decoder = new TextDecoder();
  let buffer = "";

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;

    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() || "";

    for (const line of lines) {
      if (line.startsWith("data: ")) {
        try {
          const event: IntakeEvent = JSON.parse(line.slice(6));
          onEvent(event);
        } catch {
          // skip malformed events
        }
      }
    }
  }
}
