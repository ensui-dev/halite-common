"use client";

import { Button } from "./button";
import styles from "./error-panel.module.css";
import { cx } from "./cx";
import { StatusGlyph } from "./status";

/**
 * A hole that failed to load (pattern 4), shown inside that hole only, so the rest of the page
 * stays. The message comes from the app ("Couldn't reach Halite Deploy"; the server's `detail`),
 * never raw system text. With earlier data on screen, `stale` says its age ("Showing the update
 * from 14:02.").
 */
export function ErrorPanel({
  title,
  message,
  stale,
  onRetry,
}: {
  title: string;
  message?: string;
  stale?: string;
  onRetry?: () => void;
}) {
  return (
    <div className={styles.panel} role="alert">
      <StatusGlyph kind="failed" />
      <div className={styles.text}>
        <p className={cx(styles.title, "title-row")}>{title}</p>
        {message ? <p className={cx(styles.line, "detail")}>{message}</p> : null}
        {stale ? <p className={cx(styles.line, "detail")}>{stale}</p> : null}
      </div>
      {onRetry ? (
        <Button size="compact" onPress={onRetry}>
          Try again
        </Button>
      ) : null}
    </div>
  );
}
