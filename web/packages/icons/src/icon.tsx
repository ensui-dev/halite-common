import type { ReactNode } from "react";
import styles from "./icon.module.css";

export type IconProps = {
  /** Regular (outlined) or Fill. Fill means selected in navigation and toggles, and an outcome in the status set. */
  weight?: "regular" | "fill";
  /**
   * `inline` follows the surrounding text (1em), so it scales with it; the others are the design's
   * fixed sizes: `default` 20, `nav` 24, `empty` 32 (foundations/icons.md).
   */
  size?: "inline" | "default" | "nav" | "empty";
  /**
   * The accessible name, only when the icon carries meaning on its own. Without it the icon is
   * decorative and hidden from screen readers (the text beside it says the same).
   */
  label?: string;
  className?: string;
};

/** The shared frame of every icon: Phosphor's 256 grid, the text colour, no inline styles. */
export function Icon({ size = "default", label, className, children }: IconProps & { children: ReactNode }) {
  const classes = [styles.icon, styles[size], className].filter(Boolean).join(" ");
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 256 256"
      fill="currentColor"
      className={classes}
      focusable="false"
      {...(label ? { role: "img", "aria-label": label } : { "aria-hidden": true })}
    >
      {children}
    </svg>
  );
}
