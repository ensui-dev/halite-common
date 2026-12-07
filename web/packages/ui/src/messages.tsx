import type { ReactNode } from "react";
import { cx } from "./cx";
import styles from "./messages.module.css";
import { StatusGlyph } from "./status";

/**
 * A persistent condition under the page title (pattern 4): a stale backup, live updates paused,
 * "You're offline. Showing what was loaded at 14:02." Calm tones for conditions; danger only when
 * the person must act. Pushes content down, never overlays it.
 */
export function Banner({
  tone,
  children,
  action,
}: {
  tone: "info" | "success" | "warning" | "danger";
  children: ReactNode;
  action?: ReactNode;
}) {
  const kind = tone === "success" ? "succeeded" : tone === "danger" ? "failed" : tone;
  return (
    <div className={cx(styles.banner, styles[tone])} role={tone === "danger" ? "alert" : "status"}>
      <StatusGlyph kind={kind} />
      <div className={cx(styles.text, "detail")}>{children}</div>
      {action ? <div className={styles.action}>{action}</div> : null}
    </div>
  );
}

/**
 * When something has nothing to show yet: a title, one sentence and the next step (pattern 9). The
 * place for a little personality (D5).
 */
export function EmptyState({ title, children, action, icon }: { title: string; children?: ReactNode; action?: ReactNode; icon?: ReactNode }) {
  return (
    <div className={styles.empty}>
      {icon ? <div className={styles.emptyIcon}>{icon}</div> : null}
      <h2 className="title-section">{title}</h2>
      {children ? <p className={cx(styles.emptyText, "body")}>{children}</p> : null}
      {action ? <div>{action}</div> : null}
    </div>
  );
}

/**
 * A whole page's state (patterns 5 and 17): signed out, not allowed, not found, offline, locked.
 */
export function FullPageState({ title, children, action, icon }: { title: string; children?: ReactNode; action?: ReactNode; icon?: ReactNode }) {
  return (
    <main className={styles.fullPage}>
      {icon ? <div className={styles.emptyIcon}>{icon}</div> : null}
      <h1 className="title-page">{title}</h1>
      {children ? <p className={cx(styles.emptyText, "body")}>{children}</p> : null}
      {action ? <div>{action}</div> : null}
    </main>
  );
}
