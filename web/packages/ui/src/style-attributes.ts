/**
 * The exact `style` attribute values React Aria Components puts in server-rendered HTML (its
 * visually hidden inputs and live regions, hidden native selects, table row levels). Pass them to
 * `buildCsp({ styleAttributes })` so the browser applies them under the hash-based CSP; without
 * them, a hidden checkbox input would show. A test renders every component we use and fails if
 * React Aria emits a value missing here, so an upgrade can't break this silently.
 */
const visuallyHidden =
  "border:0;clip:rect(0 0 0 0);clip-path:inset(50%);height:1px;margin:-1px;overflow:hidden;padding:0;position:absolute;width:1px;white-space:nowrap";

export const STYLE_ATTRIBUTES: readonly string[] = [
  visuallyHidden,
  `${visuallyHidden.replace("position:absolute", "position:fixed")};top:0;left:0`,
  "display:none",
  // Table rows carry their nesting level; Halite's tables are flat or at most a few levels deep.
  ...[1, 2, 3, 4].map((level) => `--table-row-level:${level}`),
];

/**
 * The exact text of the `<style>` elements React Aria adds to the page in the browser: the first
 * pressable element's touch-action rule, and on iOS, while a modal is open, its overscroll rule.
 * Pass them to `buildCsp({ styleElements })` so the browser applies them under the strict CSP;
 * without them React Aria's press handling is blocked. A test reads React Aria's installed code
 * and fails if it adds a style element whose text isn't listed here.
 */
export const STYLE_ELEMENTS: readonly string[] = [
  "@layer {\n  [data-react-aria-pressable] {\n    touch-action: pan-x pan-y pinch-zoom;\n  }\n}",
  "@layer {\n  * {\n    overscroll-behavior: contain;\n  }\n}",
];
