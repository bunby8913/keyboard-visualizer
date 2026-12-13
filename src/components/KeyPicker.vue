<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import type { KeycodeInfo, KeyGroup } from '../lib/types'
import { canonical, catalog, loadCatalog } from '../lib/keycodes'
import { friendlyKeyName, detectOs } from '../lib/labels'

const props = withDefaults(
  defineProps<{
    modelValue?: string | null
    groups?: KeyGroup[]
    compact?: boolean
  }>(),
  {
    modelValue: null,
    groups: () => ['letter', 'number', 'function', 'navigation', 'editing', 'symbol', 'numpad', 'international', 'special', 'system'],
    compact: false,
  },
)

const emit = defineEmits<{ select: [code: string] }>()

const os = detectOs()
const search = ref('')
const loaded = ref(false)

function optionLabel(info: KeycodeInfo): string {
  const name = friendlyKeyName(info.qmk, os)
  if (info.group !== 'modifier') return name
  return `${info.qmk.startsWith('KC_R') ? 'Right' : 'Left'} ${name}`
}

onMounted(async () => {
  await loadCatalog()
  loaded.value = true
})

const filtered = computed(() => {
  const q = search.value.trim().toLowerCase()
  const groupSet = new Set(props.groups)
  return catalog.value.filter((info) => {
    if (!groupSet.has(info.group)) return false
    // The catalog also groups shortcut templates and one-shot actions under modifiers.
    if (info.group === 'modifier' && (info.raw < 0xe0 || info.raw > 0xe7)) return false
    if (!q) return true
    if (info.qmk.toLowerCase().includes(q)) return true
    if (optionLabel(info).toLowerCase().includes(q)) return true
    return info.aliases.some((a) => a.toLowerCase().includes(q))
  })
})

const grouped = computed(() => {
  const out: { group: KeyGroup; items: typeof filtered.value }[] = []
  for (const group of props.groups) {
    const items = filtered.value.filter((i) => i.group === group)
    if (items.length > 0) out.push({ group, items })
  }
  return out
})

function pick(code: string): void {
  emit('select', canonical(code))
  search.value = ''
}
</script>

<template>
  <div class="kpicker" :class="compact ? 'kpicker-compact' : ''">
    <input
      v-model="search"
      type="text"
      class="ksearch"
      placeholder="Search keys… (e.g. F13, Volume, Home)"
      aria-label="Search keys"
    >
    <div v-if="!loaded" class="pnote">Loading catalog…</div>
    <div v-else-if="filtered.length === 0" class="pnote">No matching keys</div>
    <div v-else class="klist" role="listbox" aria-label="Keycodes">
      <div v-for="group in grouped" :key="group.group" class="kgroup">
        <div class="kgroup-h">{{ group.group }}</div>
        <button
          v-for="item in group.items"
          :key="item.qmk"
          type="button"
          role="option"
          class="kitem"
          :class="canonical(item.qmk) === modelValue ? 'on' : ''"
          :aria-selected="canonical(item.qmk) === modelValue"
          @click="pick(item.qmk)"
        >
          <span class="kitem-label">{{ optionLabel(item) }}</span>
          <span class="kitem-code">{{ item.qmk }}</span>
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.kpicker {
  display: flex;
  flex-direction: column;
  gap: 8px;
  min-height: 0;
  flex: 1;
}

.klist {
  flex: 1;
  min-height: 120px;
  max-height: 280px;
  overflow-y: auto;
  border: 1px solid var(--border);
  border-radius: var(--r1);
  background: var(--surface);
  padding: 4px;
}

.kpicker-compact .klist {
  max-height: 150px;
}

.kgroup-h {
  font-size: 10px;
  letter-spacing: 0.09em;
  text-transform: uppercase;
  color: var(--faint);
  padding: 6px 8px 3px;
  position: sticky;
  top: 0;
  background: var(--surface);
  pointer-events: none;
  z-index: 1;
}

.kitem {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  width: 100%;
  padding: 4px 8px;
  border-radius: 6px;
  font-size: 12px;
  color: var(--text);
  text-align: left;
}

.kitem:hover {
  background: var(--surface-2);
}

.kitem.on {
  background: var(--surface-3);
  color: var(--text);
}

.kitem-label {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.kitem-code {
  font-family: var(--mono);
  font-size: 10.5px;
  color: var(--faint);
  flex: none;
}
</style>
