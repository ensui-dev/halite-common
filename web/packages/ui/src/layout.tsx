import type { ReactNode } from "react";
import { ArrowLeftIcon } from "@halite/icons";
import { cx } from "./cx";
import styles from "./layout.module.css";
import { RouteLink } from "./link-component";

/**
 * A page's title, with an optional back link, actions (at most one primary, pattern 1), a meta
 * row and the freshness line ("Updated just now").
 */
export function PageHeader({
  title,
  back,
  actions,
  meta,
  freshness,
}: {
  title: ReactNode;
  /** Rendered with the app's link component; `reload` makes it a plain `<a>` (a full page load). */
  back?: { href: string; label: string; reload?: boolean };
  actions?: ReactNode;
  /**
   * What the page's subject is right now, directly under the title (`space.stack.tight` below
   * it), styled by the app: a job's status row and details line, for example. Body size, no
   * colour of its own.
   */
  meta?: ReactNode;
  freshness?: ReactNode;
}) {
  return (
    <header className={styles.header}>
      {back ? (
        <RouteLink className={cx(styles.back, "detail")} href={back.href} reload={back.reload ?? false}>
          <ArrowLeftIcon size="inline" />
          {back.label}
        </RouteLink>
      ) : null}
      <div className={styles.titleRow}>
        <h1 className={cx(styles.title, "title-page")}>{title}</h1>
        {actions ? <div className={styles.actions}>{actions}</div> : null}
      </div>
      {meta ? <div className={styles.meta}>{meta}</div> : null}
      {freshness ? <div className={cx(styles.freshness, "detail")}>{freshness}</div> : null}
    </header>
  );
}

/** A section of a page: a heading, an optional sentence, then its content. */
export function Section({ heading, description, children, id }: { heading: string; description?: ReactNode; children: ReactNode; id?: string }) {
  const headingId = id ? `${id}-heading` : undefined;
  return (
    <section className={styles.section} aria-labelledby={headingId}>
      <h2 id={headingId} className={cx(styles.sectionHeading, "title-section")}>
        {heading}
      </h2>
      {description ? <p className={cx(styles.description, "detail")}>{description}</p> : null}
      {children}
    </section>
  );
}

/**
 * A placeholder at the exact size of what's loading, so nothing jumps when the hole fills (plan
 * section 6). Sizes are token names, not numbers; `lines` draws text lines, `rows` list rows.
 */
export function Skeleton({
  width = "full",
  height = "line",
  lines,
  rows,
  label = "Loading",
}: {
  width?: "full" | "half" | "third" | "control" | "avatar";
  height?: "line" | "row" | "control" | "avatar";
  lines?: number;
  rows?: number;
  /** For screen readers; the hole announces its content when it arrives. */
  label?: string;
}) {
  const count = lines ?? rows ?? 1;
  const shape = rows ? "row" : height;
  if (rows) {
    // Each row as the real two-line row draws it: a glyph, a title line and a detail line with the
    // same gap, the row's padding, and a divider between rows, so nothing moves when they arrive.
    return (
      <div className={styles.skeletonRows} role="status" aria-label={label}>
        {Array.from({ length: count }, (_, i) => (
          <span key={i} className={styles.skeletonRow}>
            <span className={cx(styles.bone, styles.rowGlyph)} />
            <span className={styles.rowLines}>
              <span className={cx(styles.bone, styles.rowTitle)} />
              <span className={cx(styles.bone, styles.rowDetail)} />
            </span>
          </span>
        ))}
      </div>
    );
  }
  return (
    <div className={styles.skeleton} role="status" aria-label={label}>
      {Array.from({ length: count }, (_, i) => (
        <span key={i} className={cx(styles.bone, styles[`w-${width}`], styles[`h-${shape}`], Boolean(lines) && i === count - 1 && count > 1 && styles["w-half"])} />
      ))}
    </div>
  );
}

/**
 * A link. In running text it's underlined (D14 rule 1); `quiet` is for navigation and rows.
 * In-app links render with the app's link component (`LinkComponentProvider`), so they don't
 * reload the page. `reload` makes it a plain `<a>`, a full page load, for pages the app's router
 * doesn't serve; `external` is a plain `<a>` opening another site in a new tab.
 */
export function Link({
  href,
  children,
  quiet = false,
  external = false,
  reload = false,
}: {
  href: string;
  children: ReactNode;
  quiet?: boolean;
  external?: boolean;
  reload?: boolean;
}) {
  const className = cx(styles.link, quiet && styles.quiet);
  if (external) {
    return (
      <a href={href} className={className} rel="noopener noreferrer" target="_blank">
        {children}
      </a>
    );
  }
  return (
    <RouteLink href={href} className={className} reload={reload}>
      {children}
    </RouteLink>
  );
}
