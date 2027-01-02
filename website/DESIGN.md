# Website design

A normal, plain website that does a few things very well. It should feel like the apps: calm, green, and easy to trust.

## Rules

- **One special thing.** The fern unrolls once when the home page opens. Nothing else moves by itself, and nothing fades in on scroll
- **Show, don't claim.** The timeline on the home page really works, and the pictures are the real app
- **Say what isn't done.** No release, no invented numbers, no quotes from people who don't exist
- **No decoration around text:** no labels above headings, no rows of identical cards, no gradients, no arrows on links

## Color

Green carries meaning: the main button, where you are, and what you can move. One section of the home page is solid green. Neutrals lean slightly green. Every color is a variable at the top of `src/style.css`, with a light and a dark value, and the site follows the system setting. Text needs a contrast of at least 4.5.

## Type

Schibsted Grotesk everywhere, served from the site. The one exception is the note scribbled over the headline, in Gochi Hand (Yomogi in Japanese). Headings are bold and tight, but never tighter than -0.04em or bigger than 92px. Reading text is 17 or 18px, up to about 70 characters a line. Japanese uses the reader's own system font, looser and smaller.

## Layout

- 1120px wide, with 24px at the edges. The docs text column is 680px, and the blog's is 672px
- The opening and the end of the home page are centered. Everything else starts at the left
- Leave room for German: no fixed widths on text
- On phones, screenshots are cropped to the part that matters

## Controls

At least 44px tall when alone, a visible outline for the keyboard, and a small press on buttons. Menus take 160ms. `prefers-reduced-motion` turns movement off.
