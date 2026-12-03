import { useCallback, useEffect, useState } from "react";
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

  return { gateway: state, gatewayBusy: busy, gatewayError: error, startGateway: start, refreshGateway: refresh };
}
