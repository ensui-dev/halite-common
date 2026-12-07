// Shared ESLint rules for Halite's web code. An app's eslint.config.js spreads these first.
import js from "@eslint/js";
import tseslint from "typescript-eslint";

export const haliteRules = {
  // C.11 (hash-based CSP): no inline styles, so no `style-src 'unsafe-inline'` is ever needed.
  // Styles are CSS Modules reading the tokens.
  "no-restricted-syntax": [
    "error",
    {
      selector: "JSXAttribute[name.name='style']",
      message: "No inline styles (C.11): use a CSS Module class and the token variables.",
    },
    {
      selector: "JSXAttribute[name.name='dangerouslySetInnerHTML']",
      message: "No raw HTML. The one exception, the theme script, is in @halite/chrome.",
    },
  ],
  "no-eval": "error",
  "no-implied-eval": "error",
  "no-new-func": "error",
};

export default tseslint.config(
  js.configs.recommended,
  ...tseslint.configs.strict,
  { rules: haliteRules },
);
