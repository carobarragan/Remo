import { useState, useEffect, useRef, useCallback } from "react";
import { fetchPendingOffers, respondToOffer, type PendingOffer } from "../api";

const POLL_MS = 3_000;

function playBeep(urgent = false) {
  try {
    const ctx = new AudioContext();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = urgent ? 1000 : 800;
    gain.gain.value = 0.15;
    osc.connect(gain).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.15);
    if (urgent) {
      const osc2 = ctx.createOscillator();
      osc2.frequency.value = 1000;
      osc2.connect(gain);
      osc2.start(ctx.currentTime + 0.25);
      osc2.stop(ctx.currentTime + 0.4);
    }
    setTimeout(() => ctx.close(), 600);
  } catch { /* audio not available */ }
}

export function useNotifications() {
  const [offers, setOffers] = useState<PendingOffer[]>([]);
  const knownIds = useRef<Set<string>>(new Set());

  const load = useCallback(async () => {
    try {
      const data = await fetchPendingOffers();
      const hasNew = data.some((o) => !knownIds.current.has(o.offer_id));
      if (hasNew && knownIds.current.size > 0) {
        playBeep();
        if (navigator.vibrate) navigator.vibrate([200, 100, 200]);
      }
      knownIds.current = new Set(data.map((o) => o.offer_id));
      setOffers(data);
    } catch { /* silent */ }
  }, []);

  useEffect(() => {
    load();
    const id = setInterval(load, POLL_MS);
    return () => clearInterval(id);
  }, [load]);

  const accept = async (offerId: string) => {
    await respondToOffer(offerId, "accept");
    setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
  };

  const reject = async (offerId: string) => {
    await respondToOffer(offerId, "reject");
    setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
  };

  return { offers, pendingCount: offers.length, accept, reject };
}
