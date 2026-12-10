# Theme reference

Generated from the app's own validator. Every field is optional: leave out what should stay at the default.

## `colors`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `bg` | color | `"#010a13"` | Window background. |
| `panel` | color | `"#0a1428"` | Cards, bars, buttons. |
| `panel2` | color | `"#091428"` | Recessed areas: table headers, inputs, icon placeholders. |
| `line` | color | `"#1e2328"` | Dividers and card borders. |
| `active` | color | `"#1e282d"` | Background of the selected tab, hovered row, primary button. |
| `text` | color | `"#f0e6d2"` | Main text. |
| `muted` | color | `"#a09b8c"` | Secondary text. |
| `accent` | color | `"#c8aa6e"` | Accent: headings, selection, chart line. |
| `accentDim` | color | `"#785a28"` | Muted accent: input, button and icon borders. |
| `onAccent` | color | `"#010a13"` | Text on top of the accent color. |
| `good` | color | `"#2fbf71"` | Positive: win, up, above average. |
| `bad` | color | `"#e84057"` | Negative: loss, down, below average. |
| `warn` | color | `"#e5a93b"` | Warnings. |
| `physical` | color | `"#e07a3f"` | Physical damage. |
| `magic` | color | `"#4a9fe8"` | Magic damage. |
| `mixed` | color | `"#b07ae0"` | Mixed damage champions. |
| `trueDamage` | color | `"#e8e8e8"` | True damage. |
| `ally` | color | `"#5cb8ff"` | Your team. |
| `enemy` | color | `"#ff6b7d"` | Enemy team. |
| `tierS` | color | `"#e5c76b"` | Tier list grade S. |
| `tierA` | color | `"#2fbf71"` | Tier list grade A. |
| `tierB` | color | `"#5cb8ff"` | Tier list grade B. |
| `tierC` | color | `"#a09b8c"` | Tier list grade C. |
| `tierD` | color | `"#ff6b7d"` | Tier list grade D. |
| `prismatic` | color | `"#b98cff"` | Prismatic augments. |
| `goldCard` | color | `"#e5c76b"` | Gold augments and gold amounts. |
| `silver` | color | `"#b8c4cc"` | Silver augments. |
| `build` | color | `"#ff9d5c"` | "Fits your build" and off-role marks. |
| `iron` | color | `"#a09b8c"` | Rank: Iron and unranked. |
| `bronze` | color | `"#c08457"` | Rank: Bronze. |
| `silverRank` | color | `"#b8c4cc"` | Rank: Silver. |
| `goldRank` | color | `"#e5c76b"` | Rank: Gold. |
| `platinum` | color | `"#4fc3b0"` | Rank: Platinum. |
| `emerald` | color | `"#2fbf71"` | Rank: Emerald. |
| `diamond` | color | `"#7fa8ff"` | Rank: Diamond. |
| `master` | color | `"#c77dff"` | Rank: Master. |
| `grandmaster` | color | `"#ff6b6b"` | Rank: Grandmaster. |
| `challenger` | color | `"#7fe0ff"` | Rank: Challenger. |

## `shape`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `radius` | number 0 to 28 (px) | `6` | Corner radius of cards and dialogs. |
| `control` | number 0 to 28 (px) | `4` | Corner radius of buttons, inputs and rows. |
| `icon` | number 0 to 50 (px) | `4` | Corner radius of champion, item and spell icons. |
| `pill` | number 0 to 28 (px) | `14` | Corner radius of navigation and filter pills. |
| `border` | number 0 to 4 (px) | `1` | Card border width. |
| `iconBorder` | number 0 to 4 (px) | `1` | Icon border width. |
| `gap` | number 0.6 to 1.6 | `1` | Spacing multiplier between cards and rows. |

