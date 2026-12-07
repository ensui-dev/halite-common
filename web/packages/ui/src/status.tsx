import {
  CheckCircleIcon,
  CircleHalfIcon,
  CircleIcon,
  ClockIcon,
  InfoIcon,
  MinusSquareIcon,
  QuestionIcon,
  WarningIcon,
  XDiamondIcon,
  type IconProps,
} from "@halite/icons";
import type { ReactNode } from "react";
import { cx } from "./cx";
import styles from "./status.module.css";

/**
 * The fixed status set (design foundations/icons.md): each kind has one glyph, one weight (filled
 * for outcomes, outlined for ongoing or neutral states) and one colour role. Apps map their own
 * states onto these kinds; they never pick a glyph by hand.
 */
export type StatusKind =
  | "waiting"
  | "running"
  | "lost"
  | "succeeded"
  | "failed"
  | "not-started"
  | "offline"
  | "online"
  | "warning"
  | "info";

const GLYPHS: Record<StatusKind, { Icon: (p: IconProps) => ReactNode; weight: "regular" | "fill"; tone: string }> = {
  waiting: { Icon: ClockIcon, weight: "regular", tone: "info" },
  running: { Icon: CircleHalfIcon, weight: "fill", tone: "running" },
  lost: { Icon: QuestionIcon, weight: "fill", tone: "warning" },
  succeeded: { Icon: CheckCircleIcon, weight: "fill", tone: "success" },
  failed: { Icon: XDiamondIcon, weight: "fill", tone: "danger" },
  "not-started": { Icon: MinusSquareIcon, weight: "regular", tone: "muted" },
  offline: { Icon: CircleIcon, weight: "regular", tone: "muted" },
  online: { Icon: CheckCircleIcon, weight: "fill", tone: "success" },
  warning: { Icon: WarningIcon, weight: "fill", tone: "warning" },
  info: { Icon: InfoIcon, weight: "regular", tone: "info" },
};

/** The glyph alone. Always shown beside its word (use `Status`), never as the only cue. */
export function StatusGlyph({ kind, size = "inline" }: { kind: StatusKind; size?: IconProps["size"] }) {
  const { Icon, weight, tone } = GLYPHS[kind];
  return (
    <span className={cx(styles.glyph, styles[tone], kind === "running" && styles.running)}>
      <Icon weight={weight} size={size ?? "inline"} />
    </span>
  );
}

/**
 * Glyph and word, with an optional detail line (pattern 6): "Succeeded" / "Took 42 s. vclubroom-prod
 * is running v1.5.0." The word and detail come from the app's copy.
 */
export function Status({ kind, word, detail }: { kind: StatusKind; word: string; detail?: ReactNode }) {
  return (
    <span className={styles.status}>
      <span className={cx(styles.word, styles[GLYPHS[kind].tone])}>
        <StatusGlyph kind={kind} />
        <span className={styles.label}>{word}</span>
      </span>
      {detail ? <span className={cx(styles.detail, "detail")}>{detail}</span> : null}
    </span>
  );
}
