<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useDevice } from '../composables/useDevice'

const { unlockProgress, unlock, snapshot } = useDevice()

const emit = defineEmits<{ close: [] }>()

const TOTAL_STEPS = 2

const closeBtn = ref<HTMLButtonElement | null>(null)

const started = ref(false)

onMounted(() => {
  closeBtn.value?.focus()
  if (!started.value) {
    started.value = true
    void unlock()
  }
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
})

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') emit('close')
}

const progressPct = computed(() => {
  if (unlockProgress.value.unlocked) return 100
  const c = unlockProgress.value.counter
  return Math.min(100, Math.round((c / TOTAL_STEPS) * 100))
})

const progressText = computed(() => {
  const p = unlockProgress.value
  if (p.unlocked) return 'unlocked ✓'
  if (!p.inProgress) return 'waiting for unlock sequence…'
  return `waiting for unlock sequence… step ${p.counter}/${TOTAL_STEPS}`
})

const cells = computed(() => {
  const rows = snapshot.value?.rows ?? 4
  const cols = snapshot.value?.cols ?? 4
  const hot = new Set(unlockProgress.value.keys.map(([r, c]) => `${r},${c}`))
  const out: { coord: string; hot: boolean }[] = []
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const coord = `${r},${c}`
      out.push({ coord, hot: hot.has(coord) })
    }
  }
  return out
})
</script>

<template>
  <div class="dialog-backdrop" @click.self="emit('close')">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="unlock-title">
      <h5 id="unlock-title">🔒 Unlock required</h5>
      <p class="dsub">
        Hold the two highlighted keys (0,0 and 0,1) on the pad for a few seconds. Note: they still send their
        actions while held.
      </p>
      <div
        class="mini-grid keygrid"
        :style="{ gridTemplateColumns: `repeat(${snapshot?.cols ?? 4}, minmax(0, 1fr))` }"
        aria-label="Unlock key positions"
      >
        <div
          v-for="cell in cells"
          :key="cell.coord"
          class="mini-cell"
          :class="cell.hot ? 'hot' : ''"
        >
          <span v-if="(snapshot?.cols ?? 4) <= 6" class="mini-coord">{{ cell.coord }}</span>
        </div>
      </div>
      <div class="prog" role="progressbar" :aria-valuenow="progressPct" aria-valuemin="0" aria-valuemax="100">
        <i :style="{ width: `${progressPct}%` }"></i>
      </div>
      <div class="prog-line">{{ progressText }}</div>
      <div class="dactions">
        <button ref="closeBtn" type="button" class="btn" @click="emit('close')">Close</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.dactions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
  margin-top: 12px;
}

.mini-grid {
  margin-bottom: 12px;
  gap: 6px;
}

.mini-cell {
  position: relative;
  aspect-ratio: 1;
  border: 1px dashed var(--border);
  border-radius: 6px;
  display: grid;
  place-items: center;
  min-width: 0;
  overflow: hidden;
}

.mini-coord {
  font-family: var(--mono);
  font-size: 8px;
  color: var(--faint);
}

.mini-cell.hot {
  border-color: var(--l0);
  color: var(--l0);
  animation: pulse 1.2s ease-in-out infinite;
}
</style>
