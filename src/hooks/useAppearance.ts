import { useEffect, useLayoutEffect, useMemo, useState, useSyncExternalStore } from "react";
import { setTheme } from "@tauri-apps/api/app";
import { isTauri } from "@tauri-apps/api/core";
import { antTheme, palettes, type Appearance } from "../config/appearance";

const storageKey = "aryber_appearance";
const darkMode = window.matchMedia("(prefers-color-scheme: dark)");

function subscribe(notify: () => void) {
  darkMode.addEventListener("change", notify);
  return () => darkMode.removeEventListener("change", notify);
}

export function useAppearance() {
  const [appearance, setAppearance] = useState<Appearance>(() => {
    const saved = localStorage.getItem(storageKey);
    return saved === "light" || saved === "dark" ? saved : "system";
  });
  const [nativeError, setNativeError] = useState(false);
  const systemDark = useSyncExternalStore(subscribe, () => darkMode.matches);
  const mode = appearance === "system" ? (systemDark ? "dark" : "light") : appearance;
  const config = useMemo(() => antTheme(mode), [mode]);

  useLayoutEffect(() => {
    const root = document.documentElement;
    root.dataset.theme = mode;
    root.style.colorScheme = mode;
    for (const [name, color] of Object.entries(palettes[mode])) {
      root.style.setProperty(`--${name}`, color);
    }
  }, [mode]);

  // With System selected, keep the native window free to follow macOS.
  useEffect(() => {
    if (!isTauri()) return;
    let current = true;
    setTheme(appearance === "system" ? null : appearance).then(
      () => { if (current) setNativeError(false); },
      () => { if (current) setNativeError(true); },
    );
    return () => { current = false; };
  }, [appearance]);

  function choose(next: Appearance) {
    localStorage.setItem(storageKey, next);
    setAppearance(next);
  }

  return { appearance, choose, mode, config, nativeError };
}
