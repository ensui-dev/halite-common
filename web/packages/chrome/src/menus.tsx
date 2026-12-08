"use client";

import { CaretDownIcon, CheckIcon, SquaresFourIcon, UserCircleIcon } from "@halite/icons";
import { useEffect, useState } from "react";
import { Button, Header, Menu, MenuItem, MenuSection, MenuTrigger, Popover, Separator } from "react-aria-components";
import { APP_NAMES, type HaliteApp } from "./frame";
import { cx } from "./cx";
import { initials } from "./initials";
import styles from "./menus.module.css";
import { applyTheme, readTheme, type ThemeChoice } from "./theme";

/**
 * The app switcher (D4): only the apps installed in this deployment that the person can use, in
 * the suite's order, the current one marked. Render nothing when there's only one.
 */
export function AppSwitcher({ current, apps }: { current: HaliteApp; apps: readonly { app: HaliteApp; href: string }[] }) {
  if (apps.length <= 1) return null;
  return (
    <MenuTrigger>
      <Button className={cx(styles.iconButton)} aria-label="Switch app">
        <SquaresFourIcon size="nav" />
      </Button>
      <Popover className={cx(styles.popover)} placement="bottom start">
        <Menu className={cx(styles.menu)} aria-label="Halite apps">
          {apps.map(({ app, href }) => (
            <MenuItem key={app} id={app} href={href} className={cx(styles.item)} {...(app === current ? { "aria-current": "page" as const } : {})}>
              <span className={`${styles.tile} ${styles[`tile-${app}`]}`} aria-hidden="true" />
              <span className={cx(styles.itemLabel)}>{APP_NAMES[app]}</span>
              {app === current ? <CheckIcon size="inline" label="Current app" /> : null}
            </MenuItem>
          ))}
        </Menu>
      </Popover>
    </MenuTrigger>
  );
}

const THEMES: { id: ThemeChoice; label: string }[] = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

/**
 * How Sign out signs out: a page that does it, or an action. Signing out changes state, so it
 * can't be a plain link to the sign-out route (the Rust apps' route needs a POST with a CSRF
 * token); an app with no such page passes `onSignOut`, for example a Server Action that ends the
 * session and sends the person to the signed-out page.
 */
type SignOut = { signOutHref: string; onSignOut?: never } | { onSignOut: () => void | Promise<void>; signOutHref?: never };

/** Whose account the slot shows: the signed-in person, or none when `/me` didn't load. */
type Who =
  | {
      /** Signed in (the default): the account loaded. */
      state?: "signed-in";
      /** The login. */
      name: string;
      /** The person's name from Halite ID, when the app has one: shown instead of the login. */
      displayName?: string;
      /** Already worded by the app: "Your role: viewer". */
      role?: string;
    }
  | {
      /**
       * The account didn't load (design review S-1): a neutral person glyph, "Your account didn't
       * load" from 840 px, and the same menu, whose Sign out works without the account. No role,
       * and no announcement: the page's error panel already says what failed. The app renders the
       * signed-in slot again once its retries bring the account back.
       */
      state: "failed";
      name?: never;
      displayName?: never;
      role?: never;
    };

/** The failed slot's words: the visible caption, and the button's name, which starts with what the button is. */
const FAILED_CAPTION = "Your account didn't load";
const FAILED_NAME = `Account menu. ${FAILED_CAPTION}.`;

/**
 * The account slot (pattern 12): name, "Your role: viewer" (pattern 5), and a menu with Your
 * account, Theme (stored on this device, C.12) and Sign out. Its data comes from the server, so
 * the app renders it inside a `<Suspense>` hole with `AccountSkeleton` as the fallback (the
 * loading state), and with `state="failed"` when the account can't be read.
 */
export function AccountSlot({ accountHref, ...rest }: Who & { accountHref: string } & SignOut) {
  const { state, name, displayName, role, ...signOut } = rest;
  const failed = state === "failed";
  const [theme, setTheme] = useState<ThemeChoice>("system");
  useEffect(() => setTheme(readTheme()), []);
  return (
    <MenuTrigger>
      {failed ? (
        // Named in full, since below 840 px the caption is hidden and the glyph says nothing; the
        // name contains the caption, so voice control can still say what it sees (WCAG 2.5.3).
        <Button className={cx(styles.account, styles.accountFailed)} aria-label={FAILED_NAME}>
          <span className={cx(styles.avatar, styles.avatarFailed)} aria-hidden="true">
            <UserCircleIcon size="default" />
          </span>
          <span className={cx(styles.who)}>
            <span className={`${styles.failedCaption} detail`}>{FAILED_CAPTION}</span>
          </span>
          <CaretDownIcon size="inline" />
        </Button>
      ) : (
        // No aria-label: the button is named by what it shows ("lee-m Your role: admin"), so
        // people using voice control can say what they see (WCAG 2.5.3). The menu is "Account".
        <Button className={cx(styles.account)}>
          <span className={cx(styles.avatar)} aria-hidden="true">
            {initials(displayName, name ?? "")}
          </span>
          <span className={cx(styles.who)}>
            <span className={cx(styles.name)}>{displayName?.trim() || name}</span>
            {role ? <span className={`${styles.role} caption`}>{role}</span> : null}
          </span>
          <CaretDownIcon size="inline" />
        </Button>
      )}
      <Popover className={cx(styles.popover)} placement="bottom end">
        <Menu
          className={cx(styles.menu)}
          aria-label="Account"
          onAction={(key) => {
            if (key === "sign-out" && signOut.onSignOut) {
              void signOut.onSignOut();
              return;
            }
            const choice = THEMES.find((t) => `theme-${t.id}` === key)?.id;
            if (choice) {
              applyTheme(choice);
              setTheme(choice);
            }
          }}
        >
          <MenuItem id="account" href={accountHref} className={cx(styles.item)}>
            Your account
          </MenuItem>
          <Separator className={cx(styles.separator)} />
          <MenuSection>
            <Header className={cx(styles.sectionHeading, "title-group")}>Theme</Header>
            {THEMES.map((t) => (
              <MenuItem key={t.id} id={`theme-${t.id}`} className={cx(styles.item)} textValue={t.label}>
                <span className={cx(styles.itemLabel)}>{t.label}</span>
                {theme === t.id ? <CheckIcon size="inline" label="Chosen" /> : null}
              </MenuItem>
            ))}
          </MenuSection>
          <Separator className={cx(styles.separator)} />
          <MenuItem id="sign-out" {...(signOut.signOutHref ? { href: signOut.signOutHref } : {})} className={cx(styles.item)}>
            Sign out
          </MenuItem>
        </Menu>
      </Popover>
    </MenuTrigger>
  );
}

/** The account slot's skeleton: the same size, so the top bar never shifts. */
export function AccountSkeleton() {
  return <span className={cx(styles.accountSkeleton)} role="status" aria-label="Loading your account" />;
}
