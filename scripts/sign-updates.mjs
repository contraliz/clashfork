import { spawnSync } from 'node:child_process'
import { access, readFile, writeFile } from 'node:fs/promises'
import { homedir } from 'node:os'
import { join, resolve } from 'node:path'

const { version } = JSON.parse(await readFile('package.json', 'utf8'))
const config = JSON.parse(await readFile('src-tauri/tauri.conf.json', 'utf8'))
if (config.version !== version || !/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Expected matching stable versions.')
const directory = resolve(process.argv.slice(2).find(arg => arg !== '--windows-only') ?? 'target/release/bundle/nsis')
const key = process.env.TAURI_SIGNING_PRIVATE_KEY_PATH ?? join(homedir(), '.tauri', 'clashfork', 'updater.key')
const publicKey = (await readFile(key + '.pub', 'utf8')).trim()
if (publicKey !== config.plugins.updater.pubkey) throw new Error('Signing key does not match the embedded updater key.')

async function sign(name) {
  const path = join(directory, name)
  await access(path)
  const result = spawnSync(process.execPath, [
    'node_modules/@tauri-apps/cli/tauri.js', 'signer', 'sign', '--private-key-path', key,
    '--app-version', version, path,
  ], { stdio: ['ignore', 'ignore', 'inherit'] })
  if (result.status !== 0) throw new Error(`Could not sign ${name}`)
  const signature = (await readFile(path + '.sig', 'utf8')).trim()
  return { signature, url: `https://github.com/contraliz/clashfork/releases/download/v${version}/${name}` }
}

const platforms = { 'windows-x86_64': await sign(`Clashfork_${version}_x64-setup.exe`) }
if (!process.argv.includes('--windows-only')) {
  const mac = await sign(`Clashfork_${version}_universal.app.tar.gz`)
  platforms['darwin-aarch64'] = mac
  platforms['darwin-x86_64'] = mac
}
const output = join(directory, 'latest.json')
await writeFile(output, JSON.stringify({ version, platforms }, null, 2) + '\n')
console.log(output)
