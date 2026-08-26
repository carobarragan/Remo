interface KpiItem {
  label: string;
  value: string | number;
  sub?: string;
  color?: "default" | "green" | "amber" | "red";
  pulse?: boolean;
}

interface KpiRowProps {
  items: KpiItem[];
}

export default function KpiRow({ items }: KpiRowProps) {
  return (
    <div className="cs-kpi-row" style={{ gridTemplateColumns: `repeat(${items.length}, 1fr)` }}>
      {items.map((item, i) => (
        <div key={i} className={`cs-kpi${item.pulse ? " cs-kpi--pulse" : ""}`}>
          <span className="cs-kpi-label">{item.label}</span>
          <span className={`cs-kpi-value cs-kpi-value--${item.color ?? "default"}`}>
            {item.value}
          </span>
          {item.sub && <span className="cs-kpi-sub">{item.sub}</span>}
        </div>
      ))}
    </div>
  );
}
