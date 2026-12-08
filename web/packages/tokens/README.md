# @halite/tokens

The design tokens as CSS, generated from the design workspace's `tokens/` (DTCG 2025.10, the
single source; design decision D21). Don't edit the CSS: change the tokens there, then run

```sh
python3 web/scripts/build-tokens.py <design workspace>/tokens
```

and review the CSS difference in the pull request. `css/SOURCE` names the design commit.

- `css/<app>.css` (`id`, `deploy`, `fleet`, `projects`, `desk`, `dash`, `vault`): every token as
  `--halite-…`, with that app's accent in `--halite-color-accent`. Light on `:root`; dark when the
  system is dark and the person didn't choose Light, or when they chose Dark
  (`<html data-theme="dark">`, set by `@halite/chrome`'s theme script); the high-contrast pair under
  `prefers-contrast: more`. The overlay shadow exists only in light themes (D17).
- `css/type.css`: the type roles as classes (`.title-page`, `.body`, `.detail`, `.mono`…), from
  the design's `type.md`.

An app imports its own stylesheet once, in its root layout:

```ts
import "@halite/tokens/css/deploy.css";
import "@halite/tokens/css/type.css";
```

## Web-only additions

Two values the design states outside `tokens/`; the build script writes them into every app's
stylesheet (see `WEB_ROW` and `MARKS` in `web/scripts/build-tokens.py`).

**`--halite-size-row-web`:** the height of a two-line web row: padding `space.scale.3` above and
below, one `title.row` line, the `space.scale.1` gap and one `detail` line. It's a `calc()` of those
tokens, so 72 px at the
default text size, growing with the reader's text size. Use it for row skeletons and row minimums
on the web; `--halite-size-row-android-*` and `--halite-size-row-ios` are for the phones only.

**`--halite-mark-ink`:** the colour of the app's top-bar mark (D25, the salt cube, 2026-12-08),
the 24 × 24 px `<app>-mark.svg` from the design's `web/proposals/marks/working/web/`, inlined,
which draws in this one variable. It's set beside the theme, so the mark follows the theme menu
(`data-theme`) as well as the system. More contrast makes it stronger: it takes the app's more-contrast accent (D14). `--halite-mark-tile` and
`--halite-mark-edge` are gone with the letter tiles.

| App | Light tile / letters | Dark tile / letters |
|---|---|---|
| Deploy, Fleet | `#007a70` / `#ffffff` | `#002622` / `#04c5b5` |
| ID | `#0050a0` / `#ffffff` | `#102034` / `#91c1ff` |
| Vault | `#1d565f` / `#ffffff` | `#00252a` / `#3ba9ba` |
| Halite (suite) | `#173142` / `#ffffff` | `#11212c` / `#c4dff3` |

Projects, Desk and Dash have no mark yet, so their stylesheets don't set these: the mark SVGs carry
their light pair as the `var()` fallback. The suite's own pages (halite.sh) have no app stylesheet
here; they set the Halite pair themselves, in the same places (`:root`, the dark media query on
`:root:not([data-theme="light"])`, and `[data-theme="dark"]`).
