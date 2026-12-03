import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";

export default function AccountPanel({ engine, onAskLogout, onGoOverview, busy }) {
  const { t } = useI18n();
  const { authorized, drives } = engine;

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("account.title")}</h2>
          <div className="sub">{authorized ? t("account.connected") : t("account.disconnected")}</div>
        </div>
        <span className={"pill " + (authorized ? "ok" : "off")}>
          {authorized ? t("account.badgeOn") : t("account.badgeOff")}
        </span>
      </div>

      <p className="muted">{t("account.desc")}</p>

      <div className="row">
        <button className="btn danger" onClick={onAskLogout} disabled={busy || !authorized}>
          <Icon name="logout" size={16}/> {t("account.logout")}
        </button>
        <button className="btn ghost" onClick={onGoOverview}>{t("account.backToLogin")}</button>
      </div>

      {drives.length > 0 && (
        <div className="note warn">
          <Icon name="alert" size={17}/>
          <span>{t("account.driveWarning", { drives: drives.join(", ") })}</span>
        </div>
      )}
    </section>
  );
}