## `type`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `family` | font stack | `"\"Segoe UI Variable Text\", \"Segoe UI\", system-ui, sans-serif"` | Text font stack. Installed fonts, generic families or a font asset's name. |
| `headFamily` | font stack | `"inherit"` | Heading font stack ("inherit" = same as text). |
| `scale` | number 0.85 to 1.25 | `1` | Text size multiplier. |
| `headScale` | number 0.8 to 1.6 | `1` | Extra multiplier for headings. |
| `headTransform` | "uppercase" "none" "lowercase" "capitalize" | `"uppercase"` | Heading letter case. |
| `headSpacing` | number -0.05 to 0.3 (em) | `0.04` | Heading letter spacing. |
| `headWeight` | number 300 to 900 | `700` | Heading weight. |
| `headColor` | color | `""` | Heading color. Empty = accent. |

## `effects`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `background` | CSS value | `"none"` | `background-image` of the window: gradients or var(--asset-name). |
| `panel` | CSS value | `"none"` | `background-image` of cards. |
| `topbar` | CSS value | `"none"` | `background-image` of the top bar or side rail. |
| `logo` | CSS value | `"none"` | `background-image` of the app mark at the start of the top bar (or side rail): var(--asset-name) of an image asset, e.g. a crest. "none" = the Lobby Companion icon. It turns gray while the League client is closed. |
| `logoSize` | number 12 to 40 (px) | `22` | Size of the app mark (a square; the image is fitted inside it). |
| `shadow` | CSS value | `"none"` | `box-shadow` of cards. |
| `dialogShadow` | CSS value | `"0 6px 24px rgb(0 0 0 / 0.6)"` | `box-shadow` of dialogs and floating notices. |
| `primary` | CSS value | `"none"` | `background-image` of the primary button. |
| `primaryBg` | color | `""` | Primary button background. Empty = active. |
| `primaryText` | color | `""` | Primary button text. Empty = accent. |
| `buttonBg` | color | `""` | Button background. Empty = panel. |
| `buttonBorder` | color | `""` | Button and input border. Empty = accentDim. |
| `cardBorder` | color | `""` | Card border. Empty = line. |
| `topbarBg` | color | `""` | Top bar or side rail background. Empty = panel. |
| `blur` | number 0 to 30 | `0` | Backdrop blur of cards (visible when `panel` is translucent). |
| `speed` | number 0 to 1 (s) | `0.15` | Hover transition time. |
| `scrollbar` | color | `""` | Scrollbar thumb. Empty = muted at 35%. |
| `scrollbarHover` | color | `""` | Scrollbar thumb while hovered or dragged. Empty = muted at 60%. |
| `scrollbarTrack` | color | `""` | Scrollbar track (the groove behind the thumb). Empty = transparent. |
| `scrollbarSize` | number 0 to 16 (px) | `8` | Scrollbar width. 0 hides them (the content still scrolls with the wheel). |
| `scrollbarRadius` | number 0 to 8 (px) | `8` | Corner radius of the scrollbar thumb. |
| `focus` | color | `""` | Keyboard focus ring. Empty = accent. |
| `selection` | color | `""` | Background of selected text. Empty = accent at 35%. |
| `inputBg` | color | `""` | Background of inputs, selects and their drop-down lists. Empty = panel. |
| `control` | color | `""` | Checkboxes, radio buttons and sliders. Empty = accent. |

## `app`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `scheme` | "dark" "light" | `"dark"` | Scrollbars, menus and other system controls. Use "light" when `bg` is light. |
| `nav` | "top" "side" | `"top"` | Menu in the top bar or in a side rail. With "side", set `window` to at least [860, 640]. |
| `navStyle` | "pill" "underline" "block" "text" | `"pill"` | How the selected menu entry is marked ("pill" uses `shape.pill`, "block" uses `shape.control`). |
| `navIcons` | "none" "both" "only" | `"none"` | Icons in the menu: none, with the text, or icons only. |
| `railWidth` | number 56 to 240 (px) | `148` | Side rail width (with nav "side"). |
| `window` | [width, height] from [720,636] to [1600,1000], or null | `null` | [width, height] of the main window. null = 720 × 636. Ignored in the classic layout. |

