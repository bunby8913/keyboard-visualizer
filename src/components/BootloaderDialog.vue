<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { rebootBootloader } from '../lib/api'
import { useToast } from '../composables/useToast'

const props = defineProps<{ deviceName: string; board: string }>()

const emit = defineEmits<{ close: [] }>()

const phase = ref<'working' | 'done'>('working')
const backupPath = ref<string | null>(null)
const copied = ref(false)

let copiedTimer: ReturnType<typeof setTimeout> | null = null

const flashCmd = `./firmware/flash.sh ${props.board}`

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  try {
    const res = await rebootBootloader()
    backupPath.value = res.backupPath
    phase.value = 'done'
  } catch (err) {
    useToast().toast(`Reboot failed: ${err instanceof Error ? err.message : String(err)}`, 'error')
    emit('close')
  }
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
  if (copiedTimer) clearTimeout(copiedTimer)
})

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape' && phase.value === 'done') emit('close')
}

async function copy(text: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = true
    if (copiedTimer) clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => {
      copied.value = false
    }, 1500)
  } catch {
    copied.value = false
  }
}
</script>

<template>
  <div class="dialog-backdrop" @click.self="phase === 'done' && emit('close')">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="bootloader-title">
      <template v-if="phase === 'working'">
        <h5 id="bootloader-title">Rebooting {{ deviceName }}…</h5>
        <p class="dsub">Saving a backup and rebooting the keyboard into the bootloader.</p>
      </template>
      <template v-else>
        <h5 id="bootloader-title">{{ deviceName }} is in the bootloader</h5>
        <p class="dsub">
          The keyboard stops working until you flash it — or replug it to cancel. Flashing resets its
          keymap; afterwards import the backup (⋯ → Import).
        </p>
        <div class="bl-row">
          <span class="bl-label">Backup</span>
          <span class="mono bl-path">{{ backupPath }}</span>
          <button type="button" class="btn" @click="copy(backupPath ?? '')">
            {{ copied ? 'Copied ✓' : 'Copy' }}
          </button>
        </div>
        <pre class="code">{{ flashCmd }}</pre>
        <div class="bl-row">
          <button type="button" class="btn" @click="copy(flashCmd)">
            {{ copied ? 'Copied ✓' : 'Copy command' }}
          </button>
          <span class="pnote">then ⋯ → Import backup</span>
        </div>
        <div class="dactions">
          <button type="button" class="btn" @click="emit('close')">Close</button>
        </div>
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

.bl-row {
  display: flex;
  align-items: center;
  gap: 10px;
  margin-bottom: 10px;
  min-width: 0;
}

.bl-label {
  font-size: 11px;
  color: var(--faint);
  flex: none;
}

.bl-path {
  font-size: 10.5px;
  color: var(--muted);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  flex: 1;
  min-width: 0;
}
</style>
