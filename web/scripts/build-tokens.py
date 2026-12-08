#!/usr/bin/env python3
"""Builds packages/tokens/css from the design workspace's tokens (DTCG 2025.10 with its resolver).

Usage: python3 scripts/build-tokens.py <path to the design workspace's tokens/ folder>

Writes, for each app in the resolver:
- css/<app>.css: every token as a `--halite-…` custom property. Light values on :root; dark under
  `prefers-color-scheme: dark` unless the person chose Light, and under `[data-theme="dark"]`; the
  high-contrast pair under `prefers-contrast: more` with the same guards. Only colour roles change
  between themes, so the theme blocks hold only those.
- css/type.css: the type roles as classes (`.title-page`, `.body`, `.mono`…), the same for every app.

Two web-only additions that the design states outside tokens/, written here so a rebuild keeps them:
- `--halite-size-row-web`, a two-line web row's height, computed from the tokens (WEB_ROW below);
- `--halite-mark-tile` and `--halite-mark-ink`, the top-bar mark's colours for the apps that have a
  web mark (MARKS below), light on :root and dark in the dark blocks; and `--halite-mark-edge`, the
  dark tile's 1 px inside edge, in the dark blocks only (light sets none, so the SVG draws none).

The design workspace has no remote, so CI can't run this: the output is committed, and the design
commit it came from is written into css/SOURCE. Run it again after a token change and review the
CSS difference in the pull request.
"""

import copy
import json
import os
import re
import subprocess
import sys

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "packages", "tokens", "css")
ALIAS = re.compile(r"^\{([^{}]+)\}$")

# A two-line web row (design web/components.md rows; pattern 8): padding space.scale.3 above and
# below, a title.row line, the space.scale.1 gap and a detail line. 72 px at the default 16 px text
# size, and it grows with the reader's text size. The Android and iOS row sizes are for the phones only.
WEB_ROW = ("--halite-size-row-web: calc(2 * var(--halite-space-scale-3)"
           " + var(--halite-type-title-row-size) * var(--halite-type-title-row-line-height)"
           " + var(--halite-space-scale-1)"
           " + var(--halite-type-detail-size) * var(--halite-type-detail-line-height));")

# The top-bar mark's colours (D25), from the design's web/proposals/marks/working/README.md, "Web
# favicon set": (light tile, light letters), (dark tile, dark letters, dark edge). The dark tiles are
# about 1.08:1 against the dark surfaces, so in dark the tile gets an edge: the letters' colour
# mixed 60 % into the tile (2026-12-08). More contrast keeps the same pairs. Apps without a web mark yet (projects, desk, dash) get none: their CSS falls back.
MARKS = {
    "deploy": (("#007a70", "#ffffff"), ("#002622", "#04c5b5", "#02857a")),
    "fleet": (("#007a70", "#ffffff"), ("#002622", "#04c5b5", "#02857a")),
    "id": (("#0050a0", "#ffffff"), ("#102034", "#91c1ff", "#5d81ae")),
    "vault": (("#1d565f", "#ffffff"), ("#00252a", "#3ba9ba", "#237480")),
}


def mark(app, dark):
    if app not in MARKS:
        return []
    if not dark:
        tile, ink = MARKS[app][0]
        return [f"--halite-mark-tile: {tile};", f"--halite-mark-ink: {ink};"]
    tile, ink, edge = MARKS[app][1]
    return [f"--halite-mark-tile: {tile};", f"--halite-mark-ink: {ink};", f"--halite-mark-edge: {edge};"]


