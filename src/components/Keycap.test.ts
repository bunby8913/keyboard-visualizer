import { describe, expect, it } from 'vitest'
import { h } from 'vue'
import { renderToString } from 'vue/server-renderer'
import Keycap from './Keycap.vue'
import type { KeyDescription } from '../lib/labels'

function renderKeycap(
  description: KeyDescription,
  extra: Record<string, unknown> = {},
): Promise<string> {
  return renderToString(h(Keycap, { description, coord: '0,0', ...extra }))
}

const copyDesc: KeyDescription = { kind: 'shortcut', label: 'Copy', sub: '⌘C', icon: 'copy' }

describe('Keycap compact rendering', () => {
  it('shows the icon in place of the label, with full title and aria text', async () => {
    const html = await renderKeycap(copyDesc, { size: 'sm', compact: true })
    expect(html).toContain('kc-sm')
    expect(html).toContain('k-icon-only')
    expect(html).toContain('<svg')
    expect(html).not.toContain('>Copy<')
    expect(html).toContain('aria-label="Copy, ⌘C, 0,0"')
    expect(html).toContain('title="Copy, ⌘C, 0,0"')
  })

  it('falls back to the label for an unknown icon, with full title and aria text', async () => {
    const html = await renderKeycap({ ...copyDesc, icon: 'not-a-real-icon' }, { size: 'sm', compact: true })
    expect(html).not.toContain('<svg')
    expect(html).not.toContain('k-icon-only')
    expect(html).toContain('>Copy<')
    expect(html).toContain('aria-label="Copy, ⌘C, 0,0"')
    expect(html).toContain('title="Copy, ⌘C, 0,0"')
  })

  it('falls back to the label for the ambiguous mouse pointer auto icon', async () => {
    const desc: KeyDescription = { kind: 'mouse', label: 'Mouse ↑', sub: 'MS_U', icon: 'mouse-pointer-2' }
    const html = await renderKeycap(desc, { size: 'sm', compact: true })
    expect(html).not.toContain('<svg')
    expect(html).toContain('>Mouse ↑<')
    expect(html).toContain('title="Mouse ↑, MS_U, 0,0"')
  })

  it('lets a custom mouse pointer icon win in compact keys', async () => {
    const desc: KeyDescription = { kind: 'mouse', label: 'Mouse ↑', sub: 'MS_U', icon: 'mouse-pointer-2', iconCustom: true }
    const html = await renderKeycap(desc, { size: 'sm', compact: true })
    expect(html).toContain('<svg')
    expect(html).toContain('k-icon-only')
    expect(html).not.toContain('>Mouse ↑<')
    expect(html).toContain('aria-label="Mouse ↑, MS_U, 0,0"')
  })

  it('shows a short op and target for layer keys, not the shared layers icon', async () => {
    const mo: KeyDescription = {
      kind: 'layer', label: 'Hold → Nav', sub: 'MO(1)', icon: 'layers', compactLabel: 'MO1',
    }
    const moHtml = await renderKeycap(mo, { size: 'sm', compact: true })
    expect(moHtml).not.toContain('<svg')
    expect(moHtml).toContain('>MO1<')
    expect(moHtml).toContain('title="Hold → Nav, MO(1), 0,0"')
    expect(moHtml).toContain('aria-label="Hold → Nav, MO(1), 0,0"')

    const to: KeyDescription = {
      kind: 'layer', label: 'Go to Nav', sub: 'TO(2)', icon: 'layers', compactLabel: 'TO2',
    }
    const toHtml = await renderKeycap(to, { size: 'sm', compact: true })
    expect(toHtml).not.toContain('<svg')
    expect(toHtml).toContain('>TO2<')
    expect(toHtml).not.toContain('>MO1<')
  })

  it('lets a custom layers icon win over the short layer text', async () => {
    const desc: KeyDescription = {
      kind: 'layer', label: 'Hold → Nav', sub: 'MO(1)', icon: 'layers', iconCustom: true, compactLabel: 'MO1',
    }
    const html = await renderKeycap(desc, { size: 'sm', compact: true })
    expect(html).toContain('<svg')
    expect(html).not.toContain('>MO1<')
    expect(html).toContain('title="Hold → Nav, MO(1), 0,0"')
  })

  it('shows M0 for a macro fallback and keeps Macro 0 in the tooltip', async () => {
    const desc: KeyDescription = {
      kind: 'macro', label: 'Macro 0', sub: '⌘⌥3', icon: null, compactLabel: 'M0',
    }
    const html = await renderKeycap(desc, { size: 'sm', compact: true })
    expect(html).toContain('>M0<')
    expect(html).not.toContain('>Macro 0<')
    expect(html).toContain('title="Macro 0, ⌘⌥3, 0,0"')
    expect(html).toContain('aria-label="Macro 0, ⌘⌥3, 0,0"')
  })

  it('shows the full Menu word as the compact fallback text', async () => {
    const desc: KeyDescription = { kind: 'key', label: 'Menu', sub: '', icon: null }
    const html = await renderKeycap(desc, { size: 'sm', compact: true })
    expect(html).toContain('>Menu<')
    expect(html).toContain('title="Menu, 0,0"')
  })
})

describe('Keycap noncompact rendering', () => {
  it('keeps icon, label, sub, badge, and coord, with no title', async () => {
    const html = await renderKeycap(copyDesc, { size: 'lg', compact: false })
    expect(html).toContain('<svg')
    expect(html).toContain('>Copy<')
    expect(html).toContain('>⌘C<')
    expect(html).toContain('Shortcut')
    expect(html).toContain('>0,0<')
    expect(html).toContain('aria-label="Copy, ⌘C, 0,0"')
    expect(html).not.toContain('title=')
    expect(html).not.toContain('k-icon-only')
  })

  it('keeps the full layer label in noncompact keys', async () => {
    const desc: KeyDescription = {
      kind: 'layer', label: 'Hold → Nav', sub: 'MO(1)', icon: 'layers', compactLabel: 'MO1',
    }
    const html = await renderKeycap(desc, { size: 'lg', compact: false })
    expect(html).toContain('<svg')
    expect(html).toContain('>Hold → Nav<')
    expect(html).not.toContain('>MO1<')
  })
})
