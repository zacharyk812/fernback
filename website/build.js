// Builds the whole site into dist/. `npm start` also serves it.
import { cpSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync, existsSync } from 'node:fs'
import { createServer } from 'node:http'
import { dirname, extname, join, normalize } from 'node:path'
import { marked } from 'marked'
import { frond } from './frond.js'

const repo = 'https://github.com/zacharyk812/fernback'
const release = JSON.parse(readFileSync('release.json', 'utf8'))
// Set BASE to /fernback when the site lives at zacharyk812.github.io/fernback.
const base = process.env.BASE ?? ''
const link = path => base + path

const leaf = { dark: 'var(--frond-dark)', light: 'var(--frond-light)', stem: 'var(--frond-stem)' }
// Takes the colour of the text around it.
const mark = readFileSync('../brand/mark.svg', 'utf8').trim().replace(/#[0-9a-f]{6}/, 'currentColor').replace('<svg', '<svg aria-hidden="true"')

// Each visitor sees the parts for their own system. Without scripts, that's the Mac.
const systems = { mac: 'Mac', windows: 'Windows', linux: 'Linux' }
const only = (os, html, tag = 'span') => `<${tag} class="only-${os}">${html}</${tag}>`
const each = (parts, tag) => Object.entries(parts).map(([os, html]) => only(os, html, tag)).join('')
// ?os=windows shows another system, for links and for testing. A choice made with the switch is remembered.
const detect = `(() => {
  const all = ${JSON.stringify(Object.keys(systems))}, asked = new URLSearchParams(location.search).get('os')
  let saved = null
  try { saved = localStorage.getItem('os') } catch {}
  const agent = navigator.userAgent
  const own = /Windows/.test(agent) ? 'windows' : /Linux|X11|CrOS/.test(agent) && !/Android/.test(agent) ? 'linux' : 'mac'
  const show = os => {
    document.documentElement.dataset.os = os
    document.querySelectorAll('[data-show]').forEach(b => b.setAttribute('aria-pressed', b.dataset.show === os))
  }
  show([asked, saved, own].find(os => all.includes(os)))
  addEventListener('DOMContentLoaded', () => show(document.documentElement.dataset.os))
  addEventListener('click', event => {
    const os = event.target.closest?.('[data-show]')?.dataset.show
    if (!os) return
    show(os)
    try { localStorage.setItem('os', os) } catch {}
  })
})()`
const switcher = `<div class="switch" role="group" aria-label="Show Fernback for">${Object.entries(systems).map(([os, name]) => `<button type="button" data-show="${os}" aria-pressed="${os === 'mac'}">${name}</button>`).join('')}</div>`

function page({ path, title, description, body, className = '' }) {
  const nav = (href, text) => `<a href="${link(href)}"${path.startsWith(href) ? ' aria-current="page"' : ''}>${text}</a>`
  const html = `<!doctype html>
<html lang="en" data-os="mac">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<meta name="description" content="${description}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${description}">
<meta name="color-scheme" content="light dark">
<link rel="icon" href="${link('/icon.svg')}" type="image/svg+xml">
<link rel="preload" href="${link('/grotesk.woff2')}" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${link('/style.css')}">
<script>${detect}</script>
</head>
<body class="${className}">
<a class="skip" href="#main">Skip to content</a>
<header class="top wrap">
<a class="brand" href="${link('/')}">${mark}Fernback</a>
<nav aria-label="Main">${nav('/docs/', 'Docs')}${nav('/download/', 'Download')}<a href="${repo}">GitHub</a></nav>
</header>
<main id="main">${body}</main>
<footer class="wrap">
<span>Open source under the Mozilla Public License 2.0</span>
<nav aria-label="Footer"><a href="${link('/docs/')}">Docs</a><a href="${link('/download/')}">Download</a><a href="${repo}">Source code</a><a href="${link('/docs/privacy/')}">Privacy</a><a href="${repo}/security/policy">Security</a></nav>
</footer>
</body>
</html>`
  const file = join('dist', path, 'index.html')
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, html)
}

