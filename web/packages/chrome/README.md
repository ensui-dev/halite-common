# @halite/chrome

The frame every Halite web app shares (pattern 12): `AppFrame` (skip link, the 52 px top bar, the
side navigation, which becomes a rail at medium widths and a drawer on compact ones, and main),
`SideNav` and `AdminNav`, `AppSwitcher` (hidden when only one app is installed, D4), `AccountSlot`
with Your account, Theme and Sign out, and `AccountSkeleton`.

The theme (C.12): System, Light or Dark, stored on this device under `halite-theme`, applied by
`ThemeScript` in the `<head>`. That's the only inline script in Halite; the CSP allows it by
`THEME_SCRIPT_HASH`, which a test keeps in step with the script.

```tsx
<html lang="en" suppressHydrationWarning>
  <head><ThemeScript /></head>
  <body>
    <AppFrame app="deploy" mark={<DeployMark />} nav={sections} current={pathname}
      account={<Suspense fallback={<AccountSkeleton />}><Account /></Suspense>}>
      {children}
    </AppFrame>
  </body>
</html>
```

The home link and the navigation links render with the app's link component, set with
`LinkComponentProvider` from `@halite/ui` (see its README), so moving between sections doesn't
reload the frame; a `NavItem` with `reload: true` (or `homeReload` on `AppFrame`) stays a plain
`<a>`. With client-side navigation the app passes `current` from its router (`usePathname()`), so
the marked section follows. Following a link closes the compact drawer.

The account slot has three states: loading (`AccountSkeleton`, the `Suspense` fallback), signed in
(`name`, optional `displayName` and `role`), and didn't load (`state="failed"`, no name or role)
when the app can't read the account. The failed slot shows the person glyph and, from 840 px, "Your
account didn't load"; its button is named "Account menu. Your account didn't load."; its menu keeps
Your account, Theme and Sign out. It announces nothing, since the page's error panel says what
failed, and the app leaves the Admin group out until the role is known.

```tsx
const me = await api<Me>("GET", "/api/v1/me", { timeoutMs: 2_000 });
return me.ok
  ? <AccountSlot name={me.data.login} role={roleLine(me.data)} accountHref="/account" onSignOut={signOut} />
  : <AccountSlot state="failed" accountHref="/account" onSignOut={signOut} />;
```

The account slot and the Admin group are holes: everything else in the frame is static shell.
`mark` is the app's mark (D25): 24 × 24 px, from design `web/proposals/marks/working/web/<app>-mark.svg`,
inlined, with its colours from `--halite-mark-tile` and `--halite-mark-ink` (set by the app's
`@halite/tokens` stylesheet). The frame doesn't tint it.
