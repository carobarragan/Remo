import { req, authHeaders } from "./client";
import type { IntakeMessage } from "./intake.api";

const BASE = import.meta.env.VITE_API_URL ?? "/api/v1";

export interface CreateReviewBody {
  dispatch_id: string;
  unit_id?: string;
  sentiment: string;
  score: number;
  tags: string[];
  summary?: string;
  conversation?: unknown;
}

export interface SuggestionResponse {
  id: string;
  category: string;
  message: string;
  votes: number;
  created_at: string;
  voted_by_me: boolean;
}

export interface ReviewStatsResponse {
  avg_score: number;
  total: number;
  positive: number;
  neutral: number;
  negative: number;
  top_tags: { tag: string; count: number }[];
}

export async function createReview(body: CreateReviewBody): Promise<void> {
  await req<void>("/reviews", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}

export async function fetchSuggestions(): Promise<SuggestionResponse[]> {
  return req<SuggestionResponse[]>("/suggestions?sort=votes&limit=50", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function createSuggestion(category: string, message: string): Promise<void> {
  await req<void>("/suggestions", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ category, message }),
  });
}

export async function voteSuggestion(id: string): Promise<void> {
  await req<void>(`/suggestions/${id}/vote`, {
    method: "POST",
    headers: { ...authHeaders() },
  });
}

export async function fetchReviewStats(days?: number): Promise<ReviewStatsResponse> {
  const q = days ? `?days=${days}` : "";
  return req<ReviewStatsResponse>(`/reviews/stats${q}`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function feedbackChat(
  msg: IntakeMessage,
  onEvent: (event: unknown) => void
): Promise<void> {
  const res = await fetch(`${BASE}/feedback-chat`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(msg),
  });
  if (!res.ok) { onEvent({ type: "error", message: "Error" }); return; }
  const reader = res.body?.getReader();
  if (!reader) { onEvent({ type: "error", message: "Error" }); return; }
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
        try { onEvent(JSON.parse(line.slice(6))); } catch { /* skip malformed */ }
      }
    }
  }
}
