import { useCallback, useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";

const POLL_MS = 8000;
const DEBOUNCE_MS = 6000;

/**
 * Smart synchronization. The backend returns a cheap fingerprint of the local
 * folder (file count, total bytes, newest modification time). Polling that
 * fingerprint avoids a file-system watcher, and the debounce keeps a bulk copy
 * of many files from starting one sync run per file.
 */
export function useSmartSync({ enabled, intervalMinutes, onSynced, onError }) {
  const fingerprint = useRef(null);
  const debounceTimer = useRef(null);
  const running = useRef(false);

  const runSync = useCallback(async () => {
    if (!enabled || running.current) return null;
    running.current = true;
    try {
      const result = await invoke("sync_all");
      onSynced?.(result);
      return result;
    } catch (error) {
      onError?.(String(error));
      return null;
    } finally {
      running.current = false;
    }
  }, [enabled, onSynced, onError]);

  useEffect(() => {
    if (!enabled) { fingerprint.current = null; return; }
    let stopped = false;

    const poll = async () => {
      if (stopped || running.current) return;
      try {
        const fp = await invoke("local_fingerprint");
        const key = `${fp.count}|${fp.bytes}|${fp.newest}`;
        if (fingerprint.current === null) { fingerprint.current = key; return; }
        if (fingerprint.current !== key) {
          fingerprint.current = key;
          if (debounceTimer.current) clearTimeout(debounceTimer.current);
          debounceTimer.current = setTimeout(() => { runSync(); }, DEBOUNCE_MS);
        }
      } catch { /* engine may be restarting */ }
    };

    const timer = setInterval(poll, POLL_MS);
    poll();
    return () => {
      stopped = true;
      clearInterval(timer);
      if (debounceTimer.current) clearTimeout(debounceTimer.current);
    };
  }, [enabled, runSync]);

  useEffect(() => {
    if (!enabled) return;
    const minutes = Math.min(1440, Math.max(1, Number(intervalMinutes) || 15));
    const timer = setInterval(() => { runSync(); }, minutes * 60000);
    return () => clearInterval(timer);
  }, [enabled, intervalMinutes, runSync]);

  return { runSync };
}
