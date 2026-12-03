import React, { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { applyPalette, palettes } from "./palettes";

const STORAGE_KEY = "td-theme";
const ThemeContext = createContext(null);

export function ThemeProvider({ children }) {
  const [theme, setThemeState] = useState(() => {
    const saved = typeof localStorage !== "undefined" ? localStorage.getItem(STORAGE_KEY) : null;
    return saved && palettes[saved] ? saved : "dark";
  });

  useEffect(() => { applyPalette(theme); }, [theme]);

  const setTheme = useCallback((name) => {
    if (!palettes[name]) return;
    setThemeState(name);
    try { localStorage.setItem(STORAGE_KEY, name); } catch { /* storage may be unavailable */ }
  }, []);

  const value = useMemo(
    () => ({ theme, setTheme, names: Object.keys(palettes) }),
    [theme, setTheme]
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme() {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme must be used inside ThemeProvider");
  return ctx;
}
