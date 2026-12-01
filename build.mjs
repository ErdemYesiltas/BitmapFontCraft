import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as esbuild from 'esbuild';

const root = dirname(fileURLToPath(import.meta.url));
const args = process.argv.slice(2);
const serve = args.includes('--serve');
const output = resolve(args.find(arg => !arg.startsWith('--')) ?? resolve(root, 'dist'));

const options = {
  absWorkingDir: root,
  entryPoints: ['src/main.tsx'],
  bundle: true,
  minify: !serve,
  sourcemap: serve ? 'inline' : false,
  format: 'iife',
  target: 'safari17',
  jsx: 'automatic',
  define: { 'process.env.NODE_ENV': serve ? '"development"' : '"production"' },
  outfile: resolve(output, 'bitmapfontcraft.js'),
  legalComments: 'eof',
  metafile: true,
};

await mkdir(output, { recursive: true });
await writeFile(resolve(output, 'index.html'), `<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>BitmapFontCraft</title><link rel="stylesheet" href="bitmapfontcraft.css"><script defer src="bitmapfontcraft.js"></script>
</head><body><div id="root"></div></body></html>
`);

if (serve) {
  const context = await esbuild.context(options);
  await context.watch();
  const { port } = await context.serve({ servedir: output, host: '127.0.0.1', port: Number(process.env.PORT ?? 5177) });
  console.log(`BitmapFontCraft dev server: http://127.0.0.1:${port}/`);
} else {
  const { metafile } = await esbuild.build(options);
  await copyLicenses(metafile);
}

// Ship the license text of every package that ended up in the bundle.
async function copyLicenses(metafile) {
  const packages = new Set();
  for (const input of Object.keys(metafile.inputs)) {
    const match = input.match(/node_modules\/((?:@[^/]+\/)?[^/]+)\//);
    if (match) packages.add(match[1]);
  }
  const target = resolve(output, 'licenses');
  await mkdir(target, { recursive: true });
  for (const name of [...packages].sort()) {
    const folder = resolve(root, 'node_modules', name);
    const files = (await readdir(folder)).filter(file => /^(licen[cs]e|copying|notice)/i.test(file));
    if (!files.length) {
      // Some packages only declare their license in package.json; record that declaration.
      const manifest = JSON.parse(await readFile(resolve(folder, 'package.json'), 'utf8'));
      const author = typeof manifest.author === 'string' ? manifest.author : manifest.author?.name;
      const repository = typeof manifest.repository === 'string' ? manifest.repository : manifest.repository?.url;
      await writeFile(resolve(target, `${name.replace('/', '__')}--LICENSE`),
        `${name} ${manifest.version}\nLicense: ${manifest.license ?? 'unknown'}\nAuthor: ${author ?? 'unknown'}\nRepository: ${repository ?? 'unknown'}\n`);
      continue;
    }
    for (const file of files) {
      await copyFile(resolve(folder, file), resolve(target, `${name.replace('/', '__')}--${file}`));
    }
  }
}
