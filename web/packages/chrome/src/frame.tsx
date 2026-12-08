import type { ReactNode } from "react";
import { RouteLink } from "@halite/ui";
import styles from "./frame.module.css";
import { NavDrawer } from "./nav-drawer";

/** The suite's apps, in the suite's order (pattern 12). */
export type HaliteApp = "id" | "deploy" | "fleet" | "projects" | "desk" | "dash" | "vault";

export const APP_NAMES: Record<HaliteApp, string> = {
  id: "Halite ID",
  deploy: "Halite Deploy",
  fleet: "Halite Fleet",
  projects: "Halite Projects",
  desk: "Halite Desk",
  dash: "Halite Dash",
  vault: "Halite Vault",
};

export type NavItem = {
  href: string;
  label: string;
  /** A short label for the medium-width rail (falls back to `label`). */
  short?: string;
  /** Regular and Fill versions of the same icon: Fill marks where you are (D14 rule 3). */
  icon: { regular: ReactNode; fill: ReactNode };
  /** A plain `<a>` (a full page load) instead of the app's link component: for a section the app's router doesn't serve yet. */
  reload?: boolean;
};

/**
 * One frame for every Halite web app (pattern 12): a skip link, the 52 px top bar, the side
 * navigation (a rail at medium widths, a drawer behind a menu button on compact ones), and main.
 * Everything here is static shell except the account slot and the admin group, which the app
 * passes as `<Suspense>` holes with their own skeletons. The home link and the navigation render
 * with the app's link component (`LinkComponentProvider` from `@halite/ui`).
 */
export function AppFrame({
  app,
  mark,
  switcher,
  search,
  account,
  nav,
  admin,
  current,
  homeReload = false,
  children,
}: {
  app: HaliteApp;
  /**
   * The app's mark (D25): 24 × 24 px, from design web/proposals/marks/working/web/<app>-mark.svg,
   * the salt cube's small drawing in one colour, --halite-mark-ink.
   */
  mark: ReactNode;
  /** `AppSwitcher`, or nothing when only this app is installed (D4). */
  switcher?: ReactNode;
  /** The command palette's field (D6), when the app has one. */
  search?: ReactNode;
  /** The account slot: a hole (`AccountSlot` inside `<Suspense fallback={<AccountSkeleton />}>`). */
  account: ReactNode;
  /** The app's main sections. Vault has none (`nav` omitted). */
  nav?: readonly NavItem[];
  /** The Admin group, last; a hole shown only to admins, appearing without moving the others. */
  admin?: ReactNode;
  /** The current path, to mark where you are. */
  current?: string;
  /** The home link ("/") as a plain `<a>`, when the app's router doesn't serve "/" yet. */
  homeReload?: boolean;
  children: ReactNode;
}) {
  const navigation = nav ? <SideNav items={nav} current={current} admin={admin} /> : null;
  return (
    <div className={nav ? styles.frame : styles.frameNoNav}>
      <a className={styles.skip} href="#main">
        Skip to content
      </a>
      <header className={styles.bar}>
        {navigation ? <NavDrawer label={`${APP_NAMES[app]} navigation`}>{navigation}</NavDrawer> : null}
        {switcher}
        <RouteLink className={styles.home} href="/" reload={homeReload}>
          <span className={styles.mark}>{mark}</span>
          <span className={styles.appName}>{APP_NAMES[app]}</span>
        </RouteLink>
        <div className={styles.search}>{search}</div>
        <div className={styles.account}>{account}</div>
      </header>
      {navigation ? (
        <nav className={styles.nav} aria-label={APP_NAMES[app]}>
          {navigation}
        </nav>
      ) : null}
      <main id="main" className={styles.main} tabIndex={-1}>
        {children}
      </main>
    </div>
  );
}

/** The app's sections, then the Admin group. Where you are: accent tint, filled icon, heavier label. */
export function SideNav({ items, current, admin }: { items: readonly NavItem[]; current?: string | undefined; admin?: ReactNode }) {
  return (
    <div className={styles.navInner}>
      <ul className={styles.navList}>
        {items.map((item) => {
          const here = current !== undefined && (current === item.href || (item.href !== "/" && current.startsWith(`${item.href}/`)));
          return (
            <li key={item.href}>
              <RouteLink className={styles.navItem} href={item.href} reload={item.reload ?? false} {...(here ? { "aria-current": "page" as const } : {})}>
                <span className={styles.navIcon}>{here ? item.icon.fill : item.icon.regular}</span>
                <span className={styles.navLabel}>{item.label}</span>
                <span className={styles.navShort}>{item.short ?? item.label}</span>
              </RouteLink>
            </li>
          );
        })}
      </ul>
      {admin}
    </div>
  );
}

/** The Admin group's heading and items (rendered inside the admin hole, for admins only). */
export function AdminNav({ items, current }: { items: readonly NavItem[]; current?: string }) {
  return (
    <div className={styles.admin}>
      <h2 className={`${styles.adminHeading} title-group`}>Admin</h2>
      <SideNav items={items} current={current} />
    </div>
  );
}