## `home`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `side` | "left" "right" | `"left"` | Side of the profile column. |
| `sideWidth` | number 230 to 460 (px) | `276` | Width of the profile column. |
| `sections` | list of "profile" "ranks" "progress" "evolution" "versus" | `["profile","ranks","progress","evolution","versus"]` | Profile column blocks, in order. Leave one out to hide it. |
| `ranks` | "columns" "stack" "hero" | `"columns"` | Solo and Flex rank cards: side by side, stacked, or big. |
| `chart` | "area" "line" | `"area"` | Rank evolution chart. |
| `rows` | "row" "compact" "tile" | `"row"` | Match history row format. |
| `summary` | true / false | `true` | Summary bar above the history. |

## `tiers`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `view` | "table" "rows" "cards" "groups" | `"table"` | Tier list format: table, separated rows, a grid of cards, or one band per grade (S, A, B…). |
| `columns` | list of "rank" "name" "wr" "delta" "pr" "br" "pctLane" "games" | `["rank","name","wr","delta","pr","br","pctLane","games"]` | Columns, in order (table and rows). |
| `grade` | "text" "badge" "shield" "hex" | `"text"` | Grade (S+, A…) style. |
| `icon` | number 16 to 56 (px) | `24` | Champion icon size. |

## `match`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `hero` | "bar" "banner" "card" | `"bar"` | Post-game header: slim bar, tall banner or card. |
| `splash` | true / false | `true` | Champion art in the header and in the summary cards. |
| `cardArt` | "icons" "glow" "plain" "splash" | `"icons"` | Background of the Economy and Map summary cards (Combat shows the champion art when `splash` is on): drawings of coins and a ward with a glow of the topic's color, only the glow, plain, or the champion art too. |
| `cards` | "ring" "number" "bar" | `"ring"` | Main number of each summary card: inside a ring, big and alone, or over a thick bar. |
| `tabs` | list of "performance" "progress" "summary" "scoreboard" "stats" "graphs" "timeline" | `["performance","progress","summary","scoreboard","stats","graphs","timeline"]` | Post-game tabs, in order. "performance" is an old name for "summary" (the performance chart is now inside it): either one shows that tab. |
| `tabStyle` | "underline" "pill" "block" | `"underline"` | How the selected tab is marked. |
| `tips` | "edge" "card" "plain" | `"edge"` | Format of the "what you could improve" lines. |
| `mirror` | true / false | `false` | Swap the two columns under the summary cards. |
| `chart` | "area" "line" | `"area"` | Timeline chart. |

## `draft`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `layout` | "" "phase" "grid" "tabs" | `""` | Champ select layout. Empty = the player's setting (the classic layout always wins). |
| `mirror` | true / false | `false` | Swap the build columns. |
| `steps` | "pill" "bar" "dots" | `"pill"` | Bans → pick → build steps format. |

## `overlay.style`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `skin` | "panel" "flat" "glass" "outline" "edge" "bare" | `"panel"` | Default box style: panel (border), flat, glass (light sheen; the game behind cannot be blurred), outline (no fill), edge (accent on one side), bare (text only). |
| `bg` | color | `""` | Box background. Empty = colors.bg. |
| `border` | color | `""` | Box border. Empty = accent at 55%. |
| `text` | color | `""` | Text. Empty = colors.text. |
| `muted` | color | `""` | Secondary text. Empty = colors.muted. |
| `accent` | color | `""` | Highlight. Empty = colors.accent. |
| `good` | color | `""` | Positive. Empty = colors.good. |
| `bad` | color | `""` | Negative. Empty = colors.enemy (brighter than colors.bad, for text over the game). |
| `ally` | color | `""` | Your team. Empty = colors.ally. |
| `enemy` | color | `""` | Enemy team. Empty = colors.enemy. |
| `gold` | color | `""` | Gold amounts. Empty = colors.goldCard. |
| `radius` | number 0 to 28 | `4` | Corner radius of the boxes. |
| `borderWidth` | number 0 to 4 | `1` | Border width. |
| `opacity` | number 0 to 1.3 | `1` | Background opacity multiplier. |
| `shadow` | CSS value | `"none"` | `box-shadow` of the boxes. |
| `family` | font stack | `"\"Segoe UI\", system-ui, sans-serif"` | Font stack. |
| `weight` | number 300 to 900 | `600` | Text weight. |
| `scale` | number 0.6 to 2 | `1` | Size multiplier of every widget. |

