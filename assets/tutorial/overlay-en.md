# Making your own overlay style

1. Open `example.css` (same folder) in Notepad.
2. Change colors, sizes or shapes. Save it as a `.css` file.
3. In Henosis: LiveChat > Overlay > **Upload CSS**, pick your file, then press **Save**.
4. The OBS overlay updates within 2 seconds. Your style is layered on top of the selected theme.

## What you can change

| Selector | Part |
|---|---|
| `#list` | Message list (position, spacing) |
| `.m` | One message row |
| `.m.odd` | Alternate rows |
| `.m.gift`, `.m.system` | Gift and system messages |
| `.who`, `.n` | Sender name |
| `.p` | Platform logo |
| `.role` | Favorite/moderator/member/verified icon |
| `.a` | Gift amount label |
| `.emote`, `.giftimg` | Emotes and gift images |
| `#alert` | Large alert |

## Notes

- Add `!important` if a change does not show.
- Maximum file size is 200 KB. CSS only; HTML and JavaScript are not run.
- Do not use CSS from sources you do not trust: CSS can load images from the internet.
- Something broke? Press **Remove style**, then Save.