const buttons = release.version
  ? `<a class="button only-mac" href="${release.mac}">Download for Mac</a><a class="button only-windows" href="${release.windows}">Download for Windows</a><a class="button only-linux" href="${link('/docs/command-line/')}">Get the command line</a><a class="button quiet" href="${link('/download/')}">Other systems</a>`
  : `${each({ mac: 'Download for Mac', windows: 'Download for Windows' }, 'span').replace(/<span class="(only-\w+)">(.*?)<\/span>/g, (_, only, text) => `<a class="button ${only}" href="${link('/download/')}">${text}</a>`)}<a class="button only-linux" href="${link('/docs/command-line/')}">Get the command line</a><a class="button quiet" href="${repo}">View the source</a>`
const notice = release.version ? `Version ${release.version}` : 'In development. There is no release yet.'

const picture = (os, name, alt) => {
  const image = theme => `/shots/${os}-${name}-${theme}.png`
  if (!existsSync('public' + image('light'))) throw new Error(`missing public${image('light')}`)
  const bytes = readFileSync('public' + image('light'))
  const [width, height] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
  // Lazy, so that nobody downloads the pictures for other systems.
  return `<picture><source srcset="${link(image('dark'))}" media="(prefers-color-scheme: dark)"><img src="${link(image('light'))}" width="${width}" height="${height}" alt="${alt}" loading="lazy"></picture>`
}

// Until the Windows app has pictures of its own, say that these are from the Mac.
const hasWindows = existsSync('public/shots/windows-overview-light.png')
const shot = (name, alt, terminal) => `<div class="shot">${only('mac', picture('mac', name, alt), 'div')}${only('windows', hasWindows ? picture('windows', name, alt) : `${picture('mac', name, alt)}<p class="note">This is the Mac app. The Windows app is still being built.</p>`, 'div')}${only('linux', `<pre class="terminal"><code>${terminal.replace(/^\$ .*$/gm, line => `<b>${line}</b>`)}</code></pre>`, 'div')}</div>`

const terminal = {
  overview: `$ fernback backup
Backed up all 1284 files, 48213 new bytes. Snapshot d26370c8

$ fernback prove
50 restored and identical, 0 restored but changed on disk since

$ fernback search garden
d26370c8          5120 B  modified 2026-12-30 13:09:12  /home/ana/Documents/Garden plan.txt
91be04fa         48733 B  modified 2026-11-06 12:33:40  /home/ana/Pictures/Garden.jpg  (deleted)`,
  browse: `$ fernback history "Garden plan.txt"
d26370c8  5120 B  modified 2026-12-30 13:09  current
db366bbb  4096 B  modified 2026-12-28 15:33  older
5fd61c02  2048 B  modified 2026-09-21 17:33  older

$ fernback restore "Garden plan.txt" \\
    --snapshot db366bbb --to ~/Restored
Restored to /home/ana/Restored/Garden plan.txt`,
}

