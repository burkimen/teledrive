import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";
import { useTheme } from "../../theme";

export default function AppPanel({ engine, onSave, onClearCache, onBackup, onRestore }) {
  const { t, locale, setLocale, codes, label } = useI18n();
  const { theme, setTheme, names } = useTheme();
  const { settings, setSettings, autostart, localDir } = engine;

  const cacheGb = (settings.cache_used_bytes / 1073741824).toFixed(2);

  return (
    <section className="panel">
      <div className="card-head">
        <div>
          <h2>{t("app.title")}</h2>
          <div className="sub">{t("app.sub")}</div>
        </div>
        <button className="btn primary" onClick={onSave}>{t("app.save")}</button>
      </div>

      <div className="grid-2">
        <div className="field">
          <label>{t("app.cacheLimit")}</label>
          <input type="number" min="1" max="200" value={settings.cache_limit_gb}
                 onChange={(event) => setSettings((previous) => ({ ...previous, cache_limit_gb: event.target.value }))}/>
          <small>{t("app.cacheLimitHint")}</small>
        </div>
        <div className="field">
          <label>{t("app.scanInterval")}</label>
          <input type="number" min="1" max="1440" value={settings.sync_interval_min}
                 onChange={(event) => setSettings((previous) => ({ ...previous, sync_interval_min: event.target.value }))}/>
          <small>{t("app.scanIntervalHint")}</small>
        </div>
        <div className="field">
          <label>{t("app.theme")}</label>
          <select value={theme} onChange={(event) => setTheme(event.target.value)}>
            {names.map((name) => <option key={name} value={name}>{t("theme." + name)}</option>)}
          </select>
          <small>{t("app.themeHint")}</small>
        </div>
        <div className="field">
          <label>{t("app.language")}</label>
          <select value={locale} onChange={(event) => setLocale(event.target.value)}>
            {codes.map((code) => <option key={code} value={code}>{label(code)}</option>)}
          </select>
          <small>{t("app.languageHint")}</small>
        </div>
        <div className="field">
          <label>{t("app.autostart")}</label>
          <select value={autostart ? "1" : "0"}
                  onChange={(event) => engine.setAutostart(event.target.value === "1")}>
            <option value="0">{t("app.no")}</option>
            <option value="1">{t("app.yes")}</option>
          </select>
          <small>{t("app.autostartHint")}</small>
        </div>
      </div>

      <div className="note ok">
        <Icon name="clock" size={17}/>
        <div className="note-body">
          <strong>{t("sync.smartOn")}</strong>
          <div className="note-text">{t("sync.smartBody", { sec: 8, debounce: 6 })}</div>
        </div>
      </div>

      <div className="note ok">
        <Icon name="cloud" size={17}/>
        <div className="note-body">
          <strong>{t("app.cacheUsage", { used: cacheGb, limit: settings.cache_limit_gb })}</strong>
          <div className="note-text">{t("app.cacheDetail", { count: settings.cache_file_count, dir: localDir })}</div>
        </div>
        <button className="btn ghost" onClick={onClearCache}>
          <Icon name="refresh" size={16}/> {t("app.clear")}
        </button>
      </div>

      <div className="grid-2">
        <div className="field">
          <label>{t("app.backup")}</label>
          <div className="row">
            <button className="btn ghost" onClick={onBackup}>
              <Icon name="download" size={16}/> {t("app.backupCreate")}
            </button>
            <button className="btn outline" onClick={onRestore}>
              <Icon name="refresh" size={16}/> {t("app.backupRestore")}
            </button>
          </div>
          <small>{t("app.backupHint")}</small>
        </div>
        <div className="field">
          <label>{t("app.security")}</label>
          <small>{t("app.securityHint")}</small>
        </div>
      </div>
    </section>
  );
}
