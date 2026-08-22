import { req, authHeaders } from "./client";

export interface PendingOffer {
  offer_id: string;
  dispatch_id: string;
  offered_at: string;
  expires_at: string;
  incident_lat: number | null;
  incident_lon: number | null;
  vehicle_plate: string;
}

export interface OfferRespondResult {
  offer_id: string;
  outcome: string;
  dispatch_id: string;
}

export interface OfferHistoryEntry {
  offer_id: string;
  unit_id: string;
  outcome: string;
  offered_at: string;
  responded_at: string | null;
}

export async function fetchPendingOffers(): Promise<PendingOffer[]> {
  return req<PendingOffer[]>("/offers/pending", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchDispatchOffers(dispatchId: string): Promise<OfferHistoryEntry[]> {
  return req<OfferHistoryEntry[]>(`/dispatches/${dispatchId}/offers`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function respondToOffer(
  offerId: string,
  action: "accept" | "reject"
): Promise<OfferRespondResult> {
  return req<OfferRespondResult>(`/offers/${offerId}/respond`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ action }),
  });
}

export async function setAvailability(unitId: string, available: boolean): Promise<void> {
  await req<void>(`/tow-units/${unitId}/availability`, {
    method: "PUT",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ available }),
  });
}

export interface TowUnitInfo {
  id: string;
  plate: string;
  tow_type: string;
  available: boolean;
}

export async function fetchMyUnits(): Promise<TowUnitInfo[]> {
  return req<TowUnitInfo[]>("/tow-units/mine", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}
