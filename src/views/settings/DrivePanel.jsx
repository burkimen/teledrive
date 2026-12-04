import React from "react";
import Icon from "../../components/Icon";
import { useI18n } from "../../i18n";

const LETTERS = ["T", "Z", "Y", "X", "W"];

export default function DrivePanel({ engine, letter, setLetter, onMount, onUnmount, onInstall, onOpenFolder, busy }) {
  const { t } = useI18n();
  const { winfsp, drives, driveError, localDir } = engine;
  const ready = Boolean(winfsp.ready);
  const details = winfsp.details || {};
  const mark = (value) => (value ? "✓" : "✗");
  // Bağlıyken "bağla" düğmesi tıklanabilir kalmamalı: aynı harfe ikinci kez
  // bağlanma denemesi kafa karıştırıyor ve gereksiz.
  const mounted = drives.length > 0;

  return (
    <div className="stack">
      <section className="panel">
        <div className="card-head">
          <div>
            <h2>{t("drive.title")}</h2>
            <div className="sub">{t("drive.sub")}</div>
          </div>
          <span className={"pill " + (ready ? "ok" : "warn")}>
            {ready ? t("drive.ready") : t("drive.notReady")}
          </span>
        </div>

        <div className={"wf " + (ready ? "ok" : "bad")}>
          <div className="wf-ico"><Icon name={ready ? "check" : "alert"} size={22}/></div>
          <div className="wf-body">
            <strong>
              {ready ? t("drive.loaded") : winfsp.installed ? t("drive.serviceDown") : t("drive.missing")}
            </strong>
            <p>{ready ? t("drive.loadedBody") : t("drive.missingBody")}</p>
            <small>
              Registry {mark(details.registry)} · DLL {mark(details.driver_dll)} · Launcher {mark(details.launcher)} · Service {mark(details.service)}
            </small>
          </div>
          {!ready && (
            <button className="btn primary" onClick={onInstall} disabled={busy}>
              <Icon name="download" size={16}/> {t("drive.install")}
            </button>
          )}
        </div>
      </section>

      <section className="panel">
        <div className="card-head">
          <div>
            <h2>{t("drive.configTitle")}</h2>
            <div className="sub">
              {mounted
                ? t("drive.mountedList", { list: drives.join(", ") })
                : t("drive.noneMounted")}
            </div>
          </div>
        </div>

        {driveError && (
          <div className="note warn">
            <Icon name="alert" size={17}/>
            <span>{t("drive.probeError", { error: driveError })}</span>
          </div>
        )}

        <div className="grid-2">
          <div className="field">
            <label>{t("drive.letter")}</label>
            <select value={letter} disabled={mounted}
                    onChange={(event) => setLetter(event.target.value)}>
              {LETTERS.map((value) => <option key={value} value={value}>{value}:</option>)}
            </select>
            <small>{t("drive.letterHint")}</small>
          </div>
          <div className="field">
            <label>{t("drive.localDir")}</label>
            <div className="pathbox">
              <span title={localDir}>{localDir}</span>
              <button onClick={onOpenFolder}>{t("drive.open")}</button>
            </div>
            <small>{t("drive.localDirHint")}</small>
          </div>
        </div>

        <div className="row">
          <button className="btn primary" onClick={onMount} disabled={busy || !ready || mounted}>
            <Icon name="link" size={16}/> {mounted ? t("drive.mounted") : t("drive.mount")}
          </button>
          <button className="btn danger" onClick={onUnmount} disabled={busy || !ready || !mounted}>
            <Icon name="logout" size={16}/> {t("drive.unmount")}
          </button>
        </div>

        <div className="note warn">
          <Icon name="alert" size={17}/>
          <span>{t("drive.note")}</span>
        </div>
      </section>
    </div>
  );
}
