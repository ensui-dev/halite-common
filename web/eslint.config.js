import shared from "./packages/config/eslint.config.js";

export default [
  { ignores: ["node_modules/"] },
  ...shared,
  // Tests may assert that a value exists with `!` (a wrong guess fails the test anyway).
  { files: ["**/*.test.ts", "**/*.test.tsx"], rules: { "@typescript-eslint/no-non-null-assertion": "off" } },
  { files: ["scripts/**/*.mjs"], languageOptions: { globals: { console: "readonly", process: "readonly" } } },
];
