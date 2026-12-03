import React from "react";

export default function StatCard({ label, value, note, valueClass, title }) {
  return (
    <div className="stat">
      <span className="k">{label}</span>
      <span className={"v" + (valueClass ? " " + valueClass : "")} title={title}>{value}</span>
      <span className="s">{note}</span>
    </div>
  );
}
