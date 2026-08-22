import { req, authHeaders } from "./client";

export interface VehicleResponse {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  required_tow_types: string[];
  capabilities_needed: string[];
}

export interface DispatchResponse {
  id: string;
  status: string;
  dttm_created: number;
  dttm_updated: number;
  vehicle: VehicleResponse;
  assigned_unit_id?: string;
  incident_lat?: number | null;
  incident_lon?: number | null;
  assigned_unit_plate?: string;
  assigned_operator_email?: string;
  delivery_code?: string;
  assigned_operator_name?: string;
  assigned_unit_tow_type?: string;
  photos?: any[];
  review_score?: number | null;
  review_tags?: string[];
}

export interface OfferStatusResponse {
  operator_name: string;
  unit_plate: string;
  tow_type: string;
  status: string;
  offered_at: string;
}

export interface CreateDispatchBody {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
  photos?: any[];
}

export interface CandidateResponse {
  unit_id: string;
  plate: string;
  tow_type: string;
  eta_seconds: number;
}

export interface HistoryEntry {
  id: string;
  vehicle_plate: string;
  status: string;
  incident_lat: number | null;
  incident_lon: number | null;
  created_at: string;
  completed_at: string | null;
  review_score: number | null;
  review_tags: string[];
}

export async function fetchDispatches(): Promise<DispatchResponse[]> {
  return req<DispatchResponse[]>("/dispatches", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function createDispatch(body: CreateDispatchBody): Promise<DispatchResponse> {
  return req<DispatchResponse>("/dispatches", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}

export async function fetchCandidates(dispatchId: string): Promise<CandidateResponse[]> {
  return req<CandidateResponse[]>(`/dispatches/${dispatchId}/candidates`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function transitionDispatch(
  dispatchId: string,
  to: string
): Promise<DispatchResponse> {
  return req<DispatchResponse>(`/dispatches/${dispatchId}/transitions`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ to }),
  });
}

export async function fetchDispatch(id: string): Promise<DispatchResponse> {
  return req<DispatchResponse>(`/dispatches/${id}`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchDispatchEvents(id: string): Promise<DispatchEventResponse[]> {
  return req<DispatchEventResponse[]>(`/dispatches/${id}/events`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export interface DispatchEventResponse {
  from_status: string;
  to_status: string;
  actor_role: string;
  dttm_created: number;
}

export async function fetchMyHistory(): Promise<DispatchResponse[]> {
  return req<DispatchResponse[]>("/dispatches/my-history", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchMyActive(): Promise<DispatchResponse | null> {
  return req<DispatchResponse | null>("/dispatches/my-active", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchOffersStatus(dispatchId: string): Promise<OfferStatusResponse[]> {
  return req<OfferStatusResponse[]>(`/dispatches/${dispatchId}/offers/status`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}