function home() {
  const plant = [
    { x: 250, y: 640, len: 560, lean: -0.1, bend: 0.5 },
    { x: 240, y: 642, len: 360, lean: -0.75, bend: -0.7 },
    { x: 262, y: 642, len: 360, lean: 0.6, bend: 0.8 },
  ]
  const body = `
<section class="hero wrap">
<h1>Everything grows back.</h1>
<p class="lead">Fernback saves your files every hour, and lets you go back to any version. ${each({ mac: 'It’s an open source backup app, made to feel at home on your Mac.', windows: 'It’s an open source backup app, made to feel at home on Windows.', linux: 'It’s open source and works in your terminal. A desktop app is planned.' })}</p>
<p class="actions">${buttons}</p>
<p class="note">${notice}</p>
${switcher}
<div class="stage"><svg class="plant" viewBox="0 0 520 640" aria-hidden="true">${plant.map(p => frond({ ...p, ...leaf })).join('')}</svg>${shot('overview', 'Fernback’s main window, showing the last backup, the next one, and the space left on the drive', terminal.overview)}</div>
</section>

<section class="wrap split">
<div><h2>Go back to any hour.</h2><p>Pick a moment and browse your folders the way they were. Search finds files you deleted, too. Restoring never overwrites anything: you get a copy beside what’s there.</p><p><a href="${link('/docs/restore/')}">How restoring works</a></p></div>
${shot('browse', 'Browsing a folder as it was on an earlier day', terminal.browse)}
</section>

<section class="wrap">
<h2>It checks its own work.</h2>
<p class="wide">Most people find out a backup is broken when they need it. Fernback restores up to 50 random files a day and compares them with the originals. If any fail, it tells you and stops deleting old backups until they pass.</p>
<ol class="keep">
<li><b>Two days</b><span>Every hourly backup</span><i style="--n:48"></i></li>
<li><b>30 days</b><span>One full backup a day</span><i style="--n:30"></i></li>
<li><b>After that</b><span>One a week, for good</span><i style="--n:16"></i></li>
</ol>
</section>

<section class="wrap facts">
<div><h3>Your drive, your files</h3><p>Back up to any external drive. No account, no subscription, no cloud. Everything is encrypted with your password.</p></div>
<div><h3>Unplug whenever you like</h3><p>Fernback waits, then catches up when the drive is back. If three days pass without a backup, it says so.</p></div>
<div><h3>Leave whenever you like</h3><p>Backups use the <a href="https://restic.net">restic</a> format. You can open them without Fernback, on Mac, Windows, or Linux.</p></div>
<div><h3>Read every line</h3><p>All of it is open source, from the app to the agent that runs in the background. No telemetry unless you turn it on.</p></div>
</section>

<section class="wrap end"><h2>Your files deserve a second chance.</h2><p class="actions">${buttons}</p><p class="note">${notice}</p></section>`
  page({ path: '/', title: 'Fernback: open source backup for Mac and Windows', description: 'Hourly, encrypted backups to your own drive, tested every day.', body, className: 'home' })
}

function download() {
  const row = (os, needs, url, format) => `<li class="for-${os}"><div><h2>${systems[os]}</h2><p>${needs}</p></div>${url ? `<a class="button" href="${url}">Download ${format}</a>` : '<span class="soon">Not released yet</span>'}</li>`
  const body = `<div class="wrap narrow"><h1>Download Fernback</h1>
<p class="lead">${release.version ? `Version ${release.version}.` : `Fernback is still being built, so there’s nothing to install yet. <a href="${repo}">Watch the project on GitHub</a> to hear about the first release.`}</p>
<ul class="downloads">${row('mac', 'Apple silicon and Intel', release.mac, '.dmg')}${row('windows', 'Windows 10 and 11', release.windows, '.msi')}${row('linux', 'A desktop app comes after Mac and Windows', null)}</ul>
<h2>Try the command line</h2><p>The part that makes backups already works in a terminal${each({ mac: ' on your Mac', windows: ', on Mac and Linux for now', linux: ' on Linux' })}. It’s a prototype, so don’t use it as your only backup. <a href="${link('/docs/command-line/')}">Build it from source</a>.</p>
</div>`
  page({ path: '/download/', title: 'Download Fernback', description: 'Get Fernback for Mac and Windows.', body })
}

// The order of pages in the docs.
const groups = [
  ['Start here', ['index', 'how-it-works', 'faq']],
  ['Using Fernback', ['restore', 'drives', 'what-is-kept', 'what-is-skipped']],
  ['Trust', ['privacy', 'without-fernback', 'known-limits']],
  ['Advanced', ['command-line']],
]

