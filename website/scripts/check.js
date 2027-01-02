// Fails the build if a link inside the site is broken, or a translation is missing something.
import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'
import { locales } from '../src/i18n/locales.js'

const base = (process.env.BASE ?? '').replace(/\/$/, ''), problems = new Set()
const read = path => readFileSync(join('dist', path), 'utf8')
const pages = new Map(readdirSync('dist', { recursive: true }).filter(f => f.endsWith('.html')).map(f => [f, read(f)]))
for (const [page, html] of pages) {
  for (const [, url] of html.matchAll(/\s(?:href|src|srcset)="([/#][^"]*)"/g)) {
    const [path, hash] = url.split('#')
    if (path && !path.startsWith(base + '/')) { problems.add(`${page}: ${url} is outside ${base}`); continue }
    const file = path ? path.slice(base.length + 1) + (path.endsWith('/') ? 'index.html' : '') : page
    if (!existsSync(join('dist', file))) problems.add(`${page}: ${url} doesn't exist`)
    else if (hash && !pages.get(file)?.includes(`id="${decodeURIComponent(hash)}"`)) problems.add(`${page}: nothing on the page is called #${hash}`)
  }
}

const shape = (value, path = '') => value && typeof value === 'object' ? Object.entries(value).flatMap(([k, v]) => shape(v, `${path}.${k}`)) : [path]
const strings = async code => shape((await import(`../src/i18n/${code}.ts`)).default)
const english = await strings('en')
for (const code of Object.keys(locales).slice(1)) {
  const own = await strings(code)
  for (const key of english) if (!own.includes(key)) problems.add(`${code}.ts has no ${key.slice(1)}`)
  for (const kind of ['docs', 'blog']) for (const name of readdirSync(`src/content/${kind}/en`)) {
    if (!existsSync(`src/content/${kind}/${code}/${name}`)) problems.add(`${kind}/${code}/${name} isn't translated`)
  }
}
if (problems.size) { console.error([...problems].join('\n')); process.exit(1) }
console.log(`Checked ${pages.size} pages`)
