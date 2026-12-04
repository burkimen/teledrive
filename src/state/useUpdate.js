import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

const CHECK_EVERY_MS = 30 * 60 * 1000;
const POLL_MS = 2000;

/**
 * Güncelleme durumunu izler. Kontrol arka planda kendiliğinden yapılır;
 * kullanıcı hiçbir şey yapmasa da yeni sürüm indirilmiş olur.
 */
export function useUpdate() {
  const [state, setState] = useState({ current: "", latest: "", ready: false, downloading: false, progress: 0, total: 0, error: "" });
  const [busy, setBusy] = useState(false);
  const started = useRef(false);

  const refresh = useCallback(async () => {
    try { setState(await invoke("update_status")); } catch { /* motor kapalı olabilir */ }
  }, []);

  const check = useCallback(async () => {
    setBusy(true);
    try {
      setState(await invoke("update_check"));
    } catch (problem) {
      setState((prev) => ({ ...prev, error: String(problem) }));
    } finally {
      setBusy(false);
    }
  }, []);

  const install = useCallback(async () => {
    try {
      await invoke("update_install");
    } catch (problem) {
      setState((prev) => ({ ...prev, error: String(problem) }));
    }
  }, []);

  useEffect(() => {
    refresh();
    if (!started.current) {
      started.current = true;
      check();
    }
    const timer = setInterval(refresh, POLL_MS);
    const checkTimer = setInterval(check, CHECK_EVERY_MS);
    return () => { clearInterval(timer); clearInterval(checkTimer); };
  }, [refresh, check]);

  return { update: state, updateBusy: busy, checkUpdate: check, installUpdate: install };
}
