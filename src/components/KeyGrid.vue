<script setup lang="ts">
import { computed } from 'vue'
import type { KeyEntry, Profile, Snapshot } from '../lib/types'
import { resolveKey } from '../lib/keymap'
import { describeAction, detectOs, type KeyDescription, type Os } from '../lib/labels'
import Keycap from './Keycap.vue'

const props = withDefaults(
  defineProps<{
    snapshot: Snapshot
    layerMask: number
    defaultLayer: number
    viewLayer: number
    size?: 'lg' | 'sm'
    accent?: string | null
    cellSize?: number | null
    showCoords?: boolean
    profile?: Profile | null
    pressedKeys?: Set<string>
    dimmed?: boolean
    overrides?: Record<string, KeyEntry> | null
    modifiedKeys?: Set<string> | null
    selected?: string | null
    compact?: boolean
  }>(),
  {
    size: 'lg',
    accent: null,
    cellSize: null,
    showCoords: false,
    profile: null,
    pressedKeys: undefined,
    dimmed: false,
    overrides: null,
    modifiedKeys: null,
    selected: null,
    compact: false,
  },
)

const emit = defineEmits<{ select: [layer: number, row: number, col: number] }>()

const os: Os = detectOs()

const patched = computed<Snapshot>(() => {
  const ov = props.overrides
  if (!ov || Object.keys(ov).length === 0) return props.snapshot
  const keymap = props.snapshot.keymap.map((layer, l) =>
    l === props.viewLayer
      ? layer.map((row, r) => row.map((entry, c) => ov[`${r},${c}`] ?? entry))
      : layer,
  )
  return { ...props.snapshot, keymap }
})

const cells = computed<{ row: number; col: number; description: KeyDescription | null; inherited: boolean; transparent: boolean; coord: string }[]>(() => {
  const out: {
    row: number
    col: number
    description: KeyDescription | null
    inherited: boolean
    transparent: boolean
    coord: string
  }[] = []
  for (let r = 0; r < patched.value.rows; r++) {
    for (let c = 0; c < patched.value.cols; c++) {
      const resolved = resolveKey(patched.value, props.layerMask, props.defaultLayer, props.viewLayer, r, c)
      let description: KeyDescription | null = null
      let inherited = false
      let transparent = false
      if (resolved) {
        if (resolved.transparent) {
          transparent = true
          description = { kind: 'transparent', label: '—', sub: '▽', icon: null }
        } else {
          description = describeAction(resolved.entry, {
            os,
            snapshot: patched.value,
            profile: props.profile,
            layer: props.viewLayer,
            row: r,
            col: c,
          })
          inherited = resolved.fromLayer < props.viewLayer
          if (inherited) {
            description = {
              ...description,
              sub: description.sub ? `▽ ${description.sub}` : '▽ falls through',
            }
          }
        }
      }
      out.push({
        row: r,
        col: c,
        description,
        inherited,
        transparent,
        coord: `${r},${c}`,
      })
    }
  }
  return out
})

const gridStyle = computed(() => {
  const gap = props.snapshot.cols > 6 ? '6px' : undefined
  if (props.size === 'sm') {
    return {
      gridTemplateColumns: `repeat(${props.snapshot.cols}, minmax(0, 1fr))`,
      gridTemplateRows: `repeat(${props.snapshot.rows}, minmax(0, 1fr))`,
      gap,
    }
  }
  const ks = props.cellSize ? `${props.cellSize}px` : 'var(--ks, 92px)'
  return {
    gridTemplateColumns: `repeat(${props.snapshot.cols}, ${ks})`,
    gridTemplateRows: `repeat(${props.snapshot.rows}, ${ks})`,
    gap,
  }
})
</script>

<template>
  <div class="keygrid" :style="gridStyle" role="group" :aria-label="`Layer ${viewLayer} keymap`">
    <Keycap
      v-for="cell in cells"
      :key="cell.coord"
      :description="cell.description"
      :pressed="props.pressedKeys?.has(cell.coord) ?? false"
      :size="size"
      :accent="accent ?? undefined"
      :dimmed="dimmed"
      :transparent="cell.transparent"
      :inherited="cell.inherited"
      :modified="props.modifiedKeys?.has(cell.coord) ?? false"
      :selected="props.selected === cell.coord"
      :compact="compact"
      :coord="showCoords ? cell.coord : null"
      @click="emit('select', viewLayer, cell.row, cell.col)"
    />
  </div>
</template>
