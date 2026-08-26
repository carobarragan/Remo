import React from "react";

interface FilterTab {
  key: string;
  label: string;
  count?: number;
}

interface Column<T> {
  key: string;
  header: string;
  render: (row: T) => React.ReactNode;
  className?: string;
}

interface DataTableProps<T> {
  filters?: FilterTab[];
  activeFilter?: string;
  onFilterChange?: (key: string) => void;
  columns: Column<T>[];
  data: T[];
  rowKey: (row: T) => string;
  onRowClick?: (row: T) => void;
  selectedKey?: string | null;
  refreshLabel?: string;
  emptyMessage?: string;
}

export default function DataTable<T>({
  filters, activeFilter, onFilterChange,
  columns, data, rowKey, onRowClick, selectedKey,
  refreshLabel, emptyMessage,
}: DataTableProps<T>) {
  return (
    <div className="cs-datatable">
      {(filters || refreshLabel) && (
        <div className="cs-datatable-toolbar">
          {filters && (
            <div className="cs-datatable-filters">
              {filters.map((f) => (
                <button
                  key={f.key}
                  className={`cs-filter-tab${activeFilter === f.key ? " cs-filter-tab--active" : ""}`}
                  onClick={() => onFilterChange?.(f.key)}
                >
                  {f.label}{f.count != null ? ` ${f.count}` : ""}
                </button>
              ))}
            </div>
          )}
          {refreshLabel && <span className="cs-datatable-refresh">{refreshLabel}</span>}
        </div>
      )}
      <div className="cs-datatable-scroll">
        <table className="cs-table">
          <thead>
            <tr>
              {columns.map((col) => (
                <th key={col.key} className={col.className}>{col.header}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {data.map((row) => {
              const key = rowKey(row);
              return (
                <tr
                  key={key}
                  className={`cs-table-row${selectedKey === key ? " cs-table-row--selected" : ""}${onRowClick ? " cs-table-row--clickable" : ""}`}
                  onClick={() => onRowClick?.(row)}
                >
                  {columns.map((col) => (
                    <td key={col.key} className={col.className}>{col.render(row)}</td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
        {data.length === 0 && emptyMessage && (
          <div className="cs-table-empty">{emptyMessage}</div>
        )}
      </div>
    </div>
  );
}
