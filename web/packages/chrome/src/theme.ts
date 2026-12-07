/**
 * The theme choice (C.12): System, Light or Dark, stored on this device only, never on the server.
 * `<html data-theme="light|dark">` overrides the system's setting; no attribute means System.
 * The token stylesheets (@halite/tokens) read the attribute, and contrast always follows the system.
 */

export type ThemeChoice = "system" | "light" | "dark";

/** The localStorage key, shared by every Halite app on the device's origin. */
export const THEME_KEY = "halite-theme";

/**
 * The only inline script in Halite (C.11), in the `<head>` so the page never flashes the wrong
 * theme. It's fixed text, allowed by its hash: change it only together with THEME_SCRIPT_HASH (a
 * test checks they match).
 */
export const THEME_SCRIPT = `try{var t=localStorage.getItem("${THEME_KEY}");if(t==="light"||t==="dark")document.documentElement.dataset.theme=t}catch(e){}`;

/** `sha256-…` of THEME_SCRIPT, for the CSP's script-src. */
export const THEME_SCRIPT_HASH = "sha256-VzAVNHNWTQfPjrvHZlyqaU3+kehlizSWlSUjAbLbaWg=";

/** The stored choice (System when nothing valid is stored or storage is unavailable). */
export function readTheme(): ThemeChoice {
  try {
    const t = localStorage.getItem(THEME_KEY);
    return t === "light" || t === "dark" ? t : "system";
  } catch {
    return "system";
  }
}

/** Applies and stores a choice on this device. */
export function applyTheme(choice: ThemeChoice): void {
  const root = document.documentElement;
  try {
    if (choice === "system") localStorage.removeItem(THEME_KEY);
    else localStorage.setItem(THEME_KEY, choice);
  } catch {
    // Storage refused (private mode): the choice still applies until the page is left.
  }
  if (choice === "system") delete root.dataset.theme;
  else root.dataset.theme = choice;
}
