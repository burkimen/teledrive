import React, { useState } from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";
import { useTheme } from "../../theme";
import GatewayPanel from "./GatewayPanel";

/**
 * General settings. Language and appearance live here first: they are the
 * two things a user changes before anything else.
 */
export default function GeneralPanel({ engine, onSave, onClearCache, onBackup, onRestore, gateway, gatewayBusy, gatewayError, onStartGateway }) {
  const { t, locale, setLocale, codes, label } = useI18n();
  const { theme, setTheme, names } = useTheme();
  const { settings, setSettings, autostart, localDir } = engine;

  const cacheGb = (settings.cache_used_bytes / 1073741824).toFixed(2);
  // Kaydet sessiz kalmasın: düğmenin kendisi durumu söyler. Bildirim şeridi
  // ekranın altında kalabildiği için tıklamanın karşılığı burada görünür.
  const [saveState, setSaveState] = useState("idle");
  const handleSave = async () => {
    setSaveState("busy");
    const ok = await onSave();
    setSaveState(ok ? "saved" : "failed");
    setTimeout(() => setSaveState("idle"), ok ? 2500 : 6000);
  };

  return (
    <div className="stack">
      <GatewayPanel gateway={gateway} busy={gatewayBusy} error={gatewayError} onStart={onStartGateway}/>

      <section className="panel">
        <div className="card-head">
          <div>
            <h2>{t("general.title")}</h2>
            <div className="sub">{t("general.sub")}</div>
          </div>
        </div>

        <div className="grid-2">
          <div className="field">
            <label>{t("general.language")}</label>
            <select value={locale} onChange={(event) => setLocale(event.target.value)}>
              {codes.map((code) => <option key={code} value={code}>{label(code)}</option>)}
            </select>
            <small>{t("general.languageHint")}</small>
          </div>
          <div className="field">
            <label>{t("general.theme")}</label>
            <select value={theme} onChange={(event) => setTheme(event.target.value)}>
              {names.map((name) => <option key={name} value={name}>{t("theme." + name)}</option>)}
            </select>
            <small>{t("general.themeHint")}</small>
          </div>
        </div>

        <div className="note ok">
          <Icon name="globe" size={17}/>
          <div className="note-body">
            <strong>{t("general.languageHint")}</strong>
            <div className="note-text">
              {codes.map((code) => label(code)).join(" · ")}
            </div>
          </div>
        </div>
      </section>

      <section className="panel">
        <div className="card-head">
          <div>
            <h2>{t("general.behaviour")}</h2>
            <div className="sub">{t("general.autostartHint")}</div>
          </div>
          <button className="btn primary" onClick={handleSave} disabled={saveState === "busy"}>
            <Icon name={saveState === "saved" ? "check" : "refresh"} size={15}/>
            {saveState === "busy" ? t("general.saving")
              : saveState === "saved" ? t("general.saved")
              : saveState === "failed" ? t("general.saveFailed")
              : t("general.save")}
          </button>
        </div>

        <div className="grid-2">
          <div className="field">
            <label>{t("general.autostart")}</label>
            <select value={autostart ? "1" : "0"}
                    onChange={(event) => engine.setAutostart(event.target.value === "1")}>
              <option value="0">{t("app.no")}</option>
              <option value="1">{t("app.yes")}</option>
            </select>
            <small>{t("general.autostartHint")}</small>
          </div>
          <div className="field">
            <label>{t("general.cacheLimit")}</label>
            <input type="number" min="1" max="200" value={settings.cache_limit_gb}
                   onChange={(event) => setSettings((previous) => ({ ...previous, cache_limit_gb: event.target.value }))}/>
            <small>{t("general.cacheLimitHint")}</small>
          </div>
          <div className="field">
            <label>{t("general.scanInterval")}</label>
            <input type="number" min="1" max="1440" value={settings.sync_interval_min}
                   onChange={(event) => setSettings((previous) => ({ ...previous, sync_interval_min: event.target.value }))}/>
            <small>{t("general.scanIntervalHint")}</small>
          </div>
        </div>
      </section>

      <section className="panel">
        <div className="card-head">
          <div>
            <h2>{t("general.backup")}</h2>
            <div className="sub">{t("general.backupHint")}</div>
          </div>
        </div>

        <div className="note ok">
          <Icon name="cloud" size={17}/>
          <div className="note-body">
            <strong>{t("general.cacheUsage", { used: cacheGb, limit: settings.cache_limit_gb })}</strong>
            <div className="note-text">{t("general.cacheDetail", { count: settings.cache_file_count, dir: localDir })}</div>
          </div>
          <button className="btn ghost" onClick={onClearCache}>
            <Icon name="refresh" size={16}/> {t("general.clear")}
          </button>
        </div>

        <div className="row">
          <button className="btn ghost" onClick={onBackup}>
            <Icon name="download" size={16}/> {t("general.backupCreate")}
          </button>
          <button className="btn outline" onClick={onRestore}>
            <Icon name="refresh" size={16}/> {t("general.backupRestore")}
          </button>
        </div>

        <div className="field">
          <label>{t("general.security")}</label>
          <small>{t("general.securityHint")}</small>
        </div>
      </section>
    </div>
  );
}
