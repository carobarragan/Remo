import React from "react";

interface PageHeaderProps {
  breadcrumb: string;
  title: string;
  actions?: React.ReactNode;
}

export default function PageHeader({ breadcrumb, title, actions }: PageHeaderProps) {
  return (
    <div className="cs-page-header">
      <div>
        <span className="cs-page-breadcrumb">{breadcrumb}</span>
        <h1 className="cs-page-title">{title}</h1>
      </div>
      {actions && <div className="cs-page-actions">{actions}</div>}
    </div>
  );
}
