<script setup lang="ts">
import { computed } from 'vue'
import type { KeyDescription } from '../lib/labels'
import { resolveIcon } from '../lib/icons'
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

const showIcon = computed(() => {
  if (!icon.value) return false
  if (!props.compact) return true
  const label = props.description?.label
  return !label || label === '—'
})

const iconNeedsRoom = computed(() => {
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

const displayLabel = computed(() => (props.description?.label ?? '—').replace(/([+/])/g, '$1\u200b'))
</script>

<template>
  <button
    type="button"
    class="keycap"
    :class="[
      size === 'sm' ? 'kc-sm' : '',
      compact ? 'k-compact' : '',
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
        <component :is="icon" />
      </span>
      <span class="lbl">{{ displayLabel }}</span>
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
