import { useState, useEffect } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { fetchOperatorProfile } from "../api";
import type { OperatorProfileResponse } from "../api";

export default function DriverOperatorProfile() {
  const nav = useNavigate();
  const { id } = useParams<{ id: string }>();
  const [profile, setProfile] = useState<OperatorProfileResponse | null>(null);

  useEffect(() => {
    if (!id) return;
    fetchOperatorProfile(id).then(setProfile).catch(() => {});
  }, [id]);

  const name = profile?.name ?? "Operador";
  const unitPlate = profile?.unit_plate ?? "---";
  const towType = profile?.unit_tow_type ?? "---";

  return (
    <div className="dr-page dr-opprofile">
      {/* Header */}
      <div className="dr-opprofile-header">
        <button className="dr-opprofile-back" onClick={() => nav(`/tracking/${id}/chat`)}>
          {"<"}
        </button>
      </div>

      <div className="dr-opprofile-scroll">
        {/* Section label */}
        <span className="dr-section-label">OPERADOR ASIGNADO</span>

        {/* Name */}
        <h1 className="dr-opprofile-name">{name}</h1>
        <p className="dr-opprofile-company">
          {profile?.email ?? "---"}
        </p>

        {/* Unit card */}
        <span className="dr-section-label" style={{ marginTop: "1.5rem" }}>UNIDAD</span>
        <div className="dr-opprofile-unit-card">
          <div className="dr-opprofile-unit-main">
            <strong>{towType.toUpperCase()} · {unitPlate}</strong>
          </div>
        </div>

        {/* Bottom CTA */}
        <button className="dr-cta--secondary" style={{ marginTop: "1.5rem" }} onClick={() => nav(`/tracking/${id}/chat`)}>
          Volver al chat
        </button>
      </div>
    </div>
  );
}
