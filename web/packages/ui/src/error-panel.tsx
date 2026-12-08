"use client";

import type { ReactNode } from "react";
import { Button } from "./button";
import styles from "./error-panel.module.css";
import { cx } from "./cx";
import { StatusGlyph } from "./status";

/**
 * A hole that failed to load (pattern 4), shown inside that hole only, so the rest of the page
 * stays. The message comes from the app ("Couldn't reach Halite Deploy"; the server's `detail`),
 * never raw system text. With earlier data on screen, `stale` says its age ("Showing the update
 * from 14:02.").
 *
 * `danger` (the default) is for a server error; `calm` (a warning glyph on `surface.container`)
 * for can't-reach and offline, where nothing is broken. A server page can't pass `onRetry` to
 * this client component, so it passes `action` instead: the app's own client "Try again" button
 * (calling `router.refresh()`, for example), shown where the built-in one would be.
 */
export function ErrorPanel({
  title,
  message,
  stale,
  onRetry,
  action,
  tone = "danger",
}: {
  title: string;
  message?: string;
  stale?: string;
  onRetry?: () => void;
  /** Replaces the built-in "Try again" button. */
  action?: ReactNode;
  tone?: "danger" | "calm";
}) {
  return (
    <div className={cx(styles.panel, tone === "calm" && styles.calm)} role="alert">
      <StatusGlyph kind={tone === "calm" ? "warning" : "failed"} />
      <div className={styles.text}>
        <p className={cx(styles.title, "title-row")}>{title}</p>
        {message ? <p className={cx(styles.line, "detail")}>{message}</p> : null}
        {stale ? <p className={cx(styles.line, "detail")}>{stale}</p> : null}
      </div>
      {action ??
        (onRetry ? (
          <Button size="compact" onPress={onRetry}>
            Try again
          </Button>
        ) : null)}
    </div>
  );
}