function docs() {
  const all = groups.flatMap(([, names]) => names).map(name => {
    const source = readFileSync(`docs/${name}.md`, 'utf8')
    const title = source.match(/^# (.+)$/m)[1]
    return { name, title, source, path: name === 'index' ? '/docs/' : `/docs/${name}/` }
  })
  const written = readdirSync('docs').length
  if (written !== all.length) throw new Error('a page in docs/ is missing from the list of groups')
  all.forEach((doc, i) => {
    const heads = []
    const renderer = {
      heading({ tokens, depth }) {
        const text = this.parser.parseInline(tokens)
        if (depth === 1) return `<h1>${text}</h1>`
        const id = text.toLowerCase().replace(/<[^>]+>|&[^;]+;|[^\w\s-]/g, '').trim().replace(/\s+/g, '-')
        if (depth === 2) heads.push([id, text])
        return `<h${depth} id="${id}">${text}</h${depth}>`
      },
      link({ href, tokens }) {
        return `<a href="${href.startsWith('/') ? link(href) : href}">${this.parser.parseInline(tokens)}</a>`
      },
    }
    const html = marked.use({ renderer }).parse(doc.source)
    const side = groups.map(([group, names]) => `<h2>${group}</h2><ul>${names.map(n => {
      const d = all.find(d => d.name === n)
      return `<li><a href="${link(d.path)}"${d === doc ? ' aria-current="page"' : ''}>${d.title}</a></li>`
    }).join('')}</ul>`).join('')
    const step = (d, word) => d ? `<a href="${link(d.path)}"><small>${word}</small>${d.title}</a>` : '<span></span>'
    const body = `<div class="wrap docs">
<details class="side" open><summary>All pages</summary><nav aria-label="Docs">${switcher}${side}</nav></details>
<article>${html}<div class="steps">${step(all[i - 1], 'Previous')}${step(all[i + 1], 'Next')}</div><p class="note"><a href="${repo}/edit/main/website/docs/${doc.name}.md">Edit this page</a></p></article>
${heads.length > 1 ? `<nav class="toc" aria-label="On this page"><h2>On this page</h2><ul>${heads.map(([id, t]) => `<li><a href="#${id}">${t}</a></li>`).join('')}</ul></nav>` : ''}
</div><script>if(matchMedia('(max-width: 900px)').matches)document.querySelector('.side').open=false</script>`
    page({ path: doc.path, title: `${doc.title} · Fernback docs`, description: `${doc.title}. Help for Fernback, the open source backup app.`, body })
  })
}

rmSync('dist', { recursive: true, force: true })
mkdirSync('dist')
cpSync('public', 'dist', { recursive: true })
cpSync('node_modules/@fontsource-variable/schibsted-grotesk/files/schibsted-grotesk-latin-wght-normal.woff2', 'dist/grotesk.woff2')
writeFileSync('dist/style.css', readFileSync('style.css', 'utf8'))
cpSync('../brand/icon.svg', 'dist/icon.svg')
home()
download()
docs()
page({ path: '/404', title: 'Page not found', description: 'This page doesn’t exist.', body: `<div class="wrap narrow"><h1>That page isn’t here.</h1><p class="lead">And this one doesn’t grow back. Try the <a href="${link('/')}">home page</a> or the <a href="${link('/docs/')}">docs</a>.</p></div>` })
cpSync('dist/404/index.html', 'dist/404.html')
rmSync('dist/404', { recursive: true })

// Every link to our own site must lead somewhere.
const files = readdirSync('dist', { recursive: true }).filter(f => f.endsWith('.html'))
for (const file of files) {
  for (const [, url] of readFileSync(join('dist', file), 'utf8').matchAll(/(?:href|src|srcset)="(\/[^"#]*)/g)) {
    const target = join('dist', url.slice(base.length), url.endsWith('/') ? 'index.html' : '')
    if (!existsSync(target)) throw new Error(`${file} links to ${url}, which doesn't exist`)
  }
}
console.log(`Built ${files.length} pages`)

if (process.argv.includes('--serve')) {
  const types = { '.html': 'text/html', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' }
  createServer((request, response) => {
    let path = normalize(new URL(request.url, 'http://localhost').pathname)
    if (path.endsWith('/')) path += 'index.html'
    const file = join('dist', path)
    const found = existsSync(file) && extname(file)
    response.writeHead(found ? 200 : 404, { 'Content-Type': types[extname(file)] ?? 'text/html' })
    response.end(readFileSync(found ? file : 'dist/404.html'))
  }).listen(4321, '127.0.0.1', () => console.log('http://localhost:4321'))
}
