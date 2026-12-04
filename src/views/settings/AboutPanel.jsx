import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";
import { PROJECT } from "../../about";
import { formatBytes } from "../../format/bytes";

/**
 * Hakkında: sürüm, güncellik ve proje bağlantıları tek yerde.
 * Güncelleme akışı buradan elle de yürütülebilir; kenar çubuğundaki küçük
 * gösterge aynı durumu okur.
 */
export default function AboutPanel({ update, updateBusy, onCheck, onInstall, identity }) {
  const { t } = useI18n();
  // Sürümün tek kaynağı motor: `update_status`. Kopya bir sabit tutulmaz.
  const version = update.current || "";
  const ready = update.ready;
  const hasNew = Boolean(update.latest);

  const status = () => {
    if (updateBusy) return t("about.checking");
    if (update.downloading) {
      const pct = update.total ? Math.round((update.progress / update.total) * 100) : 0;
      return t("about.downloading", { pct });
    }
    if (ready) return t("about.ready", { version: update.latest });
    if (hasNew) return t("about.available", { version: update.latest });
    if (update.error) return update.error;
    return t("about.upToDate");
  };

  return (
    <section className="panel">
      <div className="about-head">
        <div className="brand-mark large"><img src="./logo.png" alt="" width="44" height="44"/></div>
        <div>
          <h2 className="about-title">{PROJECT.name}</h2>
          <p className="card-sub">{PROJECT.tagline}</p>
        </div>
        <span className="pill">v{version || "—"}</span>
      </div>

      <div className={"about-status" + (update.error ? " bad" : ready ? " good" : "")}>
        <Icon name={update.error ? "alert" : ready ? "check" : "refresh"} size={18}/>
        <div className="about-status-body">
          <strong>{status()}</strong>
          {update.downloading && update.total > 0 && (
            <span className="hint-text">
              {formatBytes(update.progress)} / {formatBytes(update.total)}
            </span>
          )}
        </div>
        <div className="row">
          <button className={"btn ghost" + (updateBusy ? " is-spinning" : "")} onClick={onCheck} disabled={updateBusy || update.downloading}>
            <Icon name="refresh" size={15}/> {updateBusy ? t("about.checking") : t("about.check")}
          </button>
          {ready && (
            <button className="btn primary" onClick={onInstall}>
              <Icon name="download" size={15}/> {t("about.install")}
            </button>
          )}
        </div>
      </div>

      {ready && <p className="hint-text">{t("about.installNote")}</p>}

      {update.checked_at > 0 && !update.error && (
        <p className="hint-text dim">
          {t("about.checkedAt", { time: new Date(update.checked_at * 1000).toLocaleTimeString() })}
        </p>
      )}

      <div className="about-grid">
        <div className="about-cell">
          <span className="about-label">{t("about.owner")}</span>
          <a href={PROJECT.ownerUrl} target="_blank" rel="noreferrer">
            {PROJECT.owner} · {PROJECT.ownerHandle}
          </a>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.repo")}</span>
          <a href={PROJECT.repoUrl} target="_blank" rel="noreferrer">{PROJECT.repo}</a>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.licence")}</span>
          <a href={PROJECT.licenceUrl} target="_blank" rel="noreferrer">{PROJECT.licence}</a>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.releases")}</span>
          <a href={PROJECT.releasesUrl} target="_blank" rel="noreferrer">{t("about.openReleases")}</a>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.issues")}</span>
          <a href={PROJECT.issuesUrl} target="_blank" rel="noreferrer">{t("about.reportIssue")}</a>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.identity")}</span>
          <span className="mono">{identity || "—"}</span>
        </div>
        <div className="about-cell">
          <span className="about-label">{t("about.stack")}</span>
          <span className="mono">{PROJECT.stack.join(" · ")}</span>
        </div>
      </div>

      <p className="hint-text dim">{t("about.note")}</p>
    </section>
  );
}
