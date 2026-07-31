// UI + domain types. The domain aliases mirror the Rust enums (src/enums/*).

/** Tow equipment types (mirrors `TowType`). */
export type TowType = "flatbed" | "wheel_lift" | "heavy_duty" | "motorcycle";

/** Dispatch lifecycle (mirrors `DispatchStatus`). */
export type DispatchStatus =
  | "requested"
  | "assigned"
  | "en_route"
  | "on_site"
  | "towing"
  | "delivered"
  | "cancelled";

/** Visual status of a row in the operations table. */
export type RowStatus = "live" | "ok" | "late" | "off";

/** A dispatch as shown in the operations console table. */
export interface DispatchRow {
  id: string;
  veh: string;
  sub: string;
  insurer: string;
  est: string;
  act: string | null;
  sla: "ok" | "bad" | null;
  status: RowStatus;
  cost: string;
}

/** A cost line per insurer in the accounting panel. */
export interface AccountingRow {
  name: string;
  countKey: string;
  cost: string;
  pct: number;
}
