<script setup lang="ts">
import { computed } from 'vue'
import type { KeyDescription } from '../lib/labels'
import { resolveCompactIcon, resolveIcon } from '../lib/icons'
const props = withDefaults(
  defineProps<{
    description: KeyDescription | null
    pressed?: boolean
    selected?: boolean
    size?: 'lg' | 'sm'
    accent?: string | null
    dimmed?: boolean
    transparent?: boolean
    inherited?: boolean
    modified?: boolean
    compact?: boolean
    coord?: string | null
  }>(),
  {
    pressed: false,
    selected: false,
    size: 'lg',
    accent: null,
    dimmed: false,
    transparent: false,
    inherited: false,
    modified: false,
    compact: false,
    coord: null,
  },
)

const BADGE_TEXT: Record<string, string> = {
  key: 'Key',
  shortcut: 'Shortcut',
  macro: 'Macro',
  layer: 'Layer',
  media: 'Media',
  mouse: 'Mouse',
  tapDance: 'TapDance',
  empty: 'Empty',
  transparent: 'Trns',
  modifier: 'Mod',
  other: 'Raw',
}

const BADGE_CLASS: Record<string, string> = {
  shortcut: 't-shortcut',
  macro: 't-macro',
  layer: 't-layer',
  media: 't-media',
  tapDance: 't-tapdance',
  empty: 't-empty',
  transparent: 't-empty',
}

const badge = computed(() => {
  const desc = props.description
  if (!desc) return null
  if (props.size === 'sm' || props.compact) return null
  const text = BADGE_TEXT[desc.kind]
  if (!text) return null
  return { text, cls: BADGE_CLASS[desc.kind] ?? '' }
})

const icon = computed(() => resolveIcon(props.description?.icon ?? null))

/*
 * Compact keys: a resolved custom icon wins first. Then an auto icon shows
 * in place of the label when the symbol identifies the key. Unknown and
 * ambiguous auto icons keep the label. Tooltip and aria-label stay full.
 */
const compactIcon = computed(() =>
  resolveCompactIcon(props.description?.icon ?? null, props.description?.iconCustom ?? false),
)

const compactIconOnly = computed(() => props.compact && compactIcon.value !== null)

const displayIcon = computed(() => (props.compact ? compactIcon.value : icon.value))

const showIcon = computed(() => displayIcon.value !== null)

const showLabel = computed(() => !compactIconOnly.value)

const iconNeedsRoom = computed(() => {
  if (compactIconOnly.value) return false
  const label = props.description?.label
  return Boolean(label) && label !== '—'
})

const ariaLabel = computed(() => {
  const desc = props.description
  if (!desc) return 'unassigned key'
  const parts = [desc.label]
  if (desc.sub) parts.push(desc.sub)
  if (props.coord) parts.push(props.coord)
  return parts.join(', ')
})

const tooltip = computed(() => (props.compact ? ariaLabel.value : undefined))

const displayLabel = computed(() => {
  const desc = props.description
  const raw = (props.compact ? (desc?.compactLabel ?? desc?.label) : desc?.label) ?? '—'
  return raw.replace(/([+/])/g, '$1\u200b')
})
</script>

<template>
  <button
    type="button"
    class="keycap"
    :class="[
      size === 'sm' ? 'kc-sm' : '',
      compact ? 'k-compact' : '',
      compactIconOnly ? 'k-icon-only' : '',
      description?.kind === 'empty' ? 'k-empty' : '',
      transparent || description?.kind === 'transparent' ? 'k-trns' : '',
      inherited ? 'k-inherited' : '',
      pressed ? 'k-pressed' : '',
      selected ? 'k-selected' : '',
      dimmed ? 'k-dim' : '',
    ]"
    :style="accent ? { '--kc-acc': accent } : {}"
    :aria-label="ariaLabel"
    :title="tooltip"
    @click.stop
  >
    <span v-if="modified" class="mod-dot" aria-hidden="true"></span>
    <span v-if="badge" class="t" :class="badge.cls">{{ badge.text }}</span>
    <span class="kc-body">
      <span v-if="showIcon" class="kc-icon" :class="iconNeedsRoom ? 'kc-icon-whenroom' : ''" aria-hidden="true">
        <component :is="displayIcon" />
      </span>
      <span v-if="showLabel" class="lbl">{{ displayLabel }}</span>
      <span v-if="!compact && description?.sub" class="sub">{{ description.sub }}</span>
    </span>
    <span v-if="coord && size === 'lg' && !compact" class="xy">{{ coord }}</span>
  </button>
