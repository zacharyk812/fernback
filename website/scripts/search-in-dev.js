import { existsSync, readFileSync } from 'node:fs'
import { join, normalize } from 'node:path'

// The search index only exists after a build, so `npm run dev` serves the last one.
export default () => ({
  name: 'search-in-dev',
  hooks: {
    'astro:server:setup': ({ server }) => server.middlewares.use((request, response, next) => {
      const path = normalize(new URL(request.url, 'http://localhost').pathname)
      const file = join('dist', path)
      if (!path.startsWith('/pagefind/') || !existsSync(file)) return next()
      response.setHeader('Content-Type', path.endsWith('.js') ? 'text/javascript' : 'application/octet-stream')
      response.end(readFileSync(file))
    }),
  },
})
