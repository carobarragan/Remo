import { useEffect, useRef } from "react";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import { getToken } from "../api";

interface LiveMapProps {
  sseUrl: string;
  fixedMarker?: { lat: number; lon: number; label?: string };
  /** Incident markers to show on the map (dispatcher view) */
  incidents?: { id: string; lat: number; lon: number; label: string }[];
  height?: number;
  /** Called whenever the connected unit count changes */
  onUnitCount?: (count: number) => void;
  /** Called when a unit marker is clicked */
  onUnitClick?: (unitId: string) => void;
  /** Center the map on this unit */
  focusUnit?: string;
}

delete (L.Icon.Default.prototype as any)._getIconUrl;
L.Icon.Default.mergeOptions({
  iconRetinaUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-icon-2x.png",
  iconUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-icon.png",
  shadowUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-shadow.png",
});

const UNIT_ICON = L.divIcon({
  className: "live-map-unit-marker",
  html: '<div class="unit-dot"></div>',
  iconSize: [14, 14],
  iconAnchor: [7, 7],
});

const INCIDENT_ICON = L.divIcon({
  className: "live-map-incident-marker",
  html: '<div class="incident-dot"></div>',
  iconSize: [12, 12],
  iconAnchor: [6, 6],
});

export default function LiveMap({ sseUrl, fixedMarker, incidents, height = 400, onUnitCount, onUnitClick, focusUnit }: LiveMapProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<L.Map | null>(null);
  const markersRef = useRef<Map<string, L.Marker>>(new Map());
  const incidentMarkersRef = useRef<Map<string, L.Marker>>(new Map());
  const connectedRef = useRef(false);

  useEffect(() => {
    if (!containerRef.current || mapRef.current) return;
    const map = L.map(containerRef.current).setView(
      fixedMarker ? [fixedMarker.lat, fixedMarker.lon] : [-34.6037, -58.3816],
      12
    );
    L.tileLayer("https://{s}.basemaps.cartocdn.com/dark_all/{z}/{x}/{y}{r}.png", {
      attribution: "&copy; OpenStreetMap &amp; CARTO",
      subdomains: "abcd",
      maxZoom: 20,
    }).addTo(map);

    if (fixedMarker) {
      L.marker([fixedMarker.lat, fixedMarker.lon], { icon: INCIDENT_ICON })
        .addTo(map)
        .bindPopup(fixedMarker.label ?? "Incident");
    }
    mapRef.current = map;
    return () => { map.remove(); mapRef.current = null; };
  }, [fixedMarker?.lat, fixedMarker?.lon]);

  // Render incident markers for dispatcher view
  useEffect(() => {
    const map = mapRef.current;
    if (!map || !incidents) return;
    // Remove old
    incidentMarkersRef.current.forEach((m) => m.remove());
    incidentMarkersRef.current.clear();
    // Add new
    for (const inc of incidents) {
      const m = L.marker([inc.lat, inc.lon], { icon: INCIDENT_ICON })
        .addTo(map)
        .bindTooltip(inc.label, { direction: "top", offset: [0, -8] });
      incidentMarkersRef.current.set(inc.id, m);
    }
  }, [incidents]);

  // Focus on a specific unit
  useEffect(() => {
    if (!focusUnit || !mapRef.current) return;
    const marker = markersRef.current.get(focusUnit);
    if (marker) {
      mapRef.current.setView(marker.getLatLng(), 14, { animate: true });
      marker.openPopup();
    }
  }, [focusUnit]);

  const onUnitClickRef = useRef(onUnitClick);
  onUnitClickRef.current = onUnitClick;
  const onUnitCountRef = useRef(onUnitCount);
  onUnitCountRef.current = onUnitCount;

  useEffect(() => {
    const token = getToken();
    const url = token ? `${sseUrl}?token=${encodeURIComponent(token)}` : sseUrl;
    const es = new EventSource(url);
    const statusEl = containerRef.current?.querySelector(".live-map-status");

    es.onopen = () => {
      connectedRef.current = true;
      if (statusEl) statusEl.classList.add("connected");
    };
    es.onerror = () => {
      connectedRef.current = false;
      if (statusEl) statusEl.classList.remove("connected");
    };

    es.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as { unit_id: string; lat: number; lon: number };
        const map = mapRef.current;
        if (!map) return;
        const existing = markersRef.current.get(data.unit_id);
        if (existing) {
          existing.setLatLng([data.lat, data.lon]);
        } else {
          const marker = L.marker([data.lat, data.lon], { icon: UNIT_ICON })
            .addTo(map)
            .bindPopup(`Unit ${data.unit_id.slice(0, 8)}`);
          marker.on("click", () => onUnitClickRef.current?.(data.unit_id));
          markersRef.current.set(data.unit_id, marker);
          onUnitCountRef.current?.(markersRef.current.size);
        }
      } catch { /* ignore */ }
    };

    return () => {
      es.close();
      markersRef.current.forEach((m) => m.remove());
      markersRef.current.clear();
      onUnitCountRef.current?.(0);
    };
  }, [sseUrl]);

  return (
    <div ref={containerRef} className="live-map" style={{ height, position: "relative" }}>
      <div className="live-map-status" />
    </div>
  );
}
