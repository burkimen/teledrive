import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";

/** Gateway card inside General settings: state, port and the start button. */
export default function GatewayPanel({ gateway, busy, error, onStart }) {
  const { t } = useI18n();

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("gateway.title")}</h2>
          <div className="sub">{t("gateway.desc")}</div>
        </div>
        <span className={"pill " + (gateway.running ? "ok" : "off")}>
          {gateway.running ? t("gateway.running") : t("gateway.stopped")}
        </span>
      </div>

      <div className={"wf " + (gateway.running ? "ok" : "bad")}>
        <div className="wf-ico"><Icon name={gateway.running ? "check" : "alert"} size={22}/></div>
        <div className="wf-body">
          <strong>{gateway.running ? t("gateway.running") : t("gateway.stopped")}</strong>
          <p>{gateway.running ? t("gateway.desc") : t("gateway.stoppedHint")}</p>
          <small>
            {t("gateway.port", { port: gateway.port || "—" })}
            {error ? " · " + error : ""}
          </small>
        </div>
        {!gateway.running && (
          <button className="btn primary" onClick={onStart} disabled={busy}>
            <Icon name="refresh" size={16}/> {busy ? t("gateway.starting") : t("gateway.start")}
          </button>
        )}
      </div>

      <div className="note warn">
        <Icon name="terminal" size={17}/>
        <span>{t("gateway.cliHint")}</span>
      </div>
    </section>
  );
}
