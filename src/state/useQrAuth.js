import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";

// Onayı kaçırmamak için sık yokla: QR token'ı 30 saniye yaşar.
const AUTO_PROBE_MS = 2000;

/**
 * QR and phone sign-in. After the QR is shown the app probes Telegram on its
 * own every few seconds, so the user only scans and waits. Manual confirm is
 * kept as a fallback when the automatic probe cannot reach the network.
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
  const [probing, setProbing] = useState(false);
  const refreshBusy = useRef(false);
  const bootBusy = useRef(false);
  const probeBusy = useRef(false);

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
    if (refreshBusy.current) return;
    refreshBusy.current = true;
    setBusy("qr");
    try { applyQr(await invoke("qr_start")); await onChanged(); }
    catch (error) { notify("error", String(error)); }
    finally { setBusy(""); refreshBusy.current = false; }
  }, [applyQr, onChanged, notify]);

  const confirmQr = useCallback(async (silent = false) => {
    if (!silent) setBusy("qr");
    try {
      const result = await invoke("qr_confirm", { generation: qrGeneration });
      if (result === "authorized") notify("ok", t("msg.qrAuthorized"));
      else if (result === "password_needed") notify("info", t("msg.qrPassword"));
      else if (result === "2fa_phone_required") { notify("info", t("msg.qrSwitchPhone")); setMode("phone"); }
      else if (result === "waiting_scan" && !silent) notify("info", t("msg.qrWaiting"));
      await onChanged();
      return result;
    } catch (error) {
      if (!silent) notify("error", String(error));
      return null;
    } finally {
      if (!silent) setBusy("");
    }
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
  // Açılışta QR kendiliğinden gelir: motor hazır olana kadar denenir.
  // Kullanıcı "Yeni QR üret" düğmesine basmak zorunda kalmaz.
  useEffect(() => {
    if (authorized || needsPassword || qr) return undefined;
    let cancelled = false;
    let tries = 0;
    const attempt = async () => {
      if (cancelled) return;
      try {
        const current = await invoke("qr_current");
        if (current) { applyQr(current); return; }
        const fresh = await invoke("qr_start");
        if (fresh && fresh !== "already") { applyQr(fresh); return; }
      } catch { /* motor henüz ayakta değil: tekrar denenir */ }
      tries += 1;
      if (tries < 25 && !cancelled) setTimeout(attempt, 2000);
    };
    attempt();
    return () => { cancelled = true; };
  }, [authorized, needsPassword, qr, applyQr, onChanged]);

  // Local countdown; refresh once when it reaches zero (no backend spam).
  useEffect(() => {
    if (authorized || needsPassword || !qr) return undefined;
    const timer = setInterval(() => {
      setQrExpiresIn((previous) => {
        // Kod ömrü bitmeden DEĞİŞTİRİLMEZ: kullanıcı tararken kod değişirse
        // telefonun onayladığı token ölür ve giriş hiç tamamlanmaz.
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

  // Automatic approval probe: the user scans and does nothing else.
  useEffect(() => {
    if (authorized || needsPassword || !qr || mode !== "qr") return undefined;
    const timer = setInterval(async () => {
      if (probeBusy.current) return;
      probeBusy.current = true;
      setProbing(true);
      try {
        const result = await invoke("qr_confirm", { generation: qrGeneration });
        if (result === "password_needed") notify("info", t("msg.qrPassword"));
        if (result === "authorized") notify("ok", t("msg.qrAuthorized"));
        await onChanged();
      } catch { /* keep probing */ }
      setProbing(false);
      probeBusy.current = false;
    }, AUTO_PROBE_MS);
    return () => clearInterval(timer);
  }, [authorized, needsPassword, qr, mode, qrGeneration, notify, onChanged, t]);

  return {
    qr, qrExpiresIn, mode, setMode, phone, setPhone, code, setCode, phoneSent,
    password, setPassword, tfaError, busy, probing,
    startQr, confirmQr, sendCode, confirmCode, confirmPassword, reset,
  };
}