def main(tokens_dir):
    tokens_dir = os.path.abspath(tokens_dir)
    resolver = json.load(open(os.path.join(tokens_dir, "halite.resolver.json"), encoding="utf-8"))
    if resolver.get("version") != "2025.10":
        sys.exit("the resolver isn't DTCG 2025.10")

    def load(ref):
        return json.load(open(os.path.join(tokens_dir, ref["$ref"]), encoding="utf-8"))

    def merge(a, b):
        for k, v in b.items():
            if isinstance(v, dict) and isinstance(a.get(k), dict) and "$value" not in v and "$value" not in a[k]:
                merge(a[k], v)
            else:
                a[k] = copy.deepcopy(v)
        return a

    def resolve(inputs):
        tree = {}
        for step in resolver["resolutionOrder"]:
            kind, name = step["$ref"].split("/")[1:]
            if kind == "sets":
                for src in resolver["sets"][name]["sources"]:
                    merge(tree, load(src))
            else:
                mod = resolver["modifiers"][name]
                for src in mod["contexts"][inputs.get(name, mod.get("default"))]:
                    merge(tree, load(src))
        return tree

    def flatten(node, path, inherited, out):
        if "$value" in node:
            out[".".join(path)] = (node.get("$type", inherited), node["$value"])
            return
        t = node.get("$type", inherited)
        for k, v in node.items():
            if k == "$root" and isinstance(v, dict):
                flatten(v, path, t, out)
            elif not k.startswith("$") and isinstance(v, dict):
                flatten(v, path + [k], t, out)

    def deref(tokens, val, seen=()):
        if isinstance(val, str) and ALIAS.match(val):
            ref = ALIAS.match(val).group(1)
            if ref in seen or ref not in tokens:
                raise SystemExit(f"bad alias {ref}")
            return deref(tokens, tokens[ref][1], seen + (ref,))
        if isinstance(val, dict):
            return {k: deref(tokens, v, seen) for k, v in val.items()}
        if isinstance(val, list):
            return [deref(tokens, v, seen) for v in val]
        return val

    def tokens_for(theme, app):
        flat = {}
        flatten(resolve({"theme": theme, "app": app}), [], None, flat)
        return {name: (t, deref(flat, v)) for name, (t, v) in flat.items()}

    def var(name):
        return "--halite-" + name.replace(".", "-")

    def dim(name, v):
        # Type and space scale with the reader's font size (rem); the rest stays in px.
        if v["unit"] == "rem":
            return f"{v['value']:g}rem"
        if name.startswith(("type", "space")):
            return f"{v['value'] / 16:g}rem"
        return f"{v['value']:g}px"

    def family(v):
        names = v if isinstance(v, list) else [v]
        return ", ".join(n if n in ("system-ui", "sans-serif", "monospace", "ui-monospace") else f'"{n}"' for n in names)

    def color(v):
        if v.get("alpha", 1) < 1:
            r, g, b = (round(c * 255) for c in v["components"]) if v.get("colorSpace") == "srgb" else (
                int(v["hex"][i:i + 2], 16) for i in (1, 3, 5))
            return f"rgb({r} {g} {b} / {v['alpha']:g})"
        return v["hex"]

    def declarations(tokens, only_colour=False):
        lines = []
        for name, (t, v) in sorted(tokens.items()):
            if only_colour and t != "color":
                continue
            if t == "color":
                lines.append(f"{var(name)}: {color(v)};")
            elif t == "dimension":
                lines.append(f"{var(name)}: {dim(name, v)};")
            elif t == "duration":
                lines.append(f"{var(name)}: {v['value']:g}{v['unit']};")
            elif t == "cubicBezier":
                lines.append(f"{var(name)}: cubic-bezier({', '.join(f'{x:g}' for x in v)});")
            elif t == "fontFamily":
                lines.append(f"{var(name)}: {family(v)};")
            elif t == "number":
                lines.append(f"{var(name)}: {v:g};")
            elif t == "shadow":
                parts = v if isinstance(v, list) else [v]
                lines.append(f"{var(name)}: " + ", ".join(
                    f"{dim(name, p['offsetX'])} {dim(name, p['offsetY'])} {dim(name, p['blur'])} {dim(name, p['spread'])} {color(p['color'])}"
                    for p in parts) + ";")
            elif t == "transition":
                lines.append(f"{var(name)}-duration: {v['duration']['value']:g}{v['duration']['unit']};")
                lines.append(f"{var(name)}-easing: cubic-bezier({', '.join(f'{x:g}' for x in v['timingFunction'])});")
            elif t == "typography":
                lines.append(f"{var(name)}-size: {dim('type', v['fontSize'])};")
                lines.append(f"{var(name)}-line-height: {v['lineHeight']:g};")
                lines.append(f"{var(name)}-weight: {v['fontWeight']};")
            else:
                raise SystemExit(f"{name}: no CSS for token type {t}")
        return lines

    def no_shadows(tokens):
        # D17: the overlay shadow is for web light mode only; dark themes use surface steps.
        return [f"{var(name)}: none;" for name, (t, _) in sorted(tokens.items()) if t == "shadow"]

    def block(selector, lines, indent=""):
        inner = "\n".join(f"{indent}  {line}" for line in lines)
        return f"{indent}{selector} {{\n{inner}\n{indent}}}"

    head = ("/* Generated by halite-common web/scripts/build-tokens.py from the design tokens; don't edit.\n"
            "   Source: see SOURCE. */\n")
    apps = list(resolver["modifiers"]["app"]["contexts"])
    os.makedirs(OUT, exist_ok=True)
    for app in apps:
        light, dark = tokens_for("light", app), tokens_for("dark", app)
        light_hc, dark_hc = tokens_for("light-hc", app), tokens_for("dark-hc", app)
        for other in (dark, light_hc, dark_hc):
            if {k for k, (t, _) in other.items() if t != "color"} != {k for k, (t, _) in light.items() if t != "color"}:
                raise SystemExit(f"{app}: themes differ in more than colour")
        parts = [
            head,
            block(":root", ["color-scheme: light;"] + declarations(light) + [WEB_ROW] + mark(app, False)),
            "",
            "@media (prefers-color-scheme: dark) {",
            block(':root:not([data-theme="light"])', ["color-scheme: dark;"] + declarations(dark, True) + no_shadows(dark) + mark(app, True), "  "),
            "}",
            "",
            block(':root[data-theme="dark"]', ["color-scheme: dark;"] + declarations(dark, True) + no_shadows(dark) + mark(app, True)),
            "",
            "@media (prefers-contrast: more) {",
            block(":root", declarations(light_hc, True), "  "),
            "",
            "  @media (prefers-color-scheme: dark) {",
            block(':root:not([data-theme="light"])', declarations(dark_hc, True), "    "),
            "  }",
            "",
            block(':root[data-theme="dark"]', declarations(dark_hc, True), "  "),
            "}",
        ]
        with open(os.path.join(OUT, f"{app}.css"), "w", encoding="utf-8") as f:
            f.write("\n".join(parts) + "\n")

    # Type roles: classes named after the role (title.page -> .title-page).
    base = tokens_for("light", apps[0])
    roles = []
    for name, (t, v) in sorted(base.items()):
        if t != "typography":
            continue
        cls = name.removeprefix("type.").replace(".", "-")
        family_var = "--halite-font-mono" if "Mono" in " ".join(v["fontFamily"]) else "--halite-font-sans"
        lines = [
            f"font-family: var({family_var});",
            f"font-size: var({var(name)}-size);",
            f"line-height: var({var(name)}-line-height);",
            f"font-weight: var({var(name)}-weight);",
        ]
        if family_var.endswith("mono") or cls.startswith("code"):
            lines.append("font-variant-numeric: tabular-nums;")
        roles.append(block(f".{cls}", lines))
    with open(os.path.join(OUT, "type.css"), "w", encoding="utf-8") as f:
        f.write(head + "\n" + "\n\n".join(roles) + "\n")

    commit = subprocess.run(["git", "-C", tokens_dir, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    dirty = subprocess.run(["git", "-C", tokens_dir, "status", "--porcelain", "."], capture_output=True, text=True).stdout.strip()
    if dirty:
        raise SystemExit("the design tokens have uncommitted changes: build from a commit")
    with open(os.path.join(OUT, "SOURCE"), "w", encoding="utf-8") as f:
        f.write(f"Design workspace tokens/ at commit {commit}\n")
    print(f"{len(apps)} apps, {len(base)} tokens each, from {commit[:7]}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
