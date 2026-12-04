import React, { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Sidebar from "./components/Sidebar";
import Topbar from "./components/Topbar";
import Toast from "./components/Toast";
import GatewayBanner from "./components/GatewayBanner";
import Modal from "./components/Modal";
import OverviewView from "./views/OverviewView";
import FilesView from "./views/FilesView";
import SettingsView from "./views/SettingsView";
import { useEngine } from "./state/useEngine";
import { useQrAuth } from "./state/useQrAuth";
import { useSmartSync } from "./state/useSmartSync";
import { useGateway } from "./state/useGateway";
import { useUpdate } from "./state/useUpdate";
import UpdatePill from "./components/UpdatePill";
import { useI18n } from "./i18n";

const EMPTY_ARRAY = [];

export default function App() {
  const { t } = useI18n();
  const engine = useEngine();
  const { gateway, gatewayBusy, gatewayError, gatewayBooting, startGateway } = useGateway();
  const { update, updateBusy, checkUpdate, installUpdate } = useUpdate();
  const [settingsTab, setSettingsTab] = useState("general");
  const [tab, setTab] = useState("overview");
  const [letter, setLetter] = useState("T");
  const [busy, setBusy] = useState("");
  const [modal, setModal] = useState(null);

  const auth = useQrAuth({
    authorized: engine.authorized,
    needsPassword: engine.needsPassword,
    onChanged: engine.refresh,
    notify: engine.notify,
    t,
  });

  const handleSynced = useCallback((result) => {
    engine.loadFiles();
    if (!result) return;
    if (result.error) engine.notify("error", result.error);
    else if ((result.uploaded || 0) + (result.downloaded || 0) > 0) {
      engine.notify("ok", t("msg.syncDone", { uploaded: result.uploaded, downloaded: result.downloaded }));
    }
  }, [engine, t]);

  const { runSync } = useSmartSync({
    enabled: engine.authorized,
    intervalMinutes: engine.settings.sync_interval_min,
    onSynced: handleSynced,
    onError: (message) => engine.notify("error", message),
  });

  const manualSync = useCallback(async () => {
    setBusy("sync");
    await runSync();
    setBusy("");
  }, [runSync]);

  const askLogout = () => setModal("logout");
  const performLogout = async () => {
    setBusy("logout");
    try {
      await invoke("logout");
      auth.reset();
      setModal(null);
      await engine.refresh();
      engine.notify("info", t("logout.done"));
    } catch (error) {
      setModal(null);
      engine.notify("error", String(error));
    } finally { setBusy(""); }
  };

  const performDelete = async () => {
    const file = modal?.file;
    if (!file) return;
    setBusy("delete");
    try {
      await invoke("delete_file", { id: file.id, name: file.name });
      setModal(null);
      engine.notify("ok", t("files.deleted", { name: file.name }));
      await engine.loadFiles();
      await engine.loadSettings();
    } catch (error) {
      setModal(null);
      engine.notify("error", String(error));
    } finally { setBusy(""); }
  };

  const downloadFile = async (file) => {
    try {
      const path = await invoke("download", { id: file.id, name: file.name });
      engine.notify("ok", t("files.downloaded", { path }));
    } catch (error) { engine.notify("error", String(error)); }
  };

  const mountDrive = async () => {
    setBusy("mount");
    try {
      await invoke("mount", { letter });
      engine.notify("ok", t("drive.mounted", { letter }));
      await engine.refresh();
    } catch (error) { engine.notify("error", String(error)); }
    finally { setBusy(""); }
  };

  const unmountDrive = async () => {
    setBusy("mount");
    try {
      await invoke("unmount", { letter });
      engine.notify("info", t("drive.unmounted", { letter }));
      await engine.refresh();
    } catch (error) { engine.notify("error", String(error)); }
    finally { setBusy(""); }
  };

  const installWinfsp = async () => {
    setBusy("winfsp");
    try {
      await invoke("winfsp_install");
      engine.notify("ok", t("drive.installed"));
      await engine.loadWinfsp();
    } catch (error) { engine.notify("error", String(error)); }
    finally { setBusy(""); }
  };

  const saveSettings = async () => {
    try {
      // Tauri v2 komut argümanlarını camelCase bekler; snake_case gönderince
      // çağrı sessizce reddediliyor ve "Kaydet" hiçbir şey yapmıyor görünüyordu.
      await invoke("set_settings", {
        cacheLimitGb: Number(engine.settings.cache_limit_gb),
        syncIntervalMin: Number(engine.settings.sync_interval_min),
      });
      engine.notify("ok", t("app.saved"));
      await engine.loadSettings();
      await engine.refresh();
      return true;
    } catch (error) { engine.notify("error", String(error)); return false; }
  };

  const clearCache = async () => {
    try {
      const result = await invoke("cleanup_cache");
      engine.notify("ok", t("app.cacheCleared", {
        count: result.removed,
        size: (result.freed_bytes / 1073741824).toFixed(2),
      }));
      await engine.loadSettings();
    } catch (error) { engine.notify("error", String(error)); }
  };

  const backupSettings = async () => {
    try {
      const path = await invoke("backup_settings");
      engine.notify("ok", t("app.backupDone", { path }));
    } catch (error) { engine.notify("error", String(error)); }
  };

  const restoreSettings = async () => {
    try {
      const value = await invoke("restore_settings");
      engine.setSettings((previous) => ({
        ...previous,
        cache_limit_gb: value.cache_limit_gb,
        sync_interval_min: value.sync_interval_min,
      }));
      engine.notify("ok", t("app.restoreDone", { limit: value.cache_limit_gb, interval: value.sync_interval_min }));
      await engine.loadSettings();
      await engine.refresh();
    } catch (error) { engine.notify("error", String(error)); }
  };

  const openFolder = async () => {
    try { await invoke("open_folder"); } catch (error) { engine.notify("error", String(error)); }
  };

  const toggleAutostart = async (value) => {
    try {
      await invoke("set_autostart", { enabled: value });
      engine.setAutostart(value);
      engine.notify("ok", value ? t("app.autostartOn") : t("app.autostartOff"));
    } catch (error) { engine.notify("error", String(error)); }
  };

  const drives = engine.drives ?? EMPTY_ARRAY;

  return (
    <div className="shell">
      <Sidebar tab={tab} onTab={setTab} authorized={engine.authorized} version={update.current}
               authError={engine.status.auth_check === "error"}/>

      <main className="main">
        <Topbar
          title={t("page." + tab)}
          subtitle={t("page." + tab + "Sub")}
          action={null}
        />

        <GatewayBanner gateway={gateway} busy={gatewayBusy} error={gatewayError} booting={gatewayBooting} onStart={startGateway}/>

        {/* Açılışta motor henüz yokken gelen bağlantı hataları kullanıcıya
            gösterilmez: birkaç saniye sonra kendiliğinden düzeliyor. */}
        <Toast message={gatewayBooting ? null : engine.message}/>

        <UpdatePill update={update} onInstall={installUpdate}
                    onOpenAbout={() => { setSettingsTab("about"); setTab("settings"); }}/>

        {tab === "overview" && (
          <OverviewView engine={engine} auth={auth} syncBusy={busy === "sync"}
                        onSync={manualSync} onClearFailures={engine.clearFailures}
                        letter={letter} setLetter={setLetter}
                        onMount={mountDrive} onInstall={installWinfsp}
                        onRecheck={engine.loadWinfsp} busy={busy === "mount" || busy === "winfsp"}
                         booting={gatewayBooting}/>
        )}

        {tab === "files" && (
          <FilesView engine={engine} onDownload={downloadFile}
                     onDelete={(file) => setModal({ kind: "delete", file })}/>
        )}

        {tab === "settings" && (
          <SettingsView
            engine={engine} auth={auth} busy={busy} letter={letter} setLetter={setLetter}
            onAskLogout={askLogout} onGoOverview={() => setTab("overview")}
            onMount={mountDrive} onUnmount={unmountDrive} onInstall={installWinfsp}
            onRecheck={engine.loadWinfsp}
            onOpenFolder={openFolder} onSave={saveSettings} onClearCache={clearCache}
            onBackup={backupSettings} onRestore={restoreSettings}
            onSetAutostart={toggleAutostart}
            gateway={gateway} gatewayBusy={gatewayBusy} gatewayError={gatewayError}
            onStartGateway={startGateway} startTab={settingsTab}
            update={update} updateBusy={updateBusy}
            onCheckUpdate={checkUpdate} onInstallUpdate={installUpdate}
          />
        )}

        <Modal
          open={modal === "logout"}
          title={t("logout.title")}
          tone="danger"
          confirmLabel={t("logout.confirm")}
          busy={busy === "logout"}
          onConfirm={performLogout}
          onCancel={() => setModal(null)}
        >
          <p>{t("logout.body")}</p>
          {drives.length > 0 && (
            <div className="note warn">
              <span>
                <strong>{t("logout.driveBody", { drives: drives.join(", ") })}</strong>{" "}
                {t("logout.driveBody2")}
              </span>
            </div>
          )}
        </Modal>

        <Modal
          open={modal?.kind === "delete"}
          title={t("delete.title")}
          tone="danger"
          confirmLabel={t("delete.confirm")}
          busy={busy === "delete"}
          onConfirm={performDelete}
          onCancel={() => setModal(null)}
        >
          <p>{t("delete.body", { name: modal?.file?.name })}</p>
        </Modal>
      </main>
    </div>
  );
}
