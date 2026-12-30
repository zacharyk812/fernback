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
const mark = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 22C6 13 8 4 15 4a4 4 0 0 1 0 8 2.4 2.4 0 0 1 0-4.8" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"/><path d="M7 15.5C4.500 15.500 2.500 14 2 11.500c2.700-.300 4.800.900 5.600 2.600M7.800 10.500C5.800 9.800 4.600 8 4.700 5.700c2.300.500 3.900 1.900 4.300 3.500" fill="currentColor"/></svg>`

function page({ path, title, description, body, className = '' }) {
  const nav = (href, text) => `<a href="${link(href)}"${path.startsWith(href) ? ' aria-current="page"' : ''}>${text}</a>`
  const html = `<!doctype html>
<html lang="en">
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
  ? `<a class="button" href="${release.mac}">Download for Mac</a><a class="button quiet" href="${release.windows}">Download for Windows</a>`
  : `<a class="button" href="${link('/download/')}">Download</a><a class="button quiet" href="${repo}">View the source</a>`
const notice = release.version ? `Version ${release.version}` : 'In development. There is no release yet.'

const shot = (name, alt, className = '') => {
  const image = theme => `/shots/${name}-${theme}.png`
  if (!existsSync('public' + image('light'))) throw new Error(`missing public${image('light')}`)
  const bytes = readFileSync('public' + image('light'))
  const [width, height] = [bytes.readUInt32BE(16), bytes.readUInt32BE(20)]
  return `<picture class="shot ${className}"><source srcset="${link(image('dark'))}" media="(prefers-color-scheme: dark)"><img src="${link(image('light'))}" width="${width}" height="${height}" alt="${alt}"></picture>`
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
<p class="lead">Fernback saves your files every hour, and lets you go back to any version. It’s an open source backup app, made to feel at home on Mac and Windows.</p>
<p class="actions">${buttons}</p>
<p class="note">${notice}</p>
<div class="stage"><svg class="plant" viewBox="0 0 520 640" aria-hidden="true">${plant.map(p => frond({ ...p, ...leaf })).join('')}</svg>${shot('overview', 'Fernback’s main window, showing the last backup, the next one, and the space left on the drive')}</div>
</section>

<section class="wrap split">
<div><h2>Go back to any hour.</h2><p>Pick a moment and browse your folders the way they were. Search finds files you deleted, too. Restoring never overwrites anything: you get a copy beside what’s there.</p><p><a href="${link('/docs/restore/')}">How restoring works</a></p></div>
${shot('browse', 'Browsing a folder as it was on an earlier day')}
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
  const row = (name, needs, url, format) => `<li><div><h2>${name}</h2><p>${needs}</p></div>${url ? `<a class="button" href="${url}">Download ${format}</a>` : '<span class="soon">Not released yet</span>'}</li>`
  const body = `<div class="wrap narrow"><h1>Download Fernback</h1>
<p class="lead">${release.version ? `Version ${release.version}.` : `Fernback is still being built, so there’s nothing to install yet. <a href="${repo}">Watch the project on GitHub</a> to hear about the first release.`}</p>
<ul class="downloads">${row('Mac', 'Apple silicon and Intel', release.mac, '.dmg')}${row('Windows', 'Windows 10 and 11', release.windows, '.msi')}${row('Linux', 'After the Mac and Windows apps', null)}</ul>
<h2>Try the command line</h2><p>The part that makes backups already works in a terminal on Mac. It’s a prototype, so don’t use it as your only backup. <a href="${link('/docs/command-line/')}">Build it from source</a>.</p>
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
<details class="side" open><summary>All pages</summary><nav aria-label="Docs">${side}</nav></details>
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
writeFileSync('dist/icon.svg', `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><rect width="64" height="64" rx="15" fill="#1c5a3a"/><g transform="translate(9 7) scale(2.05)" color="#d8f0a8">${mark.replace(/<\/?svg[^>]*>/g, '')}</g></svg>`)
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
