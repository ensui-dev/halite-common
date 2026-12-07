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