## `overlay.widgets`

Every widget takes these fields:

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `show` | true / false | `true` | false hides the widget. A theme can only hide: it never turns on a feature the player disabled. |
| `skin` | "" "panel" "flat" "glass" "outline" "edge" "bare" | `""` | Box style. Empty = `overlay.style.skin`. |
| `scale` | number 0.5 to 2.5 | `1` | Size multiplier of the whole widget: this is how to make one bigger or smaller. |
| `opacity` | number 0 to 1 | `1` | Background opacity multiplier (text stays opaque). |
| `bg` | color | `""` | Box background. Empty = inherit. |
| `border` | color | `""` | Border color. Empty = inherit. |
| `text` | color | `""` | Text color. Empty = inherit. |
| `accent` | color | `""` | Highlight color. Empty = inherit. |

Movable widgets (`cs`, `item`, `goal`, `spells`, `scout`, `cards`, `graph`, `skill`, `objectives`, `opponent`, `stats`, `trinket`) also take `pos`: [x, y] of the top-left corner, as fractions of the game screen (0 to 1). null = default place. A position the player dragged wins over it. The others follow something the game draws.

### `overlay.widgets.cs`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "line" "stack" "ring" "bar" | `"line"` | CS per minute: one line, a big number over its label, a ring (full at 10/min) or a bar. |
| `versus` | "table" "bars" "chips" | `"table"` | Format of the live comparison shown under the CS. |

### `overlay.widgets.item`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "row" "stack" "icon" "text" | `"row"` | Next item reminder; the item against the enemy team (anti-heal, armor or magic resist) shows under it, in its own line (`.counter`). |

### `overlay.widgets.goal`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "bar" "line" | `"bar"` | Focus goal (with a progress bar or one line) and the achievement pop-up under it. |

### `overlay.widgets.spells`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "rows" "icons" | `"rows"` | Enemy summoner spell timers (opt-in feature). |

### `overlay.widgets.scout`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "table" "compact" "cards" | `"table"` | Both teams' ranks, in the loading screen and while holding the scoreboard key. |

### `overlay.widgets.cards`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "list" "compact" "icons" | `"list"` | ARAM: Mayhem augment list, while holding the scoreboard key. |

### `overlay.widgets.graph`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "area" "line" "bars" | `"area"` | Team item-gold graph, under the scoreboard (or at `pos`). |
| `thickness` | number 1 to 6 | `2` | Line width in px. |

### `overlay.widgets.inhib`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "box" "pill" "ring" "text" | `"box"` | Inhibitor timers, over the minimap. |

### `overlay.widgets.lane`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "box" "pill" "text" "bar" | `"box"` | Gold difference per lane, in the middle of the scoreboard. |

### `overlay.widgets.offer`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "chip" "banner" "badge" | `"chip"` | Offered augment marks, above each card (opt-in feature). |

### `overlay.widgets.skill`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "key" "line" | `"key"` | Next ability to level up from the imported build's skill order (only with a point to spend): a key box or one line. |

### `overlay.widgets.objectives`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "list" "line" | `"list"` | Map timers, highlighted in the last minute: Dragon and Baron respawn after a kill, Voidgrubs and Rift Herald spawn, and the next cannon wave (each one has its own setting). One per line or all in one line. |

### `overlay.widgets.opponent`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "line" "stack" | `"line"` | You minus your lane opponent: CS, level and item gold, in one line or stacked. |

