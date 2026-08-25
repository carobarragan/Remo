import { req, authHeaders } from "./client";

export interface MessageResponse {
  id: string;
  dispatch_id: string;
  sender_id: string;
  sender_role: string;
  body?: string;
  photo_data?: { mime_type: string; data: string };
  dttm_created: number;
}

export interface OperatorProfileResponse {
  name: string;
  email: string;
  unit_plate?: string;
  unit_tow_type?: string;
}

export async function sendMessage(
  dispatchId: string,
  body?: string,
  photoData?: { mime_type: string; data: string }
): Promise<MessageResponse> {
  return req<MessageResponse>(`/dispatches/${dispatchId}/messages`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ body, photo_data: photoData }),
  });
}

export async function fetchMessages(
  dispatchId: string
): Promise<MessageResponse[]> {
  return req<MessageResponse[]>(`/dispatches/${dispatchId}/messages`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchOperatorProfile(
  dispatchId: string
): Promise<OperatorProfileResponse> {
  return req<OperatorProfileResponse>(
    `/dispatches/${dispatchId}/operator-profile`,
    {
      method: "GET",
      headers: { ...authHeaders() },
    }
  );
}
