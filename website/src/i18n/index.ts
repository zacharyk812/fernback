import { getCollection } from 'astro:content'
import { locales } from './locales.js'
import en from './en'
import de from './de'
import es from './es'
import fr from './fr'
import ja from './ja'

export { locales }
export type Locale = keyof typeof locales
export type Strings = typeof en
const strings: Record<Locale, Strings> = { en, de, es, fr, ja }
export const codes = Object.keys(locales) as Locale[]

const base = import.meta.env.BASE_URL.replace(/\/$/, '')
export const file = (path: string) => base + path
export const url = (locale: Locale, path: string) => file((locale === 'en' ? '' : `/${locale}`) + path)

/** One page per language. Use in a page's getStaticPaths. */
export const eachLocale = () => codes.map(locale => ({ params: { locale: locale === 'en' ? undefined : locale }, props: { locale } }))

export const use = (locale: Locale) => ({ t: strings[locale], to: (path: string) => url(locale, path) })

/** Every English entry, translated where possible. */
export async function translated(collection: 'docs' | 'blog', locale: Locale) {
  const all = await getCollection(collection)
  const find = (l: Locale, name: string) => all.find(e => e.id === `${l}/${name}`)
  return all.filter(e => e.id.startsWith('en/')).map(e => {
    const name = e.id.slice(3)
    const own = find(locale, name)
    return { name, entry: own ?? e, language: own ? locale : ('en' as Locale) }
  })
}

/** Points links in Markdown at the reader's own language. */
export const localize = (html: string, locale: Locale) => html.replace(/href="(\/[^"]*)"/g, (_, path) => `href="${url(locale, path)}"`)
