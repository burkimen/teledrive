import React from "react";
import Icon from "./Icon";

export default function Topbar({ title, subtitle, action }) {
  return (
    <header className="topbar">
      <div>
        <h1>{title}</h1>
        <p>{subtitle}</p>
      </div>
      <div className="top-actions">{action}</div>
    </header>
  );
}
