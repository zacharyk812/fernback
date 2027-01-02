import type { Strings } from '../i18n'

// The order of pages in the docs.
export const groups: [keyof Strings['docs']['groups'], string[]][] = [
  ['start', ['index', 'how-it-works', 'faq']],
  ['using', ['restore', 'drives', 'what-is-kept', 'what-is-skipped']],
  ['trust', ['privacy', 'without-fernback', 'known-limits']],
  ['advanced', ['command-line']],
]
export const order = groups.flatMap(([, names]) => names)
export const docPath = (name: string) => (name === 'index' ? '/docs/' : `/docs/${name}/`)
