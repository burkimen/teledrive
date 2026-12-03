/**
 * Single source of truth for every colour in the application.
 * Components never hardcode a colour; they use the CSS variables that
 * ThemeProvider writes from these palettes. Adding a theme = adding an entry.
 */
export const palettes = {
  dark: {
    bg: "#0a1018",
    surface: "#111a26",
    surface2: "#16212f",
    surface3: "#0d1520",
    line: "#223141",
    lineSoft: "#1a2634",
    text: "#e9eff7",
    textDim: "#9aacc0",
    textFaint: "#7d90a8",
    accent: "#2aabee",
    accentInk: "#04121f",
    accentHover: "#4fc0f5",
    green: "#22c55e",
    red: "#ef4444",
    amber: "#f59e0b",
    logBg: "#070c14",
    logText: "#7dd3fc",
    authBgFrom: "#122033",
    authBgTo: "#0d1725",
    qrSurface: "#ffffff",
    shadow: "rgba(0, 0, 0, .55)",
  },
  light: {
    bg: "#eef2f7",
    surface: "#ffffff",
    surface2: "#f1f5f9",
    surface3: "#f8fafc",
    line: "#d7e0eb",
    lineSoft: "#e4ebf3",
    text: "#0f172a",
    textDim: "#51617a",
    textFaint: "#7d8ea6",
    accent: "#0284c7",
    accentInk: "#ffffff",
    accentHover: "#0369a1",
    green: "#15803d",
    red: "#b91c1c",
    amber: "#b45309",
    logBg: "#f8fafc",
    logText: "#0b6291",
    authBgFrom: "#e8f4fd",
    authBgTo: "#f7fafc",
    qrSurface: "#ffffff",
    shadow: "rgba(15, 23, 42, .18)",
  },
};

/** Palette key -> CSS custom property name. */
const VAR_NAMES = {
  bg: "--bg",
  surface: "--surface",
  surface2: "--surface-2",
  surface3: "--surface-3",
  line: "--line",
  lineSoft: "--line-soft",
  text: "--text",
  textDim: "--text-dim",
  textFaint: "--text-faint",
  accent: "--accent",
  accentInk: "--accent-ink",
  accentHover: "--accent-hover",
  green: "--green",
  red: "--red",
  amber: "--amber",
  logBg: "--log-bg",
  logText: "--log-text",
  authBgFrom: "--auth-bg-from",
  authBgTo: "--auth-bg-to",
  qrSurface: "--qr-surface",
  shadow: "--shadow",
};

export function applyPalette(name) {
  const palette = palettes[name] ?? palettes.dark;
  const root = document.documentElement;
  Object.entries(VAR_NAMES).forEach(([key, cssVar]) => {
    if (palette[key]) root.style.setProperty(cssVar, palette[key]);
  });
  root.dataset.theme = name;
  return palette;
}
