<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { unlockCancel } from '../lib/api'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useConfirm } from '../composables/useConfirm'
import { useToast } from '../composables/useToast'
import { describeAction, detectOs } from '../lib/labels'

const { status, snapshot, unlockProgress, unlock } = useDevice()
const { profile } = useProfile()
const { confirm } = useConfirm()
const { toast } = useToast()
const os = detectOs()

const emit = defineEmits<{ close: [] }>()

const phase = ref<'intro' | 'progress' | 'success'>('intro')
const restarted = ref(false)
let restartedTimer: ReturnType<typeof setTimeout> | null = null
const startBtn = ref<HTMLButtonElement | null>(null)

const deviceName = computed(() => status.value.deviceName ?? 'keyboard')

const holdText = computed(() => {
  const snap = snapshot.value
  const describe = (r: number, c: number): string => {
    const entry = snap?.keymap[0]?.[r]?.[c]
    if (!snap || !entry) return `${r},${c}`
    return describeAction(entry, { os, snapshot: snap, profile: profile.value, layer: 0, row: r, col: c }).label
  }
  return `${describe(0, 0)} + ${describe(0, 1)}`
})

const rows = computed(() => snapshot.value?.rows ?? 4)
const cols = computed(() => snapshot.value?.cols ?? 4)

const cells = computed(() => {
  const keys: [number, number][] =
    phase.value === 'intro'
      ? [[0, 0], [0, 1]]
      : unlockProgress.value.keys.length > 0
        ? unlockProgress.value.keys
        : [[0, 0], [0, 1]]
  const hot = new Set(keys.map(([r, c]) => `${r},${c}`))
  const out: { coord: string; hot: boolean }[] = []
  for (let r = 0; r < rows.value; r++) {
    for (let c = 0; c < cols.value; c++) {
      const coord = `${r},${c}`
      out.push({ coord, hot: hot.has(coord) })
    }
  }
  return out
})

const effectiveCounter = computed(() => {
  const c = unlockProgress.value.counter
  if (c >= 50 || c === 255) return 0
  return Math.max(0, c)
})

const progressPct = computed(() => {
  if (unlockProgress.value.unlocked) return 100
  return Math.round(((50 - effectiveCounter.value) / 50) * 100)
})

const secondsLeft = computed(() => Math.ceil(effectiveCounter.value * 0.2))

function start(): void {
  phase.value = 'progress'
  void unlock()
}

async function stopUnlock(): Promise<void> {
  const ok = await confirm({
    title: 'Stop unlocking?',
    message: 'The keyboard will keep ignoring keys until you replug it.',
    confirmLabel: 'Stop',
    danger: true,
  })
  if (!ok) return
  try {
    await unlockCancel()
  } catch {
    return
  }
  toast('Replug the keyboard to make it type again')
  emit('close')
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key !== 'Escape') return
  e.preventDefault()
  if (phase.value === 'progress') void stopUnlock()
  else if (phase.value === 'intro') emit('close')
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown)
  startBtn.value?.focus()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  if (restartedTimer) clearTimeout(restartedTimer)
})

watch(
  () => unlockProgress.value.counter,
  (now, before) => {
    if (phase.value !== 'progress' || before === undefined) return
    if (now > before && now < 50) {
      restarted.value = true
      if (restartedTimer) clearTimeout(restartedTimer)
      restartedTimer = setTimeout(() => {
        restarted.value = false
      }, 1600)
    }
  },
)

watch(
  () => unlockProgress.value.unlocked,
  (unlocked) => {
    if (!unlocked) return
    phase.value = 'success'
    setTimeout(() => emit('close'), 1000)
  },
)
</script>

<template>
  <div class="dialog-backdrop" @click.self="phase === 'progress' ? stopUnlock() : emit('close')">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="unlock-title">
      <template v-if="phase === 'intro'">
        <h5 id="unlock-title">Unlock {{ deviceName }}</h5>
        <p class="dsub">
          Vial requires a physical confirmation. After you press Start, the keyboard stops typing until it
          is unlocked. Then hold the two highlighted keys ({{ holdText }}) for about 10 seconds. Releasing
          early restarts the count. Unlocking lasts until the keyboard is unplugged.
        </p>
        <div
          class="mini-grid keygrid"
          :style="{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))` }"
          aria-label="Unlock key positions"
        >
          <div
            v-for="cell in cells"
            :key="cell.coord"
            class="mini-cell"
            :class="cell.hot ? 'hot' : ''"
          >
            <span v-if="cols <= 6" class="mini-coord">{{ cell.coord }}</span>
          </div>
        </div>
        <div class="dactions">
          <button type="button" class="btn" @click="emit('close')">Cancel</button>
          <button ref="startBtn" type="button" class="btn primary" @click="start">Start</button>
        </div>
      </template>

      <template v-else-if="phase === 'progress'">
        <h5 id="unlock-title">Unlock {{ deviceName }}</h5>
        <div class="unlock-big" role="progressbar" :aria-valuenow="progressPct" aria-valuemin="0" aria-valuemax="100">
          <i :style="{ width: `${progressPct}%` }"></i>
        </div>
        <div class="prog-line unlock-status">
          <template v-if="restarted">Keep holding — count restarted</template>
          <template v-else>Hold {{ holdText }}… {{ secondsLeft }} s left</template>
        </div>
        <p class="dsub">The keyboard ignores all keys while unlocking. Replug it to cancel outside Padlet.</p>
        <div class="dactions">
          <button type="button" class="btn" @click="stopUnlock">Stop</button>
        </div>
      </template>

      <template v-else>
        <h5 id="unlock-title">Unlocked ✓</h5>
        <p class="dsub">{{ deviceName }} is unlocked. Macros and live key presses are now available.</p>
      </template>
    </div>
  </div>
</template>

<style scoped>
.dactions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
  margin-top: 14px;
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

.unlock-big {
  height: 10px;
  border-radius: 5px;
  background: var(--surface-3);
  overflow: hidden;
  margin: 14px 0 8px;
}

.unlock-big i {
  display: block;
  height: 100%;
  background: var(--l5);
  transition: width 0.18s ease;
}

.unlock-status {
  color: var(--text);
  font-size: 12.5px;
  margin-bottom: 8px;
}
</style>
