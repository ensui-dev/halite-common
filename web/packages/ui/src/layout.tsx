import type { ReactNode } from "react";
import { ArrowLeftIcon } from "@halite/icons";
import { cx } from "./cx";
import styles from "./layout.module.css";

/**
 * A page's title, with an optional back link, actions (at most one primary, pattern 1) and the
 * freshness line ("Updated just now").
 */
export function PageHeader({
  title,
  back,
  actions,
  freshness,
}: {
  title: ReactNode;
  back?: { href: string; label: string };
  actions?: ReactNode;
  freshness?: ReactNode;
}) {
  return (
    <header className={styles.header}>
      {back ? (
        <a className={cx(styles.back, "detail")} href={back.href}>
          <ArrowLeftIcon size="inline" />
          {back.label}
        </a>
      ) : null}
      <div className={styles.titleRow}>
        <h1 className={cx(styles.title, "title-page")}>{title}</h1>
        {actions ? <div className={styles.actions}>{actions}</div> : null}
      </div>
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
  return (
    <div className={styles.skeleton} role="status" aria-label={label}>
      {Array.from({ length: count }, (_, i) => (
        <span key={i} className={cx(styles.bone, styles[`w-${width}`], styles[`h-${shape}`], Boolean(lines) && i === count - 1 && count > 1 && styles["w-half"])} />
      ))}
    </div>
  );
}

/** A link. In running text it's underlined (D14 rule 1); `quiet` is for navigation and rows. */
export function Link({ href, children, quiet = false, external = false }: { href: string; children: ReactNode; quiet?: boolean; external?: boolean }) {
  return (
    <a href={href} className={cx(styles.link, quiet && styles.quiet)} {...(external ? { rel: "noopener noreferrer", target: "_blank" } : {})}>
      {children}
    </a>
  );
}
