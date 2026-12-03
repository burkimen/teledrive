import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";

/** Two-step verification. Telegram calls this a password, not a code. */
export default function PasswordPanel({ auth, hint }) {
  const { t } = useI18n();

  return (
    <section className="card">
      <div className="card-head">
        <div>
          <h2>{t("tfa.title")}</h2>
          <div className="sub">{t("tfa.sub")}</div>
        </div>
        <span className="pill warn">{t("tfa.badge")}</span>
      </div>

      <div className="tfa">
        <div className="tfa-title"><Icon name="lock" size={17}/> {t("tfa.label")}</div>
        <p>
          {t("tfa.body1")} <strong>{t("tfa.body2")}</strong> {t("tfa.body3")}{" "}
          <strong>{t("tfa.body4")}</strong>{t("tfa.body5")} <em>{t("tfa.path")}</em>.
        </p>
        {hint && (
          <div className="tfa-hint">
            <strong>{t("tfa.hintLabel")}</strong> {hint}
            <div className="tfa-hint-note">{t("tfa.hintNote")}</div>
          </div>
        )}
        <div className="inline-form">
          <input className="input" type="password" value={auth.password}
                 onChange={(event) => auth.setPassword(event.target.value)}
                 onKeyDown={(event) => { if (event.key === "Enter") auth.confirmPassword(); }}
                 placeholder={t("tfa.placeholder")} autoFocus/>
          <button className="btn primary" onClick={auth.confirmPassword} disabled={auth.busy === "2fa"}>
            {auth.busy === "2fa" ? t("tfa.verifying") : t("tfa.verify")}
          </button>
        </div>
        {auth.tfaError && (
          <div className="note err"><Icon name="alert" size={16}/><span>{auth.tfaError}</span></div>
        )}
      </div>
    </section>
  );
}
