// Explicitly curated, pinned assets. Ordinary builds/checks never access the network.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

const root = fileURLToPath(new URL('../', import.meta.url));
const directory = resolve(root, 'assets/apps');
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');

const browserSources = new Map([
  ['floorp.svg', 'homarr-labs/dashboard-icons/@/svg/floorp.svg'],
  ['librewolf.svg', 'homarr-labs/dashboard-icons/@/svg/librewolf.svg'],
  ['mullvadbrowser.svg', 'homarr-labs/dashboard-icons/@/svg/mullvad-browser.svg'],
  ['helium.svg', 'imputnet/helium/@/resources/branding/product_logo.svg'],
  ['waterfox.svg', 'WaterfoxCo/Waterfox/@/waterfox/browser/branding/content/about-logo.svg'],
  ['operagx.svg', 'alrra/browser-logos/@/src/opera-gx/opera-gx.svg'],
  ['ungoogled.svg', 'flathub/io.github.ungoogled_software.ungoogled_chromium/@/branding/to_copy/chrome/app/theme/chromium/product_logo.svg'],
]);

export function normalizeSvg(bytes) {
  const source = bytes.toString('utf8');
  // Only reviewed static artwork, internal references and embedded PNG effects are accepted.
  if (bytes.length > 256 * 1024 || /<!ENTITY|<\s*(?:script|foreignObject|iframe)\b|\son\w+\s*=|@import|expression\s*\(/i.test(source)) {
    throw new Error('Unsafe or oversized SVG');
  }
  // Some editor exports contain an obsolete external SVG DTD. Never pass it to the renderer.
  let svg = source.replace(/<!DOCTYPE[^>]*>/gi, '');
  // Some upstream artwork (Mullvad Browser) specifies only intrinsic pixel dimensions.
  svg = svg.replace(/<svg\b[^>]*>/, root => {
    if (/\bviewBox=/.test(root)) return root;
    const width = root.match(/\swidth="([1-9]\d*)"/)?.[1];
    const height = root.match(/\sheight="([1-9]\d*)"/)?.[1];
    return width && height ? root.replace('<svg', `<svg viewBox="0 0 ${width} ${height}"`) : root;
  });
  for (const match of svg.matchAll(/(?:href\s*=\s*["']([^"']+)["']|url\(\s*["']?([^)"']+))/gi)) {
    const reference = (match[1] ?? match[2]).trim();
    if (!reference.startsWith('#') && !/^data:image\/png;base64,[a-z0-9+/=]+$/i.test(reference)) {
      throw new Error('SVG external references are not permitted');
    }
  }
  const tag = svg.match(/<svg\b[^>]*>/);
  const viewBox = tag?.[0].match(/\bviewBox=["']([^"']+)["']/)?.[1].trim().split(/[,\s]+/).map(Number);
  if (!viewBox || viewBox.length !== 4 || !viewBox.every(Number.isFinite) || viewBox[2] <= 0 || viewBox[3] <= 0) {
    throw new Error('SVG must have a valid viewBox');
  }
  // Keep a canonical square viewport. The runtime asset source substitutes its dimensions
  // per size/DPI before GPUI rasterizes, preserving this viewBox and the original artwork.
  const viewport = tag[0].replace(/\s(?:width|height|preserveAspectRatio)=["'][^"']*["']/g, '');
  return Buffer.from(svg.replace(tag[0], viewport.slice(0, -1)
    + ' width="256" height="256" preserveAspectRatio="xMidYMid meet">'));
}

async function main() {
  const mode = process.argv[2] ?? '--check';
  if (process.argv.length > 3 || !['--check', '--fetch', '--write'].includes(mode)) {
    throw new Error('Usage: node scripts/Sync-AppIcons.mjs [--check | --fetch | --write]');
  }
  const manifest = JSON.parse(readFileSync(resolve(directory, 'manifest.json'), 'utf8'));
  const catalog = JSON.parse(readFileSync(resolve(root, 'src/applications.json'), 'utf8').replace(/^\uFEFF/, ''));
  if (!/^[a-f0-9]{40}$/.test(manifest.upstream)) throw new Error('Expected pinned upstream commit');
  const files = new Set();
  const mappings = new Map();
  for (const entry of manifest.icons) {
    if (!/^[a-zA-Z0-9_-]+\.svg$/.test(entry.file) || files.has(entry.file)
      || !/^[a-f0-9]{64}$/.test(entry.sha256) || !/^[a-f0-9]{64}$/.test(entry.normalizedSha256)) {
      throw new Error(`Invalid/duplicate icon: ${entry.file}`);
    }
    files.add(entry.file);
    const browser = browserSources.get(entry.file);
    const revision = entry.source.match(/\/([a-f0-9]{40})\//)?.[1];
    if (!revision) throw new Error(`Missing pinned revision: ${entry.file}`);
    const pathTemplate = browser ?? `pheralb/svgl/${manifest.upstream}/static/library/${entry.file}`;
    const source = `https://raw.githubusercontent.com/${pathTemplate.replace('@', revision)}`;
    if (entry.source !== source || !entry.applications.length) throw new Error('Invalid source/mapping');
    for (const key of entry.applications) {
      if (!Object.hasOwn(catalog, key) || mappings.has(key)) throw new Error(`Invalid/duplicate catalog key: ${key}`);
      mappings.set(key, entry.file);
    }
    const path = resolve(directory, entry.file);
    if (mode === '--fetch') {
      const response = await fetch(source, { redirect: 'error', signal: AbortSignal.timeout(30_000) });
      if (!response.ok) throw new Error(`Download failed: ${response.status} ${source}`);
      const chunks = [];
      let size = 0;
      for await (const chunk of response.body) {
        size += chunk.length;
        if (size > 256 * 1024) throw new Error(`Oversized upstream SVG: ${entry.file}`);
        chunks.push(chunk);
      }
      const bytes = Buffer.concat(chunks);
      if (digest(bytes) !== entry.sha256) throw new Error(`Upstream checksum mismatch: ${entry.file}`);
      const normalized = normalizeSvg(bytes);
      if (digest(normalized) !== entry.normalizedSha256) throw new Error(`Normalized checksum mismatch: ${entry.file}`);
      writeFileSync(path, normalized);
    }
    const bundled = readFileSync(path);
    normalizeSvg(bundled);
    if (digest(bundled) !== entry.normalizedSha256) throw new Error(`Bundled checksum mismatch: ${entry.file}`);
  }
  for (const file of readdirSync(directory).filter((file) => file.endsWith('.svg'))) {
    if (!files.has(file)) throw new Error(`Unmapped SVG: ${file}`);
  }
  const compare = (a, b) => a < b ? -1 : a > b ? 1 : 0;
  let generated = '// Generated by scripts/Sync-AppIcons.mjs. Edit assets/apps/manifest.json instead.\n';
  generated += '#[rustfmt::skip]\npub(super) static ASSETS: &[(&str, &[u8])] = &[\n';
  for (const file of [...files].sort(compare)) {
    generated += `    ("apps/${file}", include_bytes!("../../../assets/apps/${file}")),\n`;
  }
  generated += '];\n\npub(super) static APPLICATIONS: &[(&str, &str)] = &[\n';
  for (const [key, file] of [...mappings].sort(([a], [b]) => compare(a, b))) {
    generated += `    (${JSON.stringify(key)}, "apps/${file}"),\n`;
  }
  generated += '];\n';
  const output = resolve(root, 'rust/src/brand/apps.rs');
  if (mode === '--check') {
    if (readFileSync(output, 'utf8').replace(/\r\n/g, '\n') !== generated) throw new Error('Run npm run icons:write');
  } else {
    writeFileSync(output, generated);
  }
  console.log(`App icons OK: ${files.size} SVGs, ${mappings.size}/${Object.keys(catalog).length} applications; offline fallback for the remainder.`);
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => { console.error(error.message); process.exitCode = 1; });
}