### `overlay.widgets.stats`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "line" "stack" | `"line"` | Your KDA, kill participation and vision per minute, in one line or stacked. |

### `overlay.widgets.trinket`

| Field | Type | Default | What it does |
| --- | --- | --- | --- |
| `variant` | "line" "icon" | `"line"` | Warning when you have no trinket: icon and text, or just the icon. |

## `overlay.custom`

A list of up to 12 widgets of your own: `{ "id", "when", "pos", "style", "node" }`. `when` is "always" or "tab" (only while the scoreboard key is held). `style` takes the fields every widget takes. A widget only shows while all the data it uses is available and the player keeps that feature on.

Node types (up to 40 nodes, 6 levels):

- `row`, `col`: `children`, `gap` (px), `align` (start, center, end)
- `text`: `text` with data in braces ("{cs.perMin} CS/min"), `size`, `weight`, `color`, `upper`
- `bar`: `value` (a data name without braces), `max`, `width`, `height`, `color`
- `ring`: `value`, `max`, `size`, `color` (shows the value in the middle)
- `icon`: icon of the next item; `size`
- `image`: `asset` (name of an image asset), `width`, `height`
- `line`: the team gold line; `width`, `height`, `color`

`color` is a color or one of `text`, `muted`, `accent`, `good`, `bad`, `ally`, `enemy`, `gold`.

Data (there is no other):

- `{time}`: Game time (mm:ss). E.g. "14:18".
- `{cs.total}`: Your CS. E.g. "85".
- `{cs.perMin}`: Your CS per minute. E.g. "5.9".
- `{item.name}`: Next item you can afford. E.g. "Sunfire Aegis".
- `{item.cost}`: Its remaining cost. E.g. "650".
- `{versus.tier}`: Rank of the live comparison. E.g. "Platinum".
- `{versus.cs.mine}`: Your CS in the comparison. E.g. "85".
- `{versus.cs.reference}`: Average CS at this minute. E.g. "94".
- `{versus.takedowns.mine}`: Your kills + assists. E.g. "9".
- `{versus.takedowns.reference}`: Average kills + assists. E.g. "4.9".
- `{versus.deaths.mine}`: Your deaths. E.g. "2".
- `{versus.deaths.reference}`: Average deaths. E.g. "1.7".
- `{inhib.next}`: Time until the next inhibitor respawns. E.g. "2:34".
- `{gold.diff}`: Team item-gold difference (only while the scoreboard key is held). E.g. "+2,800".

## CSS hooks

In `css`, select with `[data-ui="name"]`:

