# Making your own Senthym theme

A theme sets Senthym's colours, shapes, layout, font and background image. There are two ways to make one: in the app, or by writing a small text file. Both work on Linux, Windows and macOS.

## In the app (no files to edit)

1. Open **Settings → Appearance**.
2. Pick the theme closest to what you want in **Theme**.
3. Press **Customize** and change anything. You see it at once.
4. Type a name in **Theme name** and press **Save theme**.

**Save before choosing another theme**, or your changes are lost. **Reset theme** undoes your changes and puts every panel back. **Delete theme** removes a theme you saved.

What you can change:

| Group | Options |
| --- | --- |
| Background | Your own picture (PNG, JPEG or WebP) and how strongly it shows |
| Colors | Window, panels, cards, buttons, hover, menus, text, secondary text, accent, play button and icon, panel border |
| Shapes | Corner roundness of panels, cards, buttons and covers; spacing; row height; card size |
| Layout | Colour wash at the top of pages, text size, title style, list style |
| Extras | Glass panels and their glow, floating player, navigation in the library, player on top, library on the right, font |

## Writing a theme file

### 1. Create the file

Press **Open themes folder** and make a text file there ending in `.css`, for example `midnight.css`.

The folder is normally:

| System | Folder |
| --- | --- |
| Linux | `~/.local/share/senthym/themes` |
| Linux (Flatpak) | `~/.var/app/io.github.fabox_os.Senthym/data/senthym/themes` |
| Windows | `%APPDATA%\senthym\themes` |
| macOS | `~/Library/Application Support/senthym/themes` |

### 2. Start small

Only three colours are needed. The rest are worked out from them.

```css
/*
 * @name Midnight
 */
:root {
  --panel: #10131f;
  --text: #f2f4ff;
  --accent: #8ab4ff;
}
```

Open the **Theme** list and choose **Midnight**. After editing the file, choose the theme again to see the change.

### 3. Add what you like

A fuller example, a floating glass look:

```css
/*
 * @name Lagoon
 */
:root {
  --bg: #04121a;
  --panel: #102530;
  --text: #effcff;
  --muted: #9fc3cc;
  --accent: #4fe0d0;
  --play-bg: #c6fff7;
  --play-color: #052521;

  --panel-radius: 28px;
  --card-radius: 14px;
  --cover-radius: 12px;
  --gap: 14px;

  --glass: on;
  --glow: #136a66;
  --player: floating;
  --nav: sidebar;
}
```

## All settings

### Colours

Write them as `#rgb`, `#rrggbb` or `#rrggbbaa`.

| Setting | What it colours |
| --- | --- |
| `--bg` | The window behind the panels |
| `--panel` | Library, page and side panels |
| `--card` | Cards |
| `--raised` | Buttons and fields |
| `--hover` | What the pointer is over |
| `--popup` | Menus and dialogs |
| `--text` | Main text |
| `--muted` | Secondary text |
| `--faint` | Disabled things |
| `--accent` | Highlights and selected items |
| `--play-bg`, `--play-color` | Play button and its icon |
| `--panel-border` | A line around panels |
| `--glow` | The soft light behind glass panels |

### Shapes and sizes

| Setting | Values |
| --- | --- |
| `--panel-radius` | 0 to 40px |
| `--card-radius`, `--button-radius` | 0 to 30px |
| `--cover-radius` | 0 to 40px |
| `--gap` | 4 to 28px |
| `--row-height` | 46 to 68px |
| `--cover-size` | 120 to 260px |
| `--text-scale` | 0.8 to 1.5 |
| `--page-tint` | 0 to 100% |

### Layout and style

| Setting | Values |
| --- | --- |
| `--title-case` | `normal`, `upper`, `lower` |
| `--lists` | `plain`, `lines`, `stripes` |
| `--player` | `bottom`, `top`, `floating` |
| `--library` | `left`, `right` |
| `--nav` | `top`, `sidebar` (Home and history inside the library panel) |
| `--glass` | `on`, `off` |

### Picture and font

| Setting | Values |
| --- | --- |
| `--wallpaper` | Full path to a picture, in quotes |
| `--wallpaper-opacity` | 0.05 to 1 |
| `--font-file` | Full path to a `.ttf` or `.otf` file (up to 30 MB), in quotes |

```css
  --wallpaper: "/home/you/Pictures/sea.jpg";
  --wallpaper-opacity: 0.4;
```

## Colour files (`color.ini`)

Senthym also reads `.ini` files with several colour schemes in one. Each `[section]` is one theme, listed as *file name · section*. Colours have no `#`.

```ini
[Forest]
main    = 0f1a12
sidebar = 0a120c
text    = e8f5e9
subtext = a5c4a9
accent  = 66bb6a

[Sand]
main    = f4ecdd
text    = 2b2418
accent  = a35a1f
```

| Key | Used for |
| --- | --- |
| `main` | Panels |
| `sidebar` or `player` | Window behind the panels |
| `card`, `main-elevated` | Cards and buttons |
| `selected-row`, `highlight` | Hover |
| `text`, `subtext` | Main and secondary text |
| `accent` or `button` | Highlights |
| `play-button` | Play button |

The settings from the tables above work here too, without `--`, for example `panel-radius = 0`. A line starting with `;` is a comment.

## Sharing and importing

To share a theme, send its file. The other person presses **Import theme** and picks it.

A picture or font is **not** inside the theme file, only its path on your computer. Send it separately, and the other person selects it under **Customize**.

## Good to know

- Give each theme its own name. A file whose name matches a built-in theme is not listed.
- Text that would be unreadable is replaced by a readable colour.
- Values outside a range are brought back inside it, and unknown settings are ignored.
- CSS selectors, scripts and animations from other players' themes don't work; only the settings above.

## If your theme doesn't show up

- The file must end in `.css` or `.ini` and be in the themes folder (under 512 KB).
- A `.css` file needs a `:root { ... }` block, with `;` after each setting.
- Close the **Theme** list and open it again.
