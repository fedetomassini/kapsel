import apps from '../../src/applications.json'
import changelog from '../../.github/CHANGELOG.md?raw'
import manifest from '../../assets/apps/manifest.json'
import screenshot from '../../assets/app.png'

document.querySelector<HTMLAnchorElement>('.preview')!.href = screenshot

const icons = import.meta.glob<string>('../../assets/apps/*.svg', {
    eager: true,
    query: '?url',
    import: 'default',
})
const artwork = new Map(
    manifest.icons.flatMap((icon) =>
        icon.applications.map((key) => [key, icons[`../../assets/apps/${icon.file}`]] as const),
    ),
)
// The desktop catalog uses "na" for missing provider IDs.
const entries = Object.entries(apps).map(([key, app]) => [
    key,
    {
        ...app,
        winget: app.winget === 'na' ? '' : app.winget,
        choco: app.choco === 'na' ? '' : app.choco,
    },
] as const)
const search = document.querySelector<HTMLInputElement>('input[type=search]')!
let category = ''
const pages = document.querySelector<HTMLElement>('#pages')!
const reset = document.querySelector<HTMLButtonElement>('#reset')!
let provider = ''
const list = document.querySelector('#apps')!
const pageSize = 12
let page = 1

function picker(id: string, options: string[], initial: string, change: (name: string) => void) {
    const menu = document.querySelector<HTMLDetailsElement>(`#${id}`)!
    const trigger = menu.querySelector('summary')!
    const group = menu.querySelector('div')!
    const buttons = options.map((name) => {
        const button = document.createElement('button')
        button.textContent = name
        button.onclick = () => {
            select(name)
            change(name)
            menu.open = false
            trigger.focus()
        }
        group.append(button)
        return button
    })
    function select(name: string) {
        trigger.querySelector('span')!.textContent = name
        trigger.setAttribute('aria-label', `${group.ariaLabel}: ${name}`)
        buttons.forEach((button) =>
            button.setAttribute('aria-pressed', String(button.textContent === name)),
        )
    }
    select(initial)
    menu.addEventListener('keydown', (event) => {
        if (event.key === 'Escape' && menu.open) {
            menu.open = false
            trigger.focus()
        }
        if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
        event.preventDefault()
        const current = buttons.indexOf(document.activeElement as HTMLButtonElement)
        menu.open = true
        let index = current + (event.key === 'ArrowDown' ? 1 : -1)
        if (event.key === 'Home') index = 0
        if (event.key === 'End' || (current < 0 && event.key === 'ArrowUp')) index = buttons.length - 1
        buttons[(index + buttons.length) % buttons.length].focus()
    })
    const dismiss = (event: Event) => {
        if (!menu.contains(event.target as Node)) menu.open = false
    }
    document.addEventListener('pointerdown', dismiss)
    document.addEventListener('focusin', dismiss)
    return select
}

const selectProvider = picker(
    'provider',
    ['All providers', 'WinGet', 'Chocolatey'],
    'All providers',
    (name) => {
        provider = name === 'All providers' ? '' : name
        filterCatalog()
    },
)
const categories = [...new Set(entries.map(([, app]) => app.category))].sort()
const selectCategory = picker(
    'category',
    ['All categories', ...categories],
    'All categories',
    (name) => {
        category = name === 'All categories' ? '' : name
        filterCatalog()
    },
)

function renderPages(total: number) {
    pages.replaceChildren()
    if (total <= 1) return
    function add(target: number, label = String(target)) {
        const button = document.createElement('button')
        button.textContent = label
        button.disabled = target < 1 || target > total
        if (target === page) button.setAttribute('aria-current', 'page')
        button.setAttribute(
            'aria-label',
            label === '←' ? 'Previous page' : label === '→' ? 'Next page' : `Page ${target}`,
        )
        button.onclick = () => {
            if (target === page) return
            page = target
            renderCatalog()
            list.querySelector('a')?.focus({ preventScroll: true })
            document.querySelector('.result-bar')!.scrollIntoView()
        }
        pages.append(button)
    }
    add(page - 1, '←')
    for (let n = 1; n <= total; n++) {
        if (total <= 5 || n === 1 || n === total || Math.abs(page - n) <= 1) add(n)
        else if (n === 2 || n === page + 2) pages.append('…')
    }
    add(page + 1, '→')
}