- `topbar`: top bar (or side rail) of every screen
- `logo`: app mark at the start of the top bar (gray while the client is closed: [data-ui="logo"][data-off])
- `nav`: menu
- `subbar`: second line of the bar in champ select
- `search`: champion search box and its result list
- `home`: home screen
- `home-profile`: player name and icon
- `home-ranks`: rank cards
- `home-evolution`: rank chart card
- `home-versus`: you vs the next rank
- `home-progress`: focus goals card
- `next-rule`: home card with the rule (one focus) for your next game
- `stop-rule`: home line when your stop rule is reached (top of the session)
- `progress`: progress screen
- `progress-focus`: focus card
- `progress-goal`: one focus goal
- `progress-weeks`: goals per week card
- `progress-pillars`: pillars card
- `progress-achievement`: one achievement
- `progress-records`: personal records
- `match-progress`: post-game progress tab
- `home-history`: match history column
- `home-summary`: history summary bar
- `match-row`: one match of the history
- `rank`: rank screen (opened from the rank chart)
- `rank-seasons`: season list of the rank screen
- `rank-chart`: selected season: tiles and chart
- `team-list`: both teams next to the build (champions; player names in game)
- `live-rule`: this game's rule, above the teams while the game loads and runs
- `tiers`: tier list screen
- `tiers-filters`: lane, name and rank filters
- `tiers-list`: tier list body
- `tier-grade`: grade (S+, A…)
- `match`: post-game screen
- `match-hero`: post-game header
- `match-tabs`: post-game tabs
- `match-performance`: post-game chart of the chosen summary card (you against the comparison, minute by minute)
- `match-focus`: focus for the next game (one rule, top of the summary tab)
- `match-rule`: rule you took into this game and whether you kept it (top of the summary tab)
- `match-lost`: line with where the game was lost and the "worth rewatching" seal (summary tab)
- `match-replay`: moments to rewatch in the replay (timeline tab)
- `match-missed`: objectives and fights without you (timeline tab)
- `match-tip`: one "improve" or "went well" line
- `match-death-map`: map of your deaths (timeline tab)
- `death-tags`: cause pills of one death (improve line and timeline)
- `match-card`: one summary card (ring and bars)
- `match-table`: stats table of the ten champions
- `match-team`: one team of the scoreboard
- `match-graph`: graph card
- `settings-nav`: settings sections menu
- `settings-row`: one setting
- `backup-cloud`: history backup: cloud block in the settings
- `backup-folder`: history backup: synced folder block
- `backup-file`: history backup: export/import block
- `settings-card`: one overlay feature in the settings
- `draft`: champ select screen (any layout)
- `draft-steps`: bans → pick → build steps
- `draft-build`: build area
- `draft-bans`: bans area
- `draft-picks`: pick suggestions area
- `draft-insights`: game plan (which phase each team is stronger in) and your history against each enemy
- `own-plan`: your plan: rules and stats from your own saved games, inside the game plan area
- `own-rule`: your rule for the next game, top of your plan
- `pick-card`: one pick suggestion
- `ban-card`: one ban suggestion
- `runes`: rune page
- `item`: one item
- `augments`: ARAM: Mayhem augment list
- `bench`: ARAM bench
- `dialog`: settings and rune editor dialogs
- `settings`: settings form
- `notice`: notices
- `update`: update banner

In `overlayCss`:

- `o-cs`: overlay widget `cs`
- `o-item`: overlay widget `item`
- `o-goal`: overlay widget `goal`
- `o-spells`: overlay widget `spells`
- `o-scout`: overlay widget `scout`
- `o-cards`: overlay widget `cards`
- `o-graph`: overlay widget `graph`
- `o-inhib`: overlay widget `inhib`
- `o-lane`: overlay widget `lane`
- `o-offer`: overlay widget `offer`
- `o-skill`: overlay widget `skill`
- `o-objectives`: overlay widget `objectives`
- `o-opponent`: overlay widget `opponent`
- `o-stats`: overlay widget `stats`
- `o-trinket`: overlay widget `trinket`
- `o-custom`: any custom widget (also has data-id="<its id>")

Inside them, `img`, `button`, `h2`, `b`, `svg` and `button[aria-pressed="true"]` (selected) are stable. Class names are not: do not use them. Every color, shape and text field is also a variable:

