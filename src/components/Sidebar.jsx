import React from "react";
import Icon from "./Icon";
import { useI18n } from "../i18n";

export default function Sidebar({ tab, onTab, authorized, authError, version }) {
  const { t } = useI18n();
  const items = [
    { id: "overview", icon: "overview", label: t("nav.overview") },
    { id: "files", icon: "files", label: t("nav.files") },
    { id: "settings", icon: "settings", label: t("nav.settings") },
  ];
  const connection = authorized ? "on" : authError ? "warn" : "off";
  const connectionLabel = authorized ? t("conn.connected") : authError ? t("conn.error") : t("conn.offline");

  return (
    <aside className="sidebar">
      <div className="brand">
        <div className="brand-mark"><img src="./logo.png" alt="" width="26" height="26"/></div>
        <div className="brand-text">
          <strong>{t("app.name")}</strong>
          <span className="brand-version">{version ? `v${version}` : ""}</span>
        </div>
      </div>

      <nav>
        {items.map((item) => (
          <button key={item.id}
                  className={"nav-item" + (tab === item.id ? " active" : "")}
                  onClick={() => onTab(item.id)}>
            <Icon name={item.icon} size={19}/><span>{item.label}</span>
          </button>
        ))}
      </nav>

      <div className="side-foot">
        <div className={"conn " + connection}>
          <span className="dot"/>{connectionLabel}
        </div>
        <small>{t("conn.note")}</small>
      </div>
    </aside>
  );
}
