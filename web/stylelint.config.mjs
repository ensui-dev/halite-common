// Tokens only (plan section 4): no raw colours in component CSS; colours and sizes come from the
// --halite-… variables. Generated token CSS is the one place values live.
export default {
  ignoreFiles: ["packages/tokens/css/**", "node_modules/**"],
  rules: {
    "color-no-hex": true,
    "color-named": ["never", { ignore: ["inside-function"] }],
    "function-disallowed-list": ["rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color"],
    "declaration-no-important": [true, { severity: "warning" }],
    "length-zero-no-unit": true,
    "block-no-empty": true,
    "no-duplicate-selectors": true,
    "declaration-block-no-duplicate-properties": true,
  },
};
