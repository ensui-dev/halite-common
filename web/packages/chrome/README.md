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

The account slot and the Admin group are holes: everything else in the frame is static shell.
The app marks aren't designed yet (D12); until they are, an app passes its own placeholder.
