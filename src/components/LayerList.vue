<script setup lang="ts">
import { computed } from 'vue'
import type { Profile, Snapshot } from '../lib/types'

const props = withDefaults(
  defineProps<{
    snapshot: Snapshot
    profile: Profile | null
    active: number
    selected: number
    narrow?: boolean
  }>(),
  { narrow: false },
)

const emit = defineEmits<{ select: [layer: number] }>()

const rows = computed(() => {
  const out: { layer: number; name: string; color: string; count: number }[] = []
  for (let l = 0; l < props.snapshot.layerCount; l++) {
    const meta = props.profile?.layers[l]
    const keymap = props.snapshot.keymap[l]
    let count = 0
    for (const row of keymap) {
      for (const entry of row) {
        if (entry.action.kind !== 'none' && entry.action.kind !== 'transparent') count++
      }
    }
    out.push({
      layer: l,
      name: meta?.name ?? `Layer ${l}`,
      color: meta?.color ?? 'var(--muted)',
      count,
    })
  }
  return out
})
</script>

<template>
  <div class="layerlist" :class="props.narrow ? 'rail' : ''" role="listbox" aria-label="Layers">
    <button
      v-for="row in rows"
      :key="row.layer"
      type="button"
      role="option"
      :aria-selected="row.layer === selected"
      class="lrow"
      :class="[
        row.layer === selected ? 'on' : '',
        row.layer === active ? 'on-active' : '',
        row.count === 0 && row.layer !== active ? 'dim' : '',
      ]"
      :style="{ '--kc-acc': row.color }"
      :title="row.name"
      @click="emit('select', row.layer)"
    >
      <i class="ldot" :style="{ background: row.color }" aria-hidden="true"></i>
      <template v-if="!props.narrow">
        <span class="lname">{{ row.name }}</span>
        <span v-if="row.layer === active" class="ltag">ACTIVE</span>
        <span class="lcount">{{ row.count > 0 ? row.count : 'empty' }}</span>
      </template>
      <span v-else class="lshort">L{{ row.layer }}</span>
    </button>
  </div>
</template>

<style scoped>
.layerlist {
  width: 150px;
  flex: none;
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.layerlist.rail {
  width: 56px;
}

.layerlist.rail .lrow {
  justify-content: flex-start;
  padding: 6px 7px;
  gap: 4px;
}

.lshort {
  font-family: var(--mono);
  font-size: 10.5px;
  color: var(--muted);
}

.lrow.on .lshort {
  color: var(--text);
}
</style>
