import React, { useEffect } from "react";
import Icon from "./Icon";
import { useI18n } from "../i18n";

/**
 * Product-wide dialog. Replaces window.confirm, which renders as a native
 * "tauri.localhost says" box and cannot explain consequences.
 */
export default function Modal({ open, title, tone = "info", confirmLabel, cancelLabel, busy, onConfirm, onCancel, children }) {
  const { t } = useI18n();

  useEffect(() => {
    if (!open) return undefined;
    const onKey = (event) => { if (event.key === "Escape" && !busy) onCancel?.(); };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, busy, onCancel]);

  if (!open) return null;
  const iconName = tone === "danger" ? "alert" : tone === "ok" ? "check" : "shield";

  return (
    <div className="modal-overlay"
         onMouseDown={(event) => { if (event.target === event.currentTarget && !busy) onCancel?.(); }}>
      <div className="modal" role="dialog" aria-modal="true">
        <div className="modal-head">
          <div className={"modal-ico " + tone}><Icon name={iconName} size={20}/></div>
          <div className="modal-title"><h3>{title}</h3></div>
        </div>
        <div className="modal-body">{children}</div>
        <div className="modal-foot">
          {onCancel && (
            <button className="btn ghost" onClick={onCancel} disabled={busy}>
              {cancelLabel ?? t("common.cancel")}
            </button>
          )}
          <button className={"btn " + (tone === "danger" ? "danger" : "primary")}
                  onClick={onConfirm} disabled={busy}>
            {busy ? t("common.working") : (confirmLabel ?? t("common.ok"))}
          </button>
        </div>
      </div>
    </div>
  );
}
