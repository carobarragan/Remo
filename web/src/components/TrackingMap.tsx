import { useEffect, useRef } from "react";
import { trackingRoute } from "../data";

type Pt = [number, number];

// Schematic live map: the tow advances along a simulated route toward the user's pin.
// Canvas (not tiles) — Artifacts/CSP can't load real map tiles, and this fits the instrument look.
export default function TrackingMap({ onEta }: { onEta: (min: number) => void }) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const onEtaRef = useRef(onEta);
  onEtaRef.current = onEta;

  useEffect(() => {
    const canvas = canvasRef.current!;
    const ctx = canvas.getContext("2d")!;
    const route = trackingRoute;
    const ASPECT = 420 / 640;
    const PAD = 26;
    let W = 640;
    let H = 420;
    let raf = 0;
    let startT: number | null = null;
    let lastEta = -1;
    const C = { accent: "", ink: "", line: "", line2: "", surface2: "", muted: "" };

    const refreshColors = () => {
      const cs = getComputedStyle(document.documentElement);
      C.accent = cs.getPropertyValue("--accent").trim();
      C.ink = cs.getPropertyValue("--ink").trim();
      C.line = cs.getPropertyValue("--line").trim();
      C.line2 = cs.getPropertyValue("--line-2").trim();
      C.surface2 = cs.getPropertyValue("--surface-2").trim();
      C.muted = cs.getPropertyValue("--muted").trim();
    };
    const resize = () => {
      const cssW = canvas.clientWidth || 640;
      W = cssW;
      H = Math.round(cssW * ASPECT);
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      canvas.width = Math.round(W * dpr);
      canvas.height = Math.round(H * dpr);
      canvas.style.height = H + "px";
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    };
    const pxp = (p: Pt): Pt => [PAD + p[0] * (W - PAD * 2), PAD + p[1] * (H - PAD * 2)];
    const segLens = () => {
      const L: number[] = [];
      let total = 0;
      for (let i = 0; i < route.length - 1; i++) {
        const a = pxp(route[i]);
        const b = pxp(route[i + 1]);
        const d = Math.hypot(b[0] - a[0], b[1] - a[1]);
        L.push(d);
        total += d;
      }
      return { L, total };
    };
    const pointAt = (t: number): Pt => {
      const s = segLens();
      const target = t * s.total;
      let acc = 0;
      for (let i = 0; i < s.L.length; i++) {
        if (acc + s.L[i] >= target) {
          const f = (target - acc) / (s.L[i] || 1);
          const a = pxp(route[i]);
          const b = pxp(route[i + 1]);
          return [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
        }
        acc += s.L[i];
      }
      return pxp(route[route.length - 1]);
    };
    const hexA = (hex: string, a: number) => {
      let h = hex.replace("#", "");
      if (h.length === 3) h = h.split("").map((c) => c + c).join("");
      const n = parseInt(h, 16);
      return `rgba(${(n >> 16) & 255},${(n >> 8) & 255},${n & 255},${a.toFixed(3)})`;
    };
    const grid = () => {
      ctx.strokeStyle = C.line;
      ctx.lineWidth = 1;
      const gx = 7;
      const gy = 5;
      for (let i = 1; i < gx; i++) {
        const x = PAD + (i / gx) * (W - PAD * 2);
        ctx.beginPath();
        ctx.moveTo(x, PAD);
        ctx.lineTo(x, H - PAD);
        ctx.stroke();
      }
      for (let j = 1; j < gy; j++) {
        const y = PAD + (j / gy) * (H - PAD * 2);
        ctx.beginPath();
        ctx.moveTo(PAD, y);
        ctx.lineTo(W - PAD, y);
        ctx.stroke();
      }
      ctx.fillStyle = C.surface2;
      const bw = (W - PAD * 2) / gx;
      const bh = (H - PAD * 2) / gy;
      ctx.fillRect(PAD + bw, PAD + bh, bw, bh);
      ctx.fillRect(PAD + 4 * bw, PAD + 2 * bh, bw, bh);
      ctx.fillRect(PAD + 2 * bw, PAD + 3 * bh, bw, bh);
    };
    const routeSplit = (t: number) => {
      const s = segLens();
      const target = t * s.total;
      let acc = 0;
      let cut = 0;
      let cp: Pt | null = null;
      for (let i = 0; i < s.L.length; i++) {
        if (acc + s.L[i] >= target) {
          cut = i;
          const f = (target - acc) / (s.L[i] || 1);
          const a = pxp(route[i]);
          const b = pxp(route[i + 1]);
          cp = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
          break;
        }
        acc += s.L[i];
      }
      ctx.strokeStyle = C.accent;
      ctx.lineWidth = 3;
      ctx.lineJoin = "round";
      ctx.lineCap = "round";
      ctx.setLineDash([2, 7]);
      ctx.beginPath();
      if (cp) {
        ctx.moveTo(cp[0], cp[1]);
        for (let k = cut + 1; k < route.length; k++) {
          const p = pxp(route[k]);
          ctx.lineTo(p[0], p[1]);
        }
      }
      ctx.stroke();
      ctx.setLineDash([]);
      ctx.strokeStyle = C.line2;
      ctx.lineWidth = 3;
      ctx.beginPath();
      const p0 = pxp(route[0]);
      ctx.moveTo(p0[0], p0[1]);
      for (let m = 1; m <= cut; m++) {
        const q = pxp(route[m]);
        ctx.lineTo(q[0], q[1]);
      }
      if (cp) ctx.lineTo(cp[0], cp[1]);
      ctx.stroke();
    };
    const pin = (p: Pt, phase: number) => {
      ctx.beginPath();
      ctx.arc(p[0], p[1], 7 + phase * 20, 0, Math.PI * 2);
      ctx.fillStyle = hexA(C.ink, (1 - phase) * 0.22);
      ctx.fill();
      ctx.beginPath();
      ctx.arc(p[0], p[1], 6, 0, Math.PI * 2);
      ctx.fillStyle = C.ink;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(p[0], p[1], 2.4, 0, Math.PI * 2);
      ctx.fillStyle = C.surface2;
      ctx.fill();
    };
    const tow = (p: Pt, phase: number) => {
      ctx.beginPath();
      ctx.arc(p[0], p[1], 8 + phase * 16, 0, Math.PI * 2);
      ctx.fillStyle = hexA(C.accent, (1 - phase) * 0.4);
      ctx.fill();
      ctx.beginPath();
      ctx.arc(p[0], p[1], 7, 0, Math.PI * 2);
      ctx.fillStyle = C.accent;
      ctx.fill();
      ctx.beginPath();
      ctx.arc(p[0], p[1], 2.6, 0, Math.PI * 2);
      ctx.fillStyle = "#fff";
      ctx.fill();
    };
    const draw = (t: number, now: number) => {
      ctx.clearRect(0, 0, W, H);
      grid();
      routeSplit(t);
      pin(pxp(route[route.length - 1]), (now / 1700) % 1);
      tow(pointAt(t), (now / 1300) % 1);
      const o = pxp(route[0]);
      ctx.beginPath();
      ctx.arc(o[0], o[1], 4, 0, Math.PI * 2);
      ctx.strokeStyle = C.muted;
      ctx.lineWidth = 1.4;
      ctx.stroke();
    };
    const etaMin = (t: number) => Math.max(1, Math.ceil((1 - t) * 12));
    const emit = (min: number) => {
      if (min !== lastEta) {
        lastEta = min;
        onEtaRef.current(min);
      }
    };

    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    const DUR = 30000;
    const frame = (ts: number) => {
      if (startT == null) startT = ts;
      let t = ((ts - startT) % DUR) / DUR;
      t = 0.02 + t * 0.96;
      refreshColors();
      draw(t, ts);
      emit(etaMin(t));
      raf = requestAnimationFrame(frame);
    };

    refreshColors();
    resize();
    const onResize = () => {
      refreshColors();
      resize();
      if (reduced) draw(0.62, 0);
    };
    window.addEventListener("resize", onResize);
    if (reduced) {
      draw(0.62, 0);
      emit(etaMin(0.62));
    } else {
      raf = requestAnimationFrame(frame);
    }
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("resize", onResize);
    };
  }, []);

  return (
    <canvas
      ref={canvasRef}
      width={640}
      height={420}
      aria-label="Live map of the tow approaching your location"
    />
  );
}
