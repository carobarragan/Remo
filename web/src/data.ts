import type { DispatchRow, AccountingRow } from "./types";

// Demo data. No backend; values are illustrative (see web/README.md).

export const dispatchRows: DispatchRow[] = [
  { id: "#RM-2048", veh: "Ford Ka", sub: "AB123CD · plancha", insurer: "La Caja", est: "22′", act: null, sla: null, status: "live", cost: "$ 24.800" },
  { id: "#RM-2047", veh: "VW Gol", sub: "AC948KP · gancho", insurer: "Sancor", est: "18′", act: "17′", sla: "ok", status: "ok", cost: "$ 21.300" },
  { id: "#RM-2046", veh: "Tesla Model 3", sub: "AF012RT · plancha", insurer: "Zurich", est: "31′", act: "29′", sla: "ok", status: "ok", cost: "$ 38.500" },
  { id: "#RM-2045", veh: "Iveco Daily", sub: "AD771LM · pesados", insurer: "Federación Pat.", est: "40′", act: "58′", sla: "bad", status: "late", cost: "$ 62.000" },
  { id: "#RM-2044", veh: "Honda CB500", sub: "A123BCD · motos", insurer: "La Caja", est: "15′", act: "14′", sla: "ok", status: "ok", cost: "$ 16.900" },
  { id: "#RM-2043", veh: "Renault Kangoo", sub: "AE556NQ · gancho", insurer: "Sancor", est: "25′", act: null, sla: null, status: "live", cost: "$ 23.400" },
  { id: "#RM-2042", veh: "Peugeot 208", sub: "AG334HH · plancha", insurer: "Zurich", est: "—", act: null, sla: null, status: "off", cost: "$ 0" },
];

export const accounting: AccountingRow[] = [
  { name: "La Caja", countKey: "co.n1", cost: "$ 2.980.000", pct: 35 },
  { name: "Sancor", countKey: "co.n2", cost: "$ 2.310.000", pct: 27 },
  { name: "Zurich", countKey: "co.n3", cost: "$ 1.940.000", pct: 22 },
  { name: "Federación Patronal", countKey: "co.n4", cost: "$ 1.410.000", pct: 16 },
];

export const balance = { settled: "$ 7.400.000", pending: "$ 1.240.000" };

/** Tracking route in normalized [0..1] coordinates, from the tow's start to the user. */
export const trackingRoute: Array<[number, number]> = [
  [0.09, 0.80], [0.30, 0.80], [0.30, 0.52], [0.52, 0.52],
  [0.52, 0.30], [0.74, 0.30], [0.74, 0.16], [0.90, 0.16],
];