function renderCatalog() {
    const terms = search.value.trim().toLowerCase().split(/\s+/).filter(Boolean)
    reset.hidden = !terms.length && !category && !provider
    const matches = entries.filter(([key, app]) => {
        if (category && app.category !== category) return false
        if ((provider === 'WinGet' && !app.winget) || (provider === 'Chocolatey' && !app.choco))
            return false
        const text = [key, app.content, app.winget, app.choco, app.description].join(' ').toLowerCase()
        return terms.every((term) => text.includes(term))
    })
    const start = (page - 1) * pageSize
    document.querySelector('#count')!.textContent = matches.length
        ? `${start + 1}–${Math.min(start + pageSize, matches.length)} of ${matches.length} apps`
        : 'No matching apps. Try changing your filters.'
    list.replaceChildren(
        ...matches.slice(start, start + pageSize).map(([key, app]) => {
            const link = document.createElement('a')
            link.href = app.link
            const label = document.createElement('span')
            label.textContent = app.content
            const info = document.createElement('small')
            info.textContent = [app.category, app.winget && 'WinGet', app.choco && 'Chocolatey']
                .filter(Boolean)
                .join(' · ')
            label.append(info)
            link.append(label)
            link.title = app.description
            const icon = artwork.get(key)
            if (icon) {
                const img = new Image(24, 24)
                img.alt = ''
                img.src = icon
                link.prepend(img)
            } else {
                const initial = document.createElement('b')
                initial.textContent = app.content[0]
                link.prepend(initial)
            }
            return link
        }),
    )
    renderPages(Math.ceil(matches.length / pageSize))
}

function filterCatalog() {
    page = 1
    renderCatalog()
}
search.addEventListener('input', filterCatalog)
reset.onclick = () => {
    category = provider = search.value = ''
    selectCategory('All categories')
    selectProvider('All providers')
    filterCatalog()
    search.focus()
}
renderCatalog()

const history = document.querySelector('#history')!
const versions = new Map<string, { date: string; lines: string[] }>()
for (const section of changelog.split(/^## /m)) {
    const [title, ...lines] = section.trim().split(/\r?\n/)
    if (!/^\d+\.\d+\.\d+ - /.test(title)) continue
    const [version, date] = title.split(' - ')
    versions.set(`v${version}`, { date, lines })
}
const latest = document.querySelector('.download small')!.textContent!.trim()
function showRelease(version: string) {
    const { date, lines } = versions.get(version)!
    const info = document.querySelector('#release-info')!
    const badge = document.createElement('strong')
    badge.textContent = version === latest ? 'Latest release' : version
    info.replaceChildren(
        badge,
        new Date(`${date}T00:00:00Z`).toLocaleDateString('en-US', {
            dateStyle: 'long',
            timeZone: 'UTC',
        }),
    )
    history.replaceChildren()
    let container: Element = history
    let bullets: HTMLUListElement | undefined
    let paragraph: HTMLElement | undefined
    for (const raw of lines) {
        const line = raw.trim().replace(/`|\*\*/g, '')
        if (!line) {
            paragraph = undefined
            continue
        }
        if (line.startsWith('### ')) {
            const details = document.createElement('details')
            details.open = container === history
            const heading = document.createElement('summary')
            heading.textContent = line.slice(4)
            details.append(heading)
            history.append(details)
            container = details
            bullets = undefined
            paragraph = undefined
        } else if (line.startsWith('- ')) {
            if (!bullets) {
                bullets = document.createElement('ul')
                container.append(bullets)
            }
            paragraph = document.createElement('li')
            paragraph.textContent = line.slice(2)
            bullets.append(paragraph)
        } else if (!paragraph) {
            bullets = undefined
            paragraph = document.createElement('p')
            paragraph.textContent = line
            container.append(paragraph)
        } else {
            paragraph.textContent += ` ${line}`
        }
    }
}
// Main can contain a development entry before the portable release is published.
const orderedVersions = [...versions.keys()]
const publishedIndex = orderedVersions.indexOf(latest)
if (publishedIndex < 0) throw new Error(`Missing changelog for ${latest}`)
const selectVersion = picker('versions', orderedVersions.slice(publishedIndex), latest, showRelease)
showRelease(latest)
document.querySelector('.badge')!.addEventListener('click', () => {
    selectVersion(latest)
    showRelease(latest)
})
