# Fernback website

The home page, downloads, docs, and blog, in English, German, Spanish, French, and Japanese. Built with [Astro](https://astro.build) into plain files, so any web host can serve it. It makes no requests to other sites.

```sh
npm ci
npm run dev      # http://localhost:4321, updates as you type
npm run build    # builds into dist/, then checks links and translations
npm run preview  # serves the build
```

Search needs an index, which `npm run build` makes. `npm run dev` uses the last one.

## Change something

| What | Where |
|---|---|
| Docs | `src/content/docs/<language>/`. List new pages in `src/lib/docs.ts` |
| Blog posts | `src/content/blog/<language>/` |
| Everything else you can read | `src/i18n/<language>.ts` |
| Version and download links | `src/release.json`. While `version` is `null`, the site says there is no release |
| Look | `src/style.css`, following [DESIGN.md](DESIGN.md) |

Set `SITE` to the address it will live at, and `BASE` to its folder if it isn't at the top.

## Languages

Write in English first. A page without a translation shows the English one and says so, but the build fails until every language has it, so nothing is forgotten.

To add a language, add it to `src/i18n/locales.js` and `src/i18n/index.ts`, then copy and translate `src/i18n/en.ts` and both `content` folders. Once a native speaker has checked a language, empty its `translation.unchecked`.

In Markdown, link to `/docs/restore/` as if everything were in English. Links go to the reader's own language by themselves.

## Mac, Windows, and Linux

Each page shows the parts for the visitor's own system, and remembers a choice made with the switch. Add `?os=windows` (or `mac`, `linux`) to an address to see another one.

- Screenshots are `public/shots/<mac|windows>-<overview|browse>-<light|dark>.png`. Without the Windows ones, Windows visitors see one picture of the Mac app and a note
- In docs, wrap text in `<div class="only-windows">` with an empty line after it, and another before `</div>`
