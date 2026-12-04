import React from "react";
import Icon from "../components/Icon";
import StatCard from "../components/StatCard";
import AuthPanel from "./auth/AuthPanel";
import PasswordPanel from "./auth/PasswordPanel";
import SetupFlow from "./setup/SetupFlow";
import { useI18n } from "../i18n";
import { formatBytes } from "../format/bytes";

function humanDuration(seconds, t) {
  if (!seconds || seconds <= 0) return "—";
  if (seconds < 60) return t("dur.sec", { n: Math.round(seconds) });
  if (seconds < 3600) {
    const minutes = Math.floor(seconds / 60);
    const rest = Math.round(seconds % 60);
    return rest > 0 ? t("dur.minSec", { m: minutes, s: rest }) : t("dur.min", { n: minutes });
  }
  return t("dur.hour", { n: Math.round(seconds / 3600) });
}

const POLL_SECONDS = 8;
const DEBOUNCE_SECONDS = 6;

export default function OverviewView(props) {
  const { t } = useI18n();
  const { engine, auth, syncBusy, onSync, onClearFailures, booting } = props;
  const { status, files, settings, drives, authorized, needsPassword, winfsp } = engine;

  // Sürücü artık WinFsp gerektirmiyor; bağlı bir harf yeterli.
  const setupComplete = authorized && drives.length > 0;
  const transfer = status.transfer || {};
  const hasTransfer = transfer.files_total > 0 || transfer.bytes_total > 0;
  const lastSync = status.last_sync
    ? new Date(status.last_sync * 1000).toLocaleTimeString()
    : t("stat.cacheNever");

  // Motor henüz açılırken kurulum ekranı göstermek yanlış: sürücü listesi
  // boş olduğu için "WinFsp kurulu değil" gibi görünüyordu.
  if (!setupComplete && !booting) {
    return <SetupFlow {...props}/>;
  }
  if (!setupComplete) {
    return (
      <section className="card">
        <div className="transfer">
          <div className="transfer-top"><strong>{t("sync.starting")}</strong></div>
          <div className="track"><i style={{ width: "35%" }}/></div>
          <div className="hint-text">{t("sync.startingHint")}</div>
        </div>
      </section>
    );
  }

  return (
    <>
      {needsPassword
        ? <PasswordPanel auth={auth} hint={status.password_hint}/>
        : <AuthPanel auth={auth} authorized={authorized} onSync={onSync} syncBusy={syncBusy}/>}

      {!booting && status.last_sync_error && (
        <div className="note err">
          <Icon name="alert" size={18}/>
          <div className="note-body">
            <strong>{t("sync.lastError")}</strong>
            <div className="note-text">{status.last_sync_error}</div>
          </div>
          <button className="btn ghost" onClick={onSync} disabled={syncBusy || !authorized}>
            {t("sync.retry")}
          </button>
        </div>
      )}

      {hasTransfer && (
        <section className="card">
          <div className="transfer">
            <div className="transfer-top">
              <strong>{t("sync.transferTitle")}</strong>
              <span>{t("sync.transferFiles", {
                pct: transfer.percent || 0,
                done: transfer.files_done || 0,
                total: transfer.files_total || 0,
              })}</span>
            </div>
            <div className="track"><i style={{ width: (transfer.percent || 0) + "%" }}/></div>
            <div className="hint-text">
              {t("sync.transferBytes", {
                active: transfer.active || t("common.none"),
                done: formatBytes(transfer.bytes_done),
                total: formatBytes(transfer.bytes_total),
                pct: transfer.byte_percent || 0,
              })}
            </div>
            {transfer.bytes_per_sec > 0 && (
              <div className="hint-text dim">
                {t("sync.speed", {
                  rate: formatBytes(transfer.bytes_per_sec),
                  eta: humanDuration(transfer.eta_secs, t),
                })}
              </div>
            )}
          </div>
        </section>
      )}

      {(status.failed_count || 0) > 0 && (
        <section className="card fail-card">
          <div className="card-head">
            <div>
              <h2>{t("fail.title")}</h2>
              <p className="card-sub">{t("fail.note", { count: status.failed_count })}</p>
            </div>
            <div className="row">
              <button className="btn ghost" onClick={onSync} disabled={syncBusy || !authorized}>
                {t("fail.retryNow")}
              </button>
              <button className="btn ghost" onClick={onClearFailures}>{t("fail.clear")}</button>
            </div>
          </div>
          <ul className="fail-list">
            {(status.failed || []).slice(0, 6).map((item, index) => (
              <li key={`${item.path}-${index}`}>
                <span className="mono">{item.path}</span>
                <span className="fail-error">{item.error}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <div className="stat-grid">
        <StatCard label={t("stat.status")} value={authorized ? t("stat.statusActive") : t("stat.statusIdle")}
                  valueClass={authorized ? "green" : "dim"} note={t("stat.statusNote")}/>
        <StatCard label={t("stat.files")} value={files.length} note={t("stat.filesNote")}/>
        <StatCard label={t("stat.storage")}
                  value={formatBytes(status.storage_bytes || 0)}
                  note={t("stat.storageNote", { count: status.storage_files || 0 })}/>
        <StatCard label={t("stat.cache")}
                  value={`${(settings.cache_used_bytes / 1073741824).toFixed(2)} GB`}
                  note={t("stat.cacheNote", { count: settings.cache_file_count, time: lastSync })}/>
        <StatCard label={t("stat.drive")} value={drives.length ? drives.join(", ") : t("stat.driveNone")}
                  valueClass={drives.length ? "green" : "dim"} note={t("stat.driveNote")}/>
      </div>

      <div className="note ok">
        <Icon name="shield" size={18}/>
        <span>{t("sync.localWatched", { sec: POLL_SECONDS, debounce: DEBOUNCE_SECONDS })}</span>
      </div>
    </>
  );
}
