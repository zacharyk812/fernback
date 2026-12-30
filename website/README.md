# Fernback website

The home page, downloads, and docs. It makes no requests to other sites.

```sh
npm ci
npm start    # builds into dist/ and serves it at http://localhost:4321
```

- Docs are the Markdown files in `docs/`. List new ones in `groups` in `build.js`
- `release.json` holds the version and download links. While `version` is `null`, the site says there is no release
- App screenshots go in `public/shots`, as `overview` and `browse`, each with `-light.png` and `-dark.png`
- The build fails if a link inside the site is broken

## Mac, Windows, and Linux

Each page shows the parts for the visitor's own system, and remembers a choice made with the switch. Add `?os=windows` (or `mac`, `linux`) to an address to see another one.

- Screenshots are `public/shots/<mac|windows>-<overview|browse>-<light|dark>.png`. Without the Windows ones, Windows visitors see the Mac app and a note
- In docs, wrap text in `<div class="only-windows">` with an empty line after it, and another before `</div>`
