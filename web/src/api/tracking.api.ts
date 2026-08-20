const BASE = import.meta.env.VITE_API_URL ?? "/api/v1";

export function trackDispatchUrl(dispatchId: string): string {
  return `${BASE}/dispatches/${dispatchId}/track`;
}

export function fleetPositionsUrl(): string {
  return `${BASE}/fleet/positions`;
}
