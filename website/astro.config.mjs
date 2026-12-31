import sitemap from '@astrojs/sitemap'
import { defineConfig } from 'astro/config'
import { locales } from './src/i18n/locales.js'
import searchInDev from './scripts/search-in-dev.js'

export default defineConfig({
  site: process.env.SITE ?? 'https://fernback.app',
  // Set BASE to /fernback when the site lives at zacharyk812.github.io/fernback.
  base: process.env.BASE ?? '/',
  trailingSlash: 'always',
  server: { port: 4321 },
  devToolbar: { enabled: false },
  markdown: { shikiConfig: { themes: { light: 'github-light-high-contrast', dark: 'github-dark-high-contrast' }, defaultColor: false } },
  integrations: [
    sitemap({ i18n: { defaultLocale: 'en', locales: Object.fromEntries(Object.keys(locales).map(l => [l, l])) } }),
    searchInDev(),
  ],
})
