import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * QR and phone sign-in, including the two-step password step that Telegram
 * requires after a QR approval. Kept apart from the engine state so the
 * overview view stays a presentation layer.
 */
export function useQrAuth({ authorized, needsPassword, onChanged, notify, t }) {
  const [qr, setQr] = useState("");
  const [qrGeneration, setQrGeneration] = useState(0);
  const [qrExpiresIn, setQrExpiresIn] = useState(0);
  const [mode, setMode] = useState("qr");
  const [phone, setPhone] = useState("+90");
  const [code, setCode] = useState("");
  const [phoneSent, setPhoneSent] = useState(false);
  const [password, setPassword] = useState("");
  const [tfaError, setTfaError] = useState("");
  const [busy, setBusy] = useState("");
  const refreshBusy = useRef(false);
  const bootBusy = useRef(false);

  const applyQr = useCallback((raw) => {
    if (!raw || raw === "already") return;
    try {
      const parsed = JSON.parse(raw);
      if (parsed?.image) {
        setQr(parsed.image);
        setQrGeneration(parsed.generation || 0);
        setQrExpiresIn(parsed.expires_in || 0);
        return;
      }
    } catch { /* legacy plain payload */ }
    setQr(raw);
  }, []);

  const startQr = useCallback(async () => {
    setBusy("qr");
    try { applyQr(await invoke("qr_start")); await onChanged(); }
    catch (error) { notify("error", String(error)); }
    finally { setBusy(""); }
  }, [applyQr, onChanged, notify]);

  const confirmQr = useCallback(async () => {
    setBusy("qr");
    try {
      const result = await invoke("qr_confirm", { generation: qrGeneration });
      if (result === "authorized") notify("ok", t("msg.qrAuthorized"));
      else if (result === "waiting_scan") notify("info", t("msg.qrWaiting"));
      else if (result === "password_needed") notify("info", t("msg.qrPassword"));
      else if (result === "2fa_phone_required") { notify("info", t("msg.qrSwitchPhone")); setMode("phone"); }
      await onChanged();
    } catch (error) { notify("error", String(error)); }
    finally { setBusy(""); }
  }, [qrGeneration, notify, onChanged, t]);

  const sendCode = useCallback(async () => {
    setBusy("phone");
    try { await invoke("phone_start", { phone }); setPhoneSent(true); notify("info", t("msg.phoneSent")); await onChanged(); }
    catch (error) { notify("error", String(error)); }
    finally { setBusy(""); }
  }, [phone, notify, onChanged, t]);

  const confirmCode = useCallback(async () => {
    setBusy("phone");
    try {
      const result = await invoke("phone_confirm", { code });
      if (result === "authorized") notify("ok", t("msg.phoneAuthorized"));
      await onChanged();
    } catch (error) { notify("error", String(error)); }
    finally { setBusy(""); }
  }, [code, notify, onChanged, t]);

  const confirmPassword = useCallback(async () => {
    if (!password.trim()) { setTfaError(t("tfa.empty")); return; }
    setBusy("2fa");
    setTfaError("");
    try {
      const result = await invoke("password_confirm", { password });
      if (result === "authorized") { setPassword(""); notify("ok", t("msg.tfaOk")); }
      await onChanged();
    } catch (error) {
      setTfaError(String(error));
      setPassword("");
      await onChanged();
    } finally { setBusy(""); }
  }, [password, notify, onChanged, t]);

  const reset = useCallback(() => {
    setQr(""); setQrGeneration(0); setQrExpiresIn(0);
    setPassword(""); setTfaError(""); setPhoneSent(false); setCode("");
  }, []);

  // First QR as soon as the app knows it is not signed in.
  useEffect(() => {
    if (authorized || needsPassword) return;
    if (qr || bootBusy.current) return;
    bootBusy.current = true;
    (async () => {
      try { applyQr(await invoke("qr_start")); await onChanged(); } catch { /* retried later */ }
      bootBusy.current = false;
    })();
  }, [authorized, needsPassword, qr, applyQr, onChanged]);

  // Local countdown; refresh once when it reaches zero (no backend spam).
  useEffect(() => {
    if (authorized || needsPassword || !qr) return undefined;
    const timer = setInterval(() => {
      setQrExpiresIn((previous) => {
        if (previous <= 1) {
          if (!refreshBusy.current) {
            refreshBusy.current = true;
            invoke("qr_start").then(applyQr).catch(() => {}).finally(() => { refreshBusy.current = false; });
          }
          return 0;
        }
        return previous - 1;
      });
    }, 1000);
    return () => clearInterval(timer);
  }, [authorized, needsPassword, qr, applyQr]);

  return {
    qr, qrExpiresIn, mode, setMode, phone, setPhone, code, setCode, phoneSent,
    password, setPassword, tfaError, busy,
    startQr, confirmQr, sendCode, confirmCode, confirmPassword, reset,
  };
}
