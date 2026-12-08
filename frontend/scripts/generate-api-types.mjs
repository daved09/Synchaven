// Generates src/api/schema.gen.ts from the backend's OpenAPI description (`synchaven openapi`).
// With --check it only compares and fails if the file is out of date (CI).
//
// The backend is run with `cargo run`; set SYNCHAVEN_BIN to use a binary that is already built.

import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync } from 'node:fs'
import openapiTS, { astToString } from 'openapi-typescript'

const target = new URL('../src/api/schema.gen.ts', import.meta.url)
const backend = new URL('../../backend/Cargo.toml', import.meta.url).pathname
const check = process.argv.includes('--check')

const [cmd, args] = process.env.SYNCHAVEN_BIN
  ? [process.env.SYNCHAVEN_BIN, ['openapi']]
  : ['cargo', ['run', '--quiet', '--manifest-path', backend, '--', 'openapi']]
const spec = JSON.parse(execFileSync(cmd, args, { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }))

const header =
  '// Generated from the backend\'s OpenAPI description by scripts/generate-api-types.mjs – do not edit.\n' +
  '// Run `npm run gen:api` after changing a documented route or its types in the backend.\n\n'
const generated = header + astToString(await openapiTS(spec))

let current = ''
try {
  current = readFileSync(target, 'utf8')
} catch {
  // not generated yet
}
if (check) {
  if (current !== generated) {
    console.error('src/api/schema.gen.ts is out of date: run `npm run gen:api` and commit the result.')
    process.exit(1)
  }
  console.log('src/api/schema.gen.ts is up to date.')
} else if (current !== generated) {
  writeFileSync(target, generated)
  console.log('Wrote src/api/schema.gen.ts')
}
