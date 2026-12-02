---
name: lobby-companion-theme
description: Create or edit a theme for Lobby Companion, the League of Legends champ select and in-game overlay app. Use when the user asks for a Lobby Companion theme, skin or look, wants to change the app's colors, shapes, layout or overlay widgets, or pastes a theme JSON or an LCT1 code to change.
---

# Lobby Companion themes

A theme is one JSON file. It changes the look of the whole app: the window (home, tier list, champ select, post-game) and the in-game overlay (colors, formats, positions and brand-new widgets). It never changes data or features.

## Workflow

1. **Understand the request.** If the user gave a style ("cyberpunk", "like this screenshot", "paper and ink"), go ahead: do not interview them. Ask one question only if there is nothing to go on. When editing, start from the theme they gave you and change only what they asked.
2. **Decide the look before writing JSON**: palette (background, panel, text, accent, good, bad), shape language (sharp, soft, pill), type, and one signature idea, such as a side menu, tier bands or a ring in the overlay. A good theme changes *formats*, not just colors.
3. **Write the JSON.** Look fields up in `reference.md`: names, options and ranges are exact, and unknown fields are ignored. Include only what differs from the default.
4. **Validate** if you can run code: `node scripts/validate.mjs path/to/theme.json`. It checks every field and the CSS, and measures contrast; run it, no need to read it. Fix everything it prints and run it again. It does not check where widgets sit or whether `good` and `bad` look alike: that is up to you. (`theme.schema.json` is for editors; `reference.md` has the same information.)
5. **Deliver it.**
   - You can write files: save it as `<id>.json` where the user said, otherwise in the themes folder. On Windows it is `%APPDATA%\dev.nickmaglowsch.lobbycompanion\themes`. The studio picks it up in about a second and previews every screen live, so keep editing the same file as the user reacts. If that folder does not exist, ask where to save it.
   - You cannot: answer with the complete JSON in a single ```json block. The user pastes it in the theme studio (palette button → AI → paste the answer).

To publish it for everyone, the user clicks **Publish** in the studio (author and a description of at least 10 letters are required) or opens a pull request at `nickmaglowsch/lobby-companion-themes`. Do not open it for them unless they ask.

## Shape of the file

```json
{
  "format": "lobby-companion-theme/1",
  "id": "neon-tide",
  "name": "Neon Tide",
  "author": "",
  "description": "Deep violet with cyan neon, sharp corners and a side menu.",
  "colors": { "bg": "#0d0718", "panel": "#171026", "accent": "#22e1ff" },
  "shape": { "radius": 0, "control": 0, "icon": 2 },
  "type": { "headTransform": "lowercase", "headSpacing": 0.08 },
  "effects": { "background": "linear-gradient(160deg, #1a0b33, transparent 60%)" },
  "app": { "nav": "side", "navStyle": "block", "navIcons": "both", "window": [960, 700] },
  "tiers": { "view": "cards", "grade": "hex", "icon": 32 },
  "overlay": {
    "style": { "skin": "edge" },
    "widgets": { "cs": { "variant": "ring", "versus": "bars" } },
    "custom": [
      { "id": "clock", "pos": [0.47, 0.02], "node": { "type": "text", "text": "{time}", "size": 18, "weight": 800 } }
    ]
  },
  "css": "[data-ui=\"match-row\"] { border-radius: 0; }"
}
```

To start from a complete theme, copy one of the published themes: https://github.com/nickmaglowsch/lobby-companion-themes/tree/main/themes (`voltagem.json` uses most fields).

`id` is also the file name (a-z, 0-9 and -). `hextec` and `voltagem` are the app's own themes: use another id. Give the theme its own name, and do not copy logos, brand names or game art into it.

## Rules the app enforces

- **Colors**: `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `hsl()`, `oklch()` and similar, or `transparent`. No color names, no `var()`. An empty string means "inherit" where the default is empty.
- **CSS values** (`effects.*`, `shadow`): one value, such as a gradient, a shadow or `var(--asset-name)`.
- **App mark**: the top bar starts with the Lobby Companion icon. To put your own mark there (a crest, a symbol), draw it as an image asset and set `effects.logo` to `var(--asset-name)` (and `effects.logoSize` if it should be bigger); do not paint it into the top bar with CSS.
- **No network**: no `url()`, `image-set()`, `@import` or `@font-face`. Put files in `assets`: inline `<svg …>…</svg>` (best: you can write it), or base64 `data:image/…` and `data:font/woff2`. Image `bg` becomes `var(--asset-bg)`; a font asset is used by its name. SVG may not have scripts, events, `<image>`, `foreignObject` or links.
- **Free CSS** (`css` for the window, `overlayCss` for the overlay): no backslashes (type "★", not an escape), no `<`, and only `@media`, `@supports`, `@container`, `@keyframes` and `@layer`. Select with the `[data-ui="…"]` hooks. For the page root write `:scope`, not `:root` or `html`. Your rules beat the app's without `!important`. A problem in the CSS rejects the whole theme.
- Parts marked `data-lc-safe` (confirmations, credits) cannot be styled.
- Prefer fields over CSS. A theme with CSS asks for confirmation before banning or hovering a pick, and some people add themes without it: it should still look finished with `css` removed.

