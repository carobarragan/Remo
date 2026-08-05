import { useEffect, useRef } from "react";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import { getToken } from "../api";

interface LiveMapProps {
  /** SSE endpoint URL for position updates */
  sseUrl: string;
  /** Optional fixed marker (e.g. incident location) */
  fixedMarker?: { lat: number; lon: number; label?: string };
  /** Map height in pixels */
  height?: number;
}

// Fix Leaflet default icon paths (bundler issue)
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
  iconSize: [16, 16],
  iconAnchor: [8, 8],
});

export default function LiveMap({ sseUrl, fixedMarker, height = 400 }: LiveMapProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<L.Map | null>(null);
  const markersRef = useRef<Map<string, L.Marker>>(new Map());

  useEffect(() => {
    if (!containerRef.current || mapRef.current) return;

    const map = L.map(containerRef.current).setView(
      fixedMarker ? [fixedMarker.lat, fixedMarker.lon] : [-34.6037, -58.3816],
      12
    );
    L.tileLayer("https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png", {
      attribution: "&copy; OpenStreetMap contributors",
    }).addTo(map);

    if (fixedMarker) {
      L.marker([fixedMarker.lat, fixedMarker.lon], { icon: INCIDENT_ICON })
        .addTo(map)
        .bindPopup(fixedMarker.label ?? "Incident");
    }

    mapRef.current = map;

    return () => {
      map.remove();
      mapRef.current = null;
    };
  }, [fixedMarker?.lat, fixedMarker?.lon]);

  useEffect(() => {
    const token = getToken();
    // EventSource doesn't support auth headers natively; use a polyfill pattern
    // For now, pass token as query param (server must accept it)
    const url = token ? `${sseUrl}?token=${encodeURIComponent(token)}` : sseUrl;
    const es = new EventSource(url);

    es.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as {
          unit_id: string;
          lat: number;
          lon: number;
        };
        const map = mapRef.current;
        if (!map) return;

        const existing = markersRef.current.get(data.unit_id);
        if (existing) {
          existing.setLatLng([data.lat, data.lon]);
        } else {
          const marker = L.marker([data.lat, data.lon], { icon: UNIT_ICON })
            .addTo(map)
            .bindPopup(`Unit ${data.unit_id.slice(0, 8)}`);
          markersRef.current.set(data.unit_id, marker);
        }
      } catch {
        // Ignore malformed events
      }
    };

    return () => {
      es.close();
      // Clean up markers
      markersRef.current.forEach((m) => m.remove());
      markersRef.current.clear();
    };
  }, [sseUrl]);

  return <div ref={containerRef} className="live-map" style={{ height }} />;
}
