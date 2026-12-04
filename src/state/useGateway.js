import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useI18n } from "../i18n";

const POLL_MS = 5000;

/**
 * Watches the background engine. The shell keeps working when the gateway is
 * down, but nothing syncs and no drive exists, so the state must be visible.
 */
export function useGateway() {
  const { t } = useI18n();
  // Ref keeps `start` stable; a changing `t` identity would restart the watchdog.
  const text = useRef(t);
  text.current = t;
  const [state, setState] = useState({ running: false, port: 0, label: "stopped" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  // Motor açılışta ~14 sn sürebiliyor; o arada kırmızı hata göstermek
  // yanlış alarm: kullanıcı bozuldu sanıyor. Bu bayrak "başlıyor" der.
  const [booting, setBooting] = useState(true);
  const wasRunning = useRef(false);
  const autoTries = useRef(0);

  const refresh = useCallback(async () => {
    try { setState(await invoke("gateway_state")); } catch { /* keep last known */ }
  }, []);

  const start = useCallback(async () => {
    setBusy(true);
    setError("");
    try {
      // Without a deadline a hung spawn leaves the button on "Başlatılıyor..."
      // forever and the user has no way back.
      await Promise.race([
        invoke("gateway_start"),
        new Promise((_, reject) => setTimeout(() => reject(new Error(text.current("gateway.startTimeout"))), 25000)),
      ]);
      await refresh();
    } catch (problem) {
      setError(String(problem));
    } finally {
      setBusy(false);
    }
  }, [refresh]);

  useEffect(() => {
    refresh();
    const boot = setTimeout(() => setBooting(false), 20000);
    const timer = setInterval(refresh, POLL_MS);
    return () => { clearTimeout(boot); clearInterval(timer); };
  }, [refresh]);

  // Watchdog: if the engine was alive and stops answering, bring it back.
  // Three attempts with a widening gap, then leave it to the user.
  useEffect(() => {
    if (state.running) {
      setBooting(false);
      wasRunning.current = true;
      autoTries.current = 0;
      return undefined;
    }
    if (!wasRunning.current || autoTries.current >= 3 || busy) return undefined;
    autoTries.current += 1;
    const delay = 2000 * autoTries.current;
    const timer = setTimeout(() => { start(); }, delay);
    return () => clearTimeout(timer);
  }, [state.running, busy, start]);

  return { gateway: state, gatewayBusy: busy, gatewayError: error, gatewayBooting: booting, startGateway: start, refreshGateway: refresh };
}
