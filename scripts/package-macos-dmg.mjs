import { cp, mkdir, mkdtemp, readFile, rm, symlink } from 'node:fs/promises';
import { spawnSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const repo = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
if (process.platform !== 'darwin') {
  throw new Error('macOS DMG packaging is only available on macOS.');
}

const { version } = JSON.parse(await readFile(path.join(repo, 'package.json'), 'utf8'));
const target = 'universal-apple-darwin';
const bundle = path.join(repo, 'target', target, 'release', 'bundle');
const app = path.join(bundle, 'macos', 'Clashfork.app');
const outputDirectory = path.join(bundle, 'dmg');
const output = path.join(outputDirectory, `Clashfork_${version}_universal.dmg`);

function run(command, args, env = process.env) {
  const result = spawnSync(command, args, { stdio: 'inherit', env });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`${command} failed with exit code ${result.status}`);
}

await mkdir(outputDirectory, { recursive: true });
// The updater exchanges the application bundle itself. Preserve bundle modes and symlinks.
run('/usr/bin/tar', ['-czf', path.join(outputDirectory, `Clashfork_${version}_universal.app.tar.gz`),
  '-C', path.dirname(app), 'Clashfork.app'], { ...process.env, COPYFILE_DISABLE: '1' });
const staging = await mkdtemp(path.join(tmpdir(), 'clashfork-dmg-'));
try {
  await cp(app, path.join(staging, 'Clashfork.app'), { recursive: true, verbatimSymlinks: true });
  await symlink('/Applications', path.join(staging, 'Applications'));
  // Tauri's own DMG step styles the window with Finder AppleScript, which times out on
  // machines where Finder automation is not granted. A plain HFS+ image is equivalent.
  run('hdiutil', ['create', '-volname', 'Clashfork', '-srcfolder', staging, '-ov', '-format', 'UDZO', output]);
} finally {
  await rm(staging, { recursive: true, force: true });
}
console.log(output);
