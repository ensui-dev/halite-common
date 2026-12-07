import shared from "./packages/config/eslint.config.js";

export default [
  { ignores: ["node_modules/"] },
  ...shared,
  { files: ["scripts/**/*.mjs"], languageOptions: { globals: { console: "readonly", process: "readonly" } } },
];
