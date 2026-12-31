import rss from '@astrojs/rss'
import type { APIContext } from 'astro'
import { eachLocale, translated, use, type Locale } from '../../../i18n'
export const getStaticPaths = eachLocale
export async function GET({ props, site }: APIContext) {
  const { locale } = props as { locale: Locale }
  const { t, to } = use(locale)
  const posts = await translated('blog', locale)
  return rss({
    title: 'Fernback', description: t.blog.description, site: site!, customData: `<language>${locale}</language>`,
    items: posts.map(({ name, entry }) => ({ title: entry.data.title, description: entry.data.description, pubDate: entry.data.date, link: to(`/blog/${name}/`) })),
  })
}