</template>

<style scoped>
.keycap {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto;
  align-items: stretch;
  justify-items: stretch;
  align-content: stretch;
  justify-content: stretch;
  gap: 0;
  container-type: inline-size;
}

.kc-body {
  grid-row: 2;
  grid-column: 1;
  min-width: 0;
  min-height: 0;
  overflow: hidden;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
  padding: 0 3px;
}

.keycap .lbl {
  font-size: calc(clamp(15px, 26cqi, 24px) * var(--key-text-scale, 1));
  font-weight: 600;
  line-height: 1.1;
  white-space: normal;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow-wrap: break-word;
}

.keycap .sub {
  font-size: calc(clamp(11px, 11cqi, 14px) * var(--key-text-scale, 1));
}

.keycap > .t {
  position: static;
  grid-row: 1;
  grid-column: 1;
  justify-self: start;
  padding: 6px 0 0 8px;
  font-size: calc(clamp(10px, 9cqi, 12px) * var(--key-text-scale, 1));
}

.keycap > .xy {
  position: static;
  grid-row: 3;
  grid-column: 1;
  justify-self: end;
  padding: 0 8px 5px 0;
  font-size: calc(clamp(10px, 9cqi, 12px) * var(--key-text-scale, 1));
}

.kc-icon svg {
  width: calc(clamp(14px, 18cqi, 24px) * var(--key-text-scale, 1));
  height: calc(clamp(14px, 18cqi, 24px) * var(--key-text-scale, 1));
}

@container (width < 84px) {
  .kc-icon-whenroom,
  .sub {
    display: none;
  }
}

.keycap.k-compact .lbl {
  font-size: calc(clamp(13px, 31cqi, 22px) * var(--key-text-scale, 1));
  font-weight: 600;
  line-height: 1.1;
  white-space: normal;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  overflow-wrap: break-word;
}

.k-compact .sub,
.k-compact .t,
.k-compact .xy {
  display: none;
}

.k-compact .kc-body {
  padding: 4px 2px;
}

/*
 * Physical caps for HUD keys only (.kc-sm). Charcoal matte face, a recessed
 * round dish at 76% width, a light rim at the top-left, a dark bevel at the
 * bottom-right, and a soft shadow. Pressed caps tint with the layer accent
 * (--kc-acc, set from the active layer) and travel down a little.
 */
