import { defineConfig } from 'vite'
import tailwindcss from '@tailwindcss/vite'
import { readFileSync } from 'node:fs'
import { resolve } from 'node:path'

const version =
    process.env.RELEASE_VERSION ?? JSON.parse(readFileSync('../package.json', 'utf8')).version
if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error('Invalid release version')

export default defineConfig({
    base: '/kapsel/',
    build: { assetsInlineLimit: 0 },
    server: { fs: { allow: ['.', '../assets', '../src/applications.json', '../.github/CHANGELOG.md'] } },
    plugins: [
        tailwindcss(),
        {
            name: 'kapsel-local-assets',
            apply: 'serve',
            transformIndexHtml: {
                order: 'pre',
                handler: (html) =>
                    html.replaceAll('../assets/', `/@fs/${resolve('../assets').replaceAll('\\', '/')}/`),
            },
            configureServer(server) {
                server.middlewares.use('/kapsel/notices.txt', (_, res) => {
                    res.setHeader('Content-Type', 'text/plain; charset=utf-8')
                    res.end(buildNotices())
                })
            },
        },
        {
            name: 'kapsel-release',
            transformIndexHtml(html) {
                return html.replaceAll('__VERSION__', version)
            },
            generateBundle() {
                this.emitFile({ type: 'asset', fileName: 'notices.txt', source: buildNotices() })
            },
        },
    ],
})

function buildNotices() {
    const notices = [
        'fonts/LICENSE-Inter.txt',
        'ui/LICENSE-LUCIDE.txt',
        'apps/NOTICE.md',
        'apps/LICENSE-SVGL.txt',
        'apps/ADDITIONAL-NOTICES.txt',
        'apps/LICENSE-BROWSER-LOGOS.txt',
        '../packaging/licenses/standard/Apache-2.0.txt',
        'apps/manifest.json',
    ]
    return notices.map((path) => readFileSync(`../assets/${path}`, 'utf8')).join('\n\n')
}
