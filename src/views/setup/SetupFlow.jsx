import React from "react";
import Icon from "../../components/Icon";
import AuthPanel from "../auth/AuthPanel";
import PasswordPanel from "../auth/PasswordPanel";
import { useI18n } from "../../i18n";

const LETTERS = ["T", "Z", "Y", "X", "W"];

/**
 * Progressive onboarding. One screen, three gates: session, driver, mount.
 * Nothing else in Settings is reachable until these pass, which keeps the
 * first run from showing controls that cannot work yet.
 */
export default function SetupFlow(props) {
  const { t } = useI18n();
  const { engine, auth, letter, setLetter, onMount, onInstall, onRecheck,
          syncBusy, onSync, busy } = props;
  const { authorized, needsPassword, winfsp, drives } = engine;
  const ready = Boolean(winfsp?.ready);
  const mounted = drives.length > 0;

  const stage = !authorized ? 1 : !ready ? 2 : !mounted ? 3 : 4;
  const total = 3;

  return (
    <div className="setup">
      <div className="setup-steps">
        <StepDot index={1} active={stage === 1} done={stage > 1} label={t("setup.connect.title")}/>
        <span className={"setup-line" + (stage > 1 ? " done" : "")}/>
        <StepDot index={2} active={stage === 2} done={stage > 2} label={t("setup.winfsp.title")}/>
        <span className={"setup-line" + (stage > 2 ? " done" : "")}/>
        <StepDot index={3} active={stage === 3} done={stage > 3} label={t("setup.mount.title")}/>
      </div>

      {stage === 1 && !needsPassword && (
        <AuthPanel auth={auth} authorized={false} onSync={onSync} syncBusy={syncBusy} compact/>
      )}

      {stage === 1 && needsPassword && (
        <PasswordPanel auth={auth} hint={engine.status.password_hint}/>
      )}

      {stage === 2 && (
        <section className="panel">
          <div className="card-head">
            <div>
              <h2>{t("setup.winfsp.title")}</h2>
              <div className="sub">{t("setup.winfsp.desc")}</div>
            </div>
            <span className={"pill " + (ready ? "ok" : "warn")}>
              {ready ? t("setup.winfsp.found") : t("setup.winfsp.missing")}
            </span>
          </div>

          <div className={"wf " + (ready ? "ok" : "bad")}>
            <div className="wf-ico"><Icon name={ready ? "check" : "alert"} size={22}/></div>
            <div className="wf-body">
              <strong>{ready ? t("setup.winfsp.found") : t("setup.winfsp.missing")}</strong>
              <p>{t("setup.winfsp.installHint")}</p>
              <small>
                Registry {winfsp?.details?.registry ? "✓" : "✗"} · DLL {winfsp?.details?.driver_dll ? "✓" : "✗"} · Launcher {winfsp?.details?.launcher ? "✓" : "✗"} · Service {winfsp?.details?.service ? "✓" : "✗"}
              </small>
            </div>
            <div className="row">
              <button className="btn primary" onClick={onInstall} disabled={busy}>
                <Icon name="download" size={16}/> {t("setup.winfsp.install")}
              </button>
              <button className="btn ghost" onClick={onRecheck}>
                <Icon name="refresh" size={16}/> {t("setup.winfsp.recheck")}
              </button>
            </div>
          </div>
        </section>
      )}

      {stage === 3 && (
        <section className="panel">
          <div className="card-head">
            <div>
              <h2>{t("setup.mount.title")}</h2>
              <div className="sub">{t("setup.mount.desc")}</div>
            </div>
            <span className="pill ok">{t("setup.winfsp.found")}</span>
          </div>

          <div className="grid-2">
            <div className="field">
              <label>{t("setup.mount.letter")}</label>
              <select value={letter} onChange={(event) => setLetter(event.target.value)}>
                {LETTERS.map((value) => <option key={value} value={value}>{value}:</option>)}
              </select>
              <small>{t("drive.letterHint")}</small>
            </div>
            <div className="field">
              <label>{t("drive.localDir")}</label>
              <div className="pathbox"><span>{engine.localDir}</span></div>
              <small>{t("drive.localDirHint")}</small>
            </div>
          </div>

          <div className="row">
            <button className="btn primary lg" onClick={onMount} disabled={busy}>
              <Icon name="link" size={18}/> {busy ? t("setup.mount.busy") : t("setup.mount.connect")}
            </button>
          </div>
        </section>
      )}
    </div>
  );
}

function StepDot({ index, active, done, label }) {
  return (
    <div className={"setup-step" + (active ? " active" : "") + (done ? " done" : "")}>
      <span className="setup-num">{done ? <Icon name="check" size={13}/> : index}</span>
      <span className="setup-label">{label}</span>
    </div>
  );
}
