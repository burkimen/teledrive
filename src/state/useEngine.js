import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "../i18n";

/**
 * Owns every engine-facing piece of state: session status, files, settings,
 * WinFsp readiness and mounted drives. Views receive it through props so that
 * no component talks to the backend on its own.
 */
export function useEngine() {
  const { t } = useI18n();
  const [status, setStatus] = useState({ status: "idle", logs: [], local_dir: "" });
  const [files, setFiles] = useState([]);
  const [settings, setSettings] = useState({
    cache_limit_gb: 10, sync_interval_min: 15, cache_used_bytes: 0, cache_file_count: 0,
  });
  const [winfsp, setWinfsp] = useState({ installed: false, ready: false, details: {} });
  const [drives, setDrives] = useState([]);
  const [driveError, setDriveError] = useState("");
  const [autostart, setAutostart] = useState(false);
  const [message, setMessage] = useState(null);
  const messageTimer = useRef(null);

  const notify = useCallback((tone, text) => {
    setMessage({ tone, text });
    if (messageTimer.current) clearTimeout(messageTimer.current);
    messageTimer.current = setTimeout(() => setMessage(null), 6000);
  }, []);

  const refresh = useCallback(async () => {
    try { setStatus(await invoke("status")); }
    catch (error) { notify("error", String(error)); }
  }, [notify]);

  const loadFiles = useCallback(async () => {
    try { setFiles(await invoke("list_files")); } catch { /* silent: retried on next tick */ }
  }, []);

  const loadSettings = useCallback(async () => {
    try {
      const value = await invoke("get_settings");
      setSettings(value);
      setAutostart(Boolean(value.autostart));
    } catch { /* silent */ }
  }, []);

  // Windows'a yazma: yalnız yerel state değiştirmek "hiçbir şey olmuyor"
  // görüntüsü veriyordu. Kayıt yazılamazsa seçim eski hâline döner.
  const applyAutostart = useCallback(async (enabled) => {
    setAutostart(enabled);
    try {
      await invoke("set_autostart", { enabled });
      notify("ok", t(enabled ? "app.autostartOn" : "app.autostartOff"));
    } catch (error) {
      setAutostart(!enabled);
      notify("error", String(error));
    }
  }, [notify, t]);

  const loadWinfsp = useCallback(async () => {
    try { setWinfsp(await invoke("winfsp_status")); } catch { /* silent */ }
  }, []);

  const loadDrives = useCallback(async () => {
    try {
      const value = await invoke("drive_status");
      setDrives(value.mounted || []);
      setDriveError(value.probe_error || "");
    } catch { /* silent */ }
  }, []);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 5000);
    return () => { clearInterval(timer); if (messageTimer.current) clearTimeout(messageTimer.current); };
  }, [refresh]);

  useEffect(() => { loadSettings(); }, [loadSettings]);

  useEffect(() => {
    loadWinfsp();
    const timer = setInterval(loadWinfsp, 8000);
    return () => clearInterval(timer);
  }, [loadWinfsp]);

  useEffect(() => {
    loadDrives();
    const timer = setInterval(loadDrives, 5000);
    return () => clearInterval(timer);
  }, [loadDrives]);

  useEffect(() => {
    if (status.authorized) loadFiles();
  }, [status.authorized, loadFiles]);

  const authorized = Boolean(status.authorized);
  const needsPassword = status.status === "password_needed";

  const clearFailures = useCallback(async () => {
    try {
      await invoke("clear_failures");
      await refresh();
      notify("Hata defteri temizlendi");
    } catch (error) {
      notify(String(error));
    }
  }, [refresh, notify]);

  return {
    status, files, settings, winfsp, drives, driveError, autostart, message,
    authorized, needsPassword, localDir: status.local_dir || "",
    refresh, loadFiles, loadSettings, loadWinfsp, loadDrives, notify,
    setAutostart: applyAutostart, setSettings, clearFailures,
  };
}
