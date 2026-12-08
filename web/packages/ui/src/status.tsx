import {
  CheckCircleIcon,
  CircleIcon,
  ClockIcon,
  InfoIcon,
  MinusSquareIcon,
  QuestionIcon,
  WarningIcon,
  Icon,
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

/**
 * Running: Phosphor `circle-half` (fill), shrunk to 70 % about the centre, inside a quarter arc that
 * turns. Both are drawn inside the icon's own 256 box, like every other glyph, so the gap to the
 * word is the same for every state (design review S-2): the arc's outer edge is at 116 + 10 = 126,
 * and the disc's edge at 0.7 × 104 ≈ 73. With reduced motion the arc is hidden and the disc is
 * drawn full size (status.module.css).
 */
const RUNNING_GEOMETRY = { arcRadius: 116, arcWidth: 20, discScale: 0.7 } as const;

function RunningIcon(props: IconProps) {
  const { arcRadius, arcWidth, discScale } = RUNNING_GEOMETRY;
  const offset = 128 * (1 - discScale);
  return (
    <Icon {...props}>
      <g className={styles.disc} transform={`translate(${offset} ${offset}) scale(${discScale})`}>
        <path d="M128,24A104,104,0,1,0,232,128,104.11,104.11,0,0,0,128,24ZM40,128a88.1,88.1,0,0,1,88-88V216A88.1,88.1,0,0,1,40,128Z" />
      </g>
      <g className={styles.arc}>
        {/* A quarter of the circle (pathLength 4), centred on the top. */}
        <circle cx="128" cy="128" r={arcRadius} fill="none" stroke="currentColor" strokeWidth={arcWidth} pathLength={4} strokeDasharray="1 3" transform="rotate(-135 128 128)" />
      </g>
    </Icon>
  );
}

const GLYPHS: Record<StatusKind, { Icon: (p: IconProps) => ReactNode; weight: "regular" | "fill"; tone: string }> = {
  waiting: { Icon: ClockIcon, weight: "regular", tone: "info" },
  running: { Icon: RunningIcon, weight: "fill", tone: "running" },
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
    <span className={cx(styles.glyph, styles[tone])}>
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
