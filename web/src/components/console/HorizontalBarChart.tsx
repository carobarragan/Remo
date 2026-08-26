interface BarItem {
  label: string;
  value: number;
  display: string;
  color?: "green" | "amber" | "red" | "default";
}

interface HorizontalBarChartProps {
  title: string;
  items: BarItem[];
}

export default function HorizontalBarChart({ title, items }: HorizontalBarChartProps) {
  const maxVal = Math.max(...items.map((i) => i.value), 1);
  return (
    <div className="cs-barchart">
      <span className="cs-barchart-title">{title}</span>
      {items.map((item, i) => (
        <div key={i} className="cs-barchart-row">
          <span className="cs-barchart-label">{item.label}</span>
          <div className="cs-barchart-track">
            <div
              className={`cs-barchart-bar cs-barchart-bar--${item.color ?? "default"}`}
              style={{ width: `${(item.value / maxVal) * 100}%` }}
            />
          </div>
          <span className="cs-barchart-value">{item.display}</span>
        </div>
      ))}
    </div>
  );
}
