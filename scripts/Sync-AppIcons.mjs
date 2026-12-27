// Explicitly curated, pinned assets. Ordinary builds/checks never access the network.
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync, readdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve } from 'node:path';

const root = fileURLToPath(new URL('../', import.meta.url));
const directory = resolve(root, 'assets/apps');
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');

const dashboardRevision = 'a3b1928ca23eb004d33577c7473474aeb0d58bef';
// These publishers distribute the icon at a stable URL. The upstream SHA-256
// pins its bytes; a redesign must be reviewed before the next explicit fetch.
const publisherSources = new Map([
  ['systeminformer.svg', 'https://systeminformer.com/favicon.svg'],
  ['nilesoft-shell.svg', 'https://nilesoft.org/images/favicon.svg'],
]);
const alternateSources = new Map([
  ...['7zip', 'anydesk', 'audacity', 'calibre', 'cryptomator', 'datagrip', 'handbrake',
    'jetbrains-toolbox', 'joplin', 'keepassxc', 'kodi', 'libreoffice', 'mullvad-vpn',
    'netbird', 'openvpn', 'podman', 'proton-drive', 'proton-pass', 'putty', 'qbittorrent',
    'rustdesk', 'signal', 'syncthing', 'thunderbird', 'virtualbox', 'wireguard',
    'balena-etcher', 'element', 'ente-auth', 'files-community', 'helix', 'jellyfin',
    'microsoft-365', 'modrinth', 'mumble', 'nextcloud-blue', 'onlyoffice', 'plex',
    'sqlitebrowser', 'sunshine', 'team-viewer', 'teamspeak', 'treesize', 'vera-crypt',
    'viber', 'vmware-workstation']
    .map(name => [`${name}.svg`, `homarr-labs/dashboard-icons/${dashboardRevision}/svg/${name}.svg`]),
  ...['cmake', 'dbeaver', 'filezilla', 'goland', 'inkscape', 'insomnia']
    .map(name => [`${name}.svg`, `devicons/devicon/@/icons/${name}/${name}-original.svg`]),
  ...['notepad-plus-plus', 'localsend'].map(name => [`${name}.svg`, `selfhst/icons/@/svg/${name}.svg`]),
  ...['autohotkey', 'itchdotio', 'itunes', 'krita', 'wireshark']
    .map(name => [`${name}.svg`, `simple-icons/simple-icons/@/icons/${name}.svg`]),
  ['terminal.svg', 'microsoft/terminal/@/res/terminal/Terminal.svg'],
  ['playnite.svg', 'JosefNemec/Playnite/@/media/playnite-logo-default.svg'],
  ['sharex.svg', 'ShareX/sharex.github.io/@/img/ShareX_Logo.svg'],
  ['angryipscanner.svg', 'angryip/ipscan/@/resources/images/icon.svg'],
  ['quicklook.svg', 'QL-Win/QuickLook/@/QuickLook/Resources/app.svg'],
  ['mpv.svg', 'mpv-player/mpv/@/etc/mpv.svg'],
  ['kdenlive.svg', 'KDE/kdenlive/@/data/icons/sc-apps-kdenlive.svg'],
  ['heroic.svg', 'Heroic-Games-Launcher/HeroicGamesLauncher/@/src/frontend/assets/brand/heroic-app-icon.svg'],
  ['wezterm.svg', 'wezterm/wezterm/@/assets/icon/wezterm-icon.svg'],
  ['chatterino.svg', 'Chatterino/chatterino2/@/resources/icon.svg'],
  ['prismlauncher.svg', 'PrismLauncher/PrismLauncher/@/program_info/org.prismlauncher.PrismLauncher.svg'],
  ['posh.svg', 'JanDeDobbeleer/oh-my-posh/@/website/static/img/logo-dark.svg'],
  ['peazip.svg', 'peazip/PeaZip/@/PeaZip.ShellEx/PeaZip.Package/Images/peazip.svg'],
  ['unigetui.svg', 'Devolutions/UniGetUI/@/media/assets/devolutions-unigetui-icon.svg'],
  ['bleachbit.svg', 'bleachbit/bleachbit/@/bleachbit.svg'],
  ['moonlight.svg', 'moonlight-stream/moonlight-qt/@/app/res/moonlight.svg'],
  ['losslesscut.svg', 'mifi/lossless-cut/@/src/renderer/src/icon.svg'],
  ['vesktop.svg', 'vencord/vesktop/@/build/icon.svg'],
  ['deskflow.svg', 'deskflow/deskflow/@/src/apps/res/icons/deskflow-light/apps/64/org.deskflow.deskflow.svg'],
  ['qtox.svg', 'qTox/qTox/@/img/icons/qtox.svg'],
  ['rustrover.svg', 'JetBrains/logos/@/web/rustrover/rustrover.svg'],
  ['protonauth.svg', 'ProtonMail/WebClients/@/packages/components/containers/account/authenticatorPromotion/assets/authenticator-logo.svg'],
  ['vlc.svg', 'VectorLogoZone/vectorlogozone/@/src/content/logos/videolan_vlc/videolan_vlc-icon.svg'],
  ['mpc-qt.svg', 'MPC-QT/mpc-qt/@/res/images/icon/io.github.mpc_qt.mpc-qt.svg'],
  ['betterbird.svg', 'Betterbird/thunderbird-patches/@/metadata/icons/betterbird.svg'],
  ['nanazip.svg', 'M2Team/NanaZip/@/Assets/OriginalAssets/NanaZip/Standard/Standard.svg'],
  ['discordcanary.svg', 'flathub/com.discordapp.DiscordCanary/@/com.discordapp.DiscordCanary.svg'],
  ['ueli.svg', 'OliverSchwendener/ueli-website/@/ueli-logo-dark.svg'],
  ['glazewm.svg', 'glzr-io/glazewm/@/resources/assets/logo.svg'],
  ['mremoteng.svg', 'mRemoteNG/mremoteng.github.io/@/static/favicon/favicon.svg'],
  ['rustup.svg', 'rust-lang/www.rust-lang.org/@/static/logos/rust-logo-blk.svg'],
  ['floorp.svg', 'homarr-labs/dashboard-icons/@/svg/floorp.svg'],
  ['librewolf.svg', 'homarr-labs/dashboard-icons/@/svg/librewolf.svg'],
  ['mullvadbrowser.svg', 'homarr-labs/dashboard-icons/@/svg/mullvad-browser.svg'],
  ['helium.svg', 'imputnet/helium/@/resources/branding/product_logo.svg'],
  ['waterfox.svg', 'WaterfoxCo/Waterfox/@/waterfox/browser/branding/content/about-logo.svg'],
  ['operagx.svg', 'alrra/browser-logos/@/src/opera-gx/opera-gx.svg'],
  ['ungoogled.svg', 'flathub/io.github.ungoogled_software.ungoogled_chromium/@/branding/to_copy/chrome/app/theme/chromium/product_logo.svg'],
]);

