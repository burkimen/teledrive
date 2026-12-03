import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";

/** Sign-in card: QR mode, phone mode and the connected summary. */
export default function AuthPanel({ auth, authorized, onSync, syncBusy, onGoDrive, compact = false }) {
  const { t } = useI18n();

  return (
    <section className="auth">
      <div className="auth-copy">
        <span className="eyebrow">{authorized ? t("auth.eyebrow.connected") : t("auth.eyebrow.required")}</span>
        <h2>{authorized ? t("auth.title.connected") : t("auth.title.disconnected")}</h2>
        <p>{authorized ? t("auth.desc.connected") : t("auth.desc.disconnected")}</p>

        {!authorized && (
          <div className="row">
            <button className={"btn " + (auth.mode === "qr" ? "primary" : "ghost")} onClick={() => auth.setMode("qr")}>
              <Icon name="overview" size={16}/> {t("auth.mode.qr")}
            </button>
            <button className={"btn " + (auth.mode === "phone" ? "primary" : "ghost")} onClick={() => auth.setMode("phone")}>
              <Icon name="phone" size={16}/> {t("auth.mode.phone")}
            </button>
          </div>
        )}

        {!authorized && auth.mode === "qr" && (
          <div className="stack">
            <div className="auto-probe">
              <span className={"probe-dot" + (auth.probing ? " on" : "")}/>
              {auth.probing ? t("setup.qr.auto") : t("setup.qr.scanned")}
            </div>
            <button className="btn ghost" onClick={auth.startQr} disabled={auth.busy === "qr"}>
              <Icon name="refresh" size={16}/> {t("auth.qr.new")}
            </button>
            <button className="btn outline" onClick={() => auth.confirmQr()}>
              <Icon name="check" size={16}/> {t("auth.qr.confirm")}
            </button>
            <div className="hint-text">{t("auth.qr.hint")}</div>
          </div>
        )}

        {!authorized && auth.mode === "phone" && (
          <div className="stack">
            <div className="field">
              <label>{t("auth.phone.title")}</label>
              <div className="inline-form">
                <input className="input" value={auth.phone} onChange={(event) => auth.setPhone(event.target.value)}
                       placeholder={t("auth.phone.placeholder")}/>
                <button className="btn primary" onClick={auth.sendCode} disabled={auth.busy === "phone"}>
                  {t("auth.phone.send")}
                </button>
              </div>
            </div>
            {auth.phoneSent && (
              <div className="field">
                <label>{t("auth.phone.code")}</label>
                <div className="inline-form">
                  <input className="input" value={auth.code} onChange={(event) => auth.setCode(event.target.value)}
                         placeholder={t("auth.phone.codePlaceholder")}
                         onKeyDown={(event) => { if (event.key === "Enter") auth.confirmCode(); }}/>
                  <button className="btn primary" onClick={auth.confirmCode} disabled={auth.busy === "phone"}>
                    {t("auth.phone.verify")}
                  </button>
                </div>
              </div>
            )}
          </div>
        )}

        {authorized && (
          <div className="row">
            <button className="btn primary" onClick={onSync} disabled={syncBusy}>
              <Icon name="refresh" size={16}/> {syncBusy ? t("sync.busy") : t("sync.now")}
            </button>
            {!compact && onGoDrive && (
              <button className="btn ghost" onClick={onGoDrive}>
                <Icon name="drive" size={16}/> {t("sync.toDrive")}
              </button>
            )}
          </div>
        )}
      </div>

      <div className="auth-side">
        {authorized ? (
          <div className="connected-mark">
            <div className="ring"><Icon name="cloud" size={48}/></div>
            <strong>{t("auth.connected.badge")}</strong>
            <span>{t("auth.connected.note")}</span>
          </div>
        ) : auth.mode === "qr" ? (
          auth.qr ? (
            <div>
              <div className="qr-frame"><img src={auth.qr} alt={t("auth.mode.qr")}/></div>
              <div className="qr-meta">
                {auth.qrExpiresIn ? t("auth.qr.expires", { sec: auth.qrExpiresIn }) : t("auth.qr.waiting")}
              </div>
            </div>
          ) : (
            <div className="qr-slot"><Icon name="overview" size={40}/><span>{t("auth.qr.waiting")}</span></div>
          )
        ) : (
          <div className="qr-slot"><Icon name="phone" size={40}/><span>{t("auth.phone.hint")}</span></div>
        )}
      </div>
    </section>
  );
}
