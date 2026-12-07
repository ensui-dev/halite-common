import { THEME_SCRIPT } from "./theme";

/**
 * Put once in the root layout's `<head>`. The CSP allows it by THEME_SCRIPT_HASH; nothing else
 * inline is allowed.
 */
export function ThemeScript() {
  // The one sanctioned raw script (C.11): fixed text, no interpolation of request data.
  // eslint-disable-next-line no-restricted-syntax
  return <script dangerouslySetInnerHTML={{ __html: THEME_SCRIPT }} />;
}
