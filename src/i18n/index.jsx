import React, { createContext, useCallback, useContext, useMemo, useState } from "react";

/**
 * Central translation system. Every user-visible string comes from here.
 * Adding a language is enough: drop a JSON file into locales/.
 * Vite's glob makes the new file available without touching this module.
 */
const modules = import.meta.glob("./locales/*.json", { eager: true });

const DICTIONARIES = Object.fromEntries(
  Object.entries(modules).map(([path, mod]) => {
    const code = path.replace(/^.*\//, "").replace(/\.json$/, "");
    return [code, mod.default ?? mod];
  })
);

export const DEFAULT_LOCALE = "tr";

export const localeCodes = Object.keys(DICTIONARIES).sort((a, b) => (a === DEFAULT_LOCALE ? -1 : b === DEFAULT_LOCALE ? 1 : a.localeCompare(b)));

export const localeLabel = (code) => DICTIONARIES[code]?._label ?? code.toUpperCase();

const STORAGE_KEY = "td-locale";

const I18nContext = createContext(null);

function interpolate(template, params) {
  if (!params) return template;
  return template.replace(/\{(\w+)\}/g, (match, name) =>
    Object.prototype.hasOwnProperty.call(params, name) ? String(params[name]) : match
  );
}

export function I18nProvider({ children }) {
  const [locale, setLocaleState] = useState(() => {
    const saved = typeof localStorage !== "undefined" ? localStorage.getItem(STORAGE_KEY) : null;
    return saved && DICTIONARIES[saved] ? saved : DEFAULT_LOCALE;
  });

  const setLocale = useCallback((code) => {
    if (!DICTIONARIES[code]) return;
    setLocaleState(code);
    try { localStorage.setItem(STORAGE_KEY, code); } catch { /* storage may be unavailable */ }
    document.documentElement.setAttribute("lang", code);
  }, []);

  const t = useCallback((key, params) => {
    const primary = DICTIONARIES[locale]?.[key];
    if (primary !== undefined) return interpolate(primary, params);
    const fallback = DICTIONARIES[DEFAULT_LOCALE]?.[key];
    if (fallback !== undefined) return interpolate(fallback, params);
    return key;
  }, [locale]);

  const value = useMemo(
    () => ({ t, locale, setLocale, codes: localeCodes, label: localeLabel }),
    [t, locale, setLocale]
  );

  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n() {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used inside I18nProvider");
  return ctx;
}