## Making it look good

- **Contrast.** `text` on `bg` and on `panel`: at least 7:1. `muted`: at least 4.5:1. `onAccent` on `accent`: at least 4.5:1. Text is 11 to 13 px, so thin or dim text disappears.
- **Meaning.** `good` and `bad` carry information (win/loss, above/below average), and so do `ally` and `enemy`. Keep each pair clearly different from each other and from `accent`, also for color-blind players: vary lightness, not only hue.
- Ranks, tiers, rarities and damage types have their own colors. Keep them recognizable (gold is golden) and tune them to the palette.
- **Light themes** work: set `app.scheme` to "light" and `bg`, `panel`, `panel2`, `line`, `active`, `text`, `muted`, `onAccent`, and darken every semantic color. The overlay inherits those colors, and it usually reads better dark: set every color of `overlay.style` (`bg`, `border`, `text`, `muted`, `accent`, `good`, `bad`, `ally`, `enemy`, `gold`) for a dark box.
- **The overlay sits over a moving, colorful game.** Keep box opacity at 0.7 or more, or use the `bare` skin with bold, bright text. Keep it small: the player is playing. Do not cover the center (0.35 to 0.65 in both axes), the minimap (bottom right, from about x 0.86, y 0.75), the ability bar (bottom center, y above 0.85) or the score (top right, above y 0.05).
- **Space.** The window is small. With `nav: "side"` set `app.window` to at least [860, 640]. Draft layouts do not scroll: with `type.scale` above 1.1 or big paddings, set a bigger `window`.
- **System parts are yours too.** Scrollbars (`effects.scrollbar`, `scrollbarHover`, `scrollbarTrack`, `scrollbarSize`, `scrollbarRadius`), the keyboard focus ring (`focus`), selected text (`selection`), inputs and their drop-down lists (`inputBg`) and checkboxes and sliders (`control`). Empty colors follow the palette; set them when the defaults clash (a square theme wants `scrollbarRadius` 0, a light theme a darker thumb).
- `type.family`: end with a generic family. Fonts that are not installed fall back, and base64 fonts make the theme heavy.
- Theme limit: 3 MB in total, 1.5 MB per asset, 64 KB per stylesheet. A theme people share as a code should be under 20 KB.

## Custom widgets

`overlay.custom` builds new widgets from a small tree (`row`, `col`, `text`, `bar`, `ring`, `icon`, `image`, `line`) and the data listed in `reference.md`. That list is complete on purpose: the app follows Riot's rules, so there are no enemy cooldowns, no ultimates, no MMR, and team gold shows only while the scoreboard key is held. If the user asks for other data, say it is not available and offer the closest thing.

A widget of your own can replace a default one: hide the original with `"show": false`.

```json
{
  "id": "farm",
  "pos": [0.88, 0.06],
  "style": { "skin": "glass", "accent": "#22e1ff" },
  "node": {
    "type": "row", "gap": 8,
    "children": [
      { "type": "ring", "value": "cs.perMin", "max": 10, "size": 48 },
      { "type": "col", "gap": 0, "children": [
        { "type": "text", "text": "FARM", "size": 10, "color": "muted" },
        { "type": "text", "text": "{cs.total} CS", "size": 17, "weight": 800 }
      ] }
    ]
  }
}
```

## Before you deliver

- [ ] `format`, `id` and `name` are there, and `id` is the file name
- [ ] every field exists in `reference.md`, with a listed option or a value in range
- [ ] contrast checked, `good`/`bad` and `ally`/`enemy` told apart
- [ ] the overlay does not cover the center, the minimap or the abilities
- [ ] it still works without `css`
- [ ] the validator passes, if you can run it

Then tell the user in two or three lines what you made, what to look at first in the preview, and one thing they might want to adjust.
