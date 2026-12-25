// Vuetify components are registered one by one in src/plugins/vuetify.ts. A missing one only shows as a runtime
// warning, so fail when a <v-…> / <V…> tag in a template is not registered. Runs before `npm run build`.

import { readFileSync, readdirSync } from 'node:fs'
import { join } from 'node:path'

const root = new URL('../src/', import.meta.url).pathname
const plugin = readFileSync(join(root, 'plugins/vuetify.ts'), 'utf8')
const registered = new Set(plugin.match(/components: \{([^}]*)\}/)?.[1].match(/\bV\w+/g))
const problems = new Set()

for (const file of readdirSync(root, { recursive: true }).filter((f) => f.endsWith('.vue'))) {
  for (const [, tag] of readFileSync(join(root, file), 'utf8').matchAll(/<(v-[a-z-]+|V[A-Z]\w*)/g)) {
    const name = tag.replace(/(^|-)([a-z])/g, (_, __, c) => c.toUpperCase())
    if (!registered.has(name)) problems.add(`src/${file}: <${tag}>`)
  }
}

if (problems.size) {
  console.error(`Not registered in src/plugins/vuetify.ts:\n${[...problems].join('\n')}`)
  process.exit(1)
}
console.log(`vuetify: ${registered.size} components registered – ok`)
