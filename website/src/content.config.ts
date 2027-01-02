import { glob } from 'astro/loaders'
import { defineCollection } from 'astro:content'
import { z } from 'astro/zod'

// Files are <language>/<name>.md. A missing translation falls back to English.
const load = (base: string) => glob({ base, pattern: '**/*.md', generateId: ({ entry }) => entry.replace(/\.md$/, '') })

export const collections = {
  docs: defineCollection({ loader: load('src/content/docs'), schema: z.object({ title: z.string(), description: z.string() }) }),
  blog: defineCollection({ loader: load('src/content/blog'), schema: z.object({ title: z.string(), description: z.string(), date: z.coerce.date() }) }),
}