`colors.bg` = `var(--bg)`, `colors.panel` = `var(--panel)`, `colors.panel2` = `var(--panel-2)`, `colors.line` = `var(--line)`, `colors.active` = `var(--active)`, `colors.text` = `var(--text)`, `colors.muted` = `var(--muted)`, `colors.accent` = `var(--gold)`, `colors.accentDim` = `var(--gold-dim)`, `colors.onAccent` = `var(--on-accent)`, `colors.good` = `var(--good)`, `colors.bad` = `var(--bad)`, `colors.warn` = `var(--warn)`, `colors.physical` = `var(--physical)`, `colors.magic` = `var(--magic)`, `colors.mixed` = `var(--mixed)`, `colors.trueDamage` = `var(--true)`, `colors.ally` = `var(--ally)`, `colors.enemy` = `var(--enemy)`, `colors.tierS` = `var(--tier-s)`, `colors.tierA` = `var(--tier-a)`, `colors.tierB` = `var(--tier-b)`, `colors.tierC` = `var(--tier-c)`, `colors.tierD` = `var(--tier-d)`, `colors.prismatic` = `var(--prismatic)`, `colors.goldCard` = `var(--card-gold)`, `colors.silver` = `var(--card-silver)`, `colors.build` = `var(--build)`, `colors.iron` = `var(--rank-iron)`, `colors.bronze` = `var(--rank-bronze)`, `colors.silverRank` = `var(--rank-silver)`, `colors.goldRank` = `var(--rank-gold)`, `colors.platinum` = `var(--rank-platinum)`, `colors.emerald` = `var(--rank-emerald)`, `colors.diamond` = `var(--rank-diamond)`, `colors.master` = `var(--rank-master)`, `colors.grandmaster` = `var(--rank-grandmaster)`, `colors.challenger` = `var(--rank-challenger)`, `shape.radius` = `var(--r-md)`, `shape.control` = `var(--r-sm)`, `shape.icon` = `var(--r-icon)`, `shape.pill` = `var(--r-pill)`, `shape.border` = `var(--bw)`, `shape.iconBorder` = `var(--ibw)`, `shape.gap` = `var(--gap)`, `type.family` = `var(--font)`, `type.headFamily` = `var(--font-head)`, `type.scale` = `var(--fs)`, `type.headScale` = `var(--hs)`, `type.headTransform` = `var(--h-case)`, `type.headSpacing` = `var(--h-space)`, `type.headWeight` = `var(--h-weight)`, `type.headColor` = `var(--h-color)`, `effects.background` = `var(--bg-image)`, `effects.panel` = `var(--panel-image)`, `effects.topbar` = `var(--topbar-image)`, `effects.logo` = `var(--logo-image)`, `effects.logoSize` = `var(--logo-size)`, `effects.shadow` = `var(--shadow)`, `effects.dialogShadow` = `var(--dialog-shadow)`, `effects.primary` = `var(--primary-image)`, `effects.primaryBg` = `var(--primary-bg)`, `effects.primaryText` = `var(--primary-text)`, `effects.buttonBg` = `var(--btn-bg)`, `effects.buttonBorder` = `var(--btn-border)`, `effects.cardBorder` = `var(--card-border)`, `effects.topbarBg` = `var(--topbar-bg)`, `effects.blur` = `var(--backdrop)`, `effects.speed` = `var(--speed)`, `effects.scrollbar` = `var(--sb-thumb)`, `effects.scrollbarHover` = `var(--sb-hover)`, `effects.scrollbarTrack` = `var(--sb-track)`, `effects.scrollbarSize` = `var(--sb-size)`, `effects.scrollbarRadius` = `var(--sb-radius)`, `effects.focus` = `var(--focus)`, `effects.selection` = `var(--selection)`, `effects.inputBg` = `var(--input-bg)`, `effects.control` = `var(--control-accent)`, `app.scheme` = `var(--scheme)`, `app.railWidth` = `var(--rail)`, `home.sideWidth` = `var(--home-side)`, `tiers.icon` = `var(--tier-icon)`.

Overlay: `bg` = `var(--o-bg)`, `border` = `var(--o-border)`, `text` = `var(--o-text)`, `muted` = `var(--o-muted)`, `accent` = `var(--o-accent)`, `good` = `var(--o-good)`, `bad` = `var(--o-bad)`, `ally` = `var(--o-ally)`, `enemy` = `var(--o-enemy)`, `gold` = `var(--o-gold)`, `radius` = `var(--o-r)`, `borderWidth` = `var(--o-bw)`, `opacity` = `var(--o-op)`, `shadow` = `var(--o-shadow)`, `family` = `var(--o-font)`, `weight` = `var(--o-weight)`, `scale` = `var(--o-scale)`. Sizes in the overlay should be multiplied by `var(--k)` (the game's HUD scale): `font-size: calc(14px * var(--k))`.