const brandInks = new Map([
  ['autohotkey.svg', '334455'], ['itchdotio.svg', 'FA5C5C'], ['itunes.svg', 'FB5BC5'],
  ['krita.svg', '3BABFF'], ['wireshark.svg', '1679A7'],
]);

export function normalizeSvg(bytes, file) {
  let source = bytes.toString('utf8');
  if (file === 'angryipscanner.svg' || file === 'wezterm.svg') {
    source = source.replace(/\sinkscape:export-filename="[^"]*"/g, '');
  }
  if (file === 'wezterm.svg') {
    // Inkscape selection metadata resembles event attributes. Keep the event filter strict.
    source = source.replace(/\sonly_selected="(?:true|false)"/g, '');
  }
  // Only reviewed static artwork, internal references and embedded PNG effects are accepted.
  if (bytes.length > 256 * 1024 || /<!ENTITY|<\s*(?:script|foreignObject|iframe)\b|\son\w+\s*=|@import|expression\s*\(/i.test(source)) {
    throw new Error('Unsafe or oversized SVG');
  }
  // Some editor exports contain an obsolete external SVG DTD. Never pass it to the renderer.
  let svg = source.replace(/<!DOCTYPE[^>]*>/gi, '');
  // Some upstream artwork (Mullvad Browser) specifies only intrinsic pixel dimensions.
  svg = svg.replace(/<svg\b[^>]*>/, root => {
    if (/\bviewBox=/.test(root)) return root;
    const width = root.match(/\swidth="([1-9]\d*)(?:px)?"/)?.[1];
    const height = root.match(/\sheight="([1-9]\d*)(?:px)?"/)?.[1];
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
  let viewport = tag[0].replace(/\s(?:width|height|preserveAspectRatio)=["'][^"']*["']/g, '');
  if (file === 'glazewm.svg') {
    // The square mark occupies the left side of the upstream horizontal lockup.
    viewport = viewport.replace('viewBox="0 0 542 94"', 'viewBox="0 4 88 88"');
  }
  // Simple Icons supplies a monochrome path and its brand color separately.
  const ink = brandInks.get(file);
  if (ink && !/\sfill=/.test(viewport)) viewport = viewport.replace('<svg', `<svg fill="#${ink}"`);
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
    const alternate = alternateSources.get(entry.file);
    const revision = entry.source.match(/\/([a-f0-9]{40})\//)?.[1];
    if (!revision && !publisherSources.has(entry.file)) throw new Error(`Missing pinned revision: ${entry.file}`);
    const pathTemplate = alternate ?? `pheralb/svgl/${manifest.upstream}/static/library/${entry.file}`;
    const source = publisherSources.get(entry.file) ?? `https://raw.githubusercontent.com/${pathTemplate.replace('@', revision)}`;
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
      const normalized = normalizeSvg(bytes, entry.file);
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
