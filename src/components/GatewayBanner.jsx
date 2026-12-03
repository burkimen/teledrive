import React from "react";
import Icon from "./Icon";
import { useI18n } from "../i18n";

/**
 * Shown above everything while the engine is not answering. Without it the
 * shell looks alive but silently cannot sync or mount anything.
 */
export default function GatewayBanner({ gateway, busy, error, onStart }) {
  const { t } = useI18n();
  if (gateway.running) return null;

  return (
    <div className="gateway-banner">
      <div className="gateway-ico"><Icon name="alert" size={18}/></div>
      <div className="gateway-body">
        <strong>{t("gateway.notRunning")}</strong>
        <span>{t("gateway.stoppedHint")}</span>
        {error && <span className="gateway-error">{error}</span>}
      </div>
      <button className="btn primary" onClick={onStart} disabled={busy}>
        <Icon name="refresh" size={16}/> {busy ? t("gateway.starting") : t("gateway.start")}
      </button>
    </div>
  );
}