.keycap.kc-sm {
  border-radius: 21%;
  border: 1px solid color-mix(in srgb, #000 72%, var(--border));
  background: linear-gradient(
    145deg,
    var(--surface-3) 0%,
    var(--surface-2) 58%,
    color-mix(in srgb, var(--surface-2) 72%, #000) 100%
  );
  box-shadow:
    inset 1px 1px 0 rgb(255 255 255 / 0.16),
    inset -1px -1px 1px rgb(0 0 0 / 0.55),
    0 3px 6px rgb(0 0 0 / 0.42),
    0 10px 18px rgb(0 0 0 / 0.24);
  color: #ece9e2;
}

.keycap.kc-sm.k-inherited {
  border-color: color-mix(in srgb, var(--kc-acc, var(--accent)) 45%, var(--border));
}

.keycap.kc-sm .kc-body {
  position: relative;
}

.keycap.kc-sm .kc-body::before {
  content: '';
  position: absolute;
  left: 50%;
  top: 50%;
  translate: -50% -50%;
  width: 76%;
  aspect-ratio: 1;
  max-height: calc(100% - 6px);
  border-radius: 50%;
  pointer-events: none;
  background: radial-gradient(
    circle at 38% 32%,
    rgb(255 255 255 / 0.05),
    rgb(0 0 0 / 0.16) 62%,
    rgb(0 0 0 / 0.28)
  );
  box-shadow:
    inset 2px 2px 5px rgb(0 0 0 / 0.5),
    inset -1px -1px 2px rgb(255 255 255 / 0.09),
    0 1px 0 rgb(255 255 255 / 0.05);
}

.keycap.kc-sm .kc-icon,
.keycap.kc-sm .lbl {
  position: relative;
  z-index: 1;
}

.keycap.kc-sm .kc-icon {
  display: flex;
  align-items: center;
  justify-content: center;
  color: #ece9e2;
  opacity: 1;
  line-height: 0;
}

.keycap.kc-sm .kc-icon svg {
  width: calc(clamp(15px, 38cqi, 40px) * var(--key-text-scale, 1));
  height: calc(clamp(15px, 38cqi, 40px) * var(--key-text-scale, 1));
  stroke-width: 1.7;
}

.keycap.kc-sm .lbl {
  font-size: calc(clamp(11px, 30cqi, 22px) * var(--key-text-scale, 1));
  /* Full width: do not break a word such as Menu inside the dish width. */
  max-width: none;
  overflow-wrap: normal;
}

.keycap.kc-sm.k-pressed {
  transform: translateY(1px) scale(0.98);
  border-color: color-mix(in srgb, var(--kc-acc, var(--accent)) 78%, #000);
  background: linear-gradient(
    145deg,
    color-mix(in srgb, var(--kc-acc, var(--accent)) 55%, var(--surface-3)),
    color-mix(in srgb, var(--kc-acc, var(--accent)) 72%, #171a20)
  );
  box-shadow:
    inset 1px 1px 0 rgb(255 255 255 / 0.18),
    inset -1px -1px 1px rgb(0 0 0 / 0.5),
    0 0 0 1px var(--kc-acc, var(--accent)),
    0 2px 5px rgb(0 0 0 / 0.45),
    0 8px 16px color-mix(in srgb, var(--kc-acc, var(--accent)) 38%, transparent);
}

.keycap.kc-sm.k-pressed .kc-body::before {
  box-shadow:
    inset 3px 3px 6px rgb(0 0 0 / 0.6),
    inset -1px -1px 2px rgb(255 255 255 / 0.1),
    0 1px 0 rgb(255 255 255 / 0.06);
}

.keycap.kc-sm.k-pressed .kc-icon {
  filter: drop-shadow(0 1px 1px rgb(0 0 0 / 0.45));
}

/* No key animation and reduced motion: accent state stays, travel stops. */
.no-key-anim .keycap.kc-sm.k-pressed {
  transform: none;
  box-shadow:
    inset 1px 1px 0 rgb(255 255 255 / 0.16),
    inset -1px -1px 1px rgb(0 0 0 / 0.55),
    0 0 0 1px var(--kc-acc, var(--accent));
}

@media (prefers-reduced-motion: reduce) {
  .keycap.kc-sm.k-pressed {
    transform: none;
  }
}

/* Empty and transparent keys keep the dashed see-through face. No dish. */
.keycap.kc-sm.k-empty,
.keycap.kc-sm.k-trns {
  background: transparent;
  box-shadow: none;
}

.keycap.kc-sm.k-empty {
  border-color: var(--border);
}

.keycap.kc-sm.k-trns {
  border-color: rgb(138 146 166 / 0.35);
}

.keycap.kc-sm.k-empty .kc-body::before,
.keycap.kc-sm.k-trns .kc-body::before {
  content: none;
}

.keycap.kc-sm.k-empty.k-pressed,
.keycap.kc-sm.k-trns.k-pressed {
  transform: none;
  background: transparent;
  border-color: var(--kc-acc, var(--accent));
  box-shadow: 0 0 0 1px var(--kc-acc, var(--accent));
}

.mod-dot {
  position: absolute;
  top: 6px;
  right: 7px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--kc-acc, var(--accent));
  box-shadow: 0 0 5px color-mix(in srgb, var(--kc-acc, var(--accent)) 60%, transparent);
}
</style>
