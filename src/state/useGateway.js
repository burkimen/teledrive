import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

const POLL_MS = 5000;

/**
 * Watches the background engine. The shell keeps working when the gateway is
 * down, but nothing syncs and no drive exists, so the state must be visible.
 */
export function useGateway() {
  const [state, setState] = useState({ running: false, port: 0, label: "stopped" });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const wasRunning = useRef(false);
  const autoTries = useRef(0);

  const refresh = useCallback(async () => {
    try { setState(await invoke("gateway_state")); } catch { /* keep last known */ }
  }, []);

  const start = useCallback(async () => {
    setBusy(true);
    setError("");
    try {
      await invoke("gateway_start");
      await refresh();
    } catch (problem) {
      setError(String(problem));
    } finally {
      setBusy(false);
    }
  }, [refresh]);

  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, POLL_MS);
    return () => clearInterval(timer);
  }, [refresh]);

  // Watchdog: if the engine was alive and stops answering, bring it back.
  // Three attempts with a widening gap, then leave it to the user.
  useEffect(() => {
    if (state.running) {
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

  return { gateway: state, gatewayBusy: busy, gatewayError: error, startGateway: start, refreshGateway: refresh };
}
