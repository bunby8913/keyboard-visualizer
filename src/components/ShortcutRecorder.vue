<script setup lang="ts">
import { computed, ref } from 'vue'
import type { Mod } from '../lib/types'
import { domCodeToKeycode } from '../lib/keycodes'
import { detectOs } from '../lib/labels'

const emit = defineEmits<{ record: [mods: Mod[], code: string]; cancel: [] }>()

const os = detectOs()
const focused = ref(false)
const liveMods = ref<Mod[]>([])

const MOD_GLYPHS: Record<Mod, [string, string]> = {
  ctrl: ['⌃', 'Ctrl'],
  alt: ['⌥', 'Alt'],
  shift: ['⇧', 'Shift'],
  gui: ['⌘', 'Super'],
}

const liveText = computed(() =>
  liveMods.value.map((m) => (os === 'mac' ? MOD_GLYPHS[m][0] : MOD_GLYPHS[m][1])).join(''),
)

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    liveMods.value = []
    emit('cancel')
    return
  }
  const code = domCodeToKeycode(e.code)
  const mods: Mod[] = []
  if (e.ctrlKey) mods.push('ctrl')
  if (e.shiftKey) mods.push('shift')
  if (e.altKey) mods.push('alt')
  if (e.metaKey) mods.push('gui')
  liveMods.value = mods
  if (!code || /^(KC_LCTRL|KC_RCTRL|KC_LSHIFT|KC_RSHIFT|KC_LALT|KC_RALT|KC_LGUI|KC_RGUI)$/.test(code)) return
  emit('record', mods, code)
}

function onBlur(): void {
  focused.value = false
  liveMods.value = []
}
</script>

<template>
  <div
    class="recorder"
    :class="focused ? 'recording' : ''"
    tabindex="0"
    role="textbox"
    aria-label="Shortcut recorder, press a key combination"
    @focus="focused = true"
    @blur="onBlur"
    @keydown.prevent="onKeydown"
  >
    <div class="rchips" aria-hidden="true">
      <span v-for="m in liveMods" :key="m" class="rchip">
        {{ os === 'mac' ? MOD_GLYPHS[m][0] : MOD_GLYPHS[m][1] }}
      </span>
    </div>
    <span v-if="focused && liveMods.length > 0" class="rec-live">{{ liveText }} + …</span>
    <span v-else-if="focused" class="rec-hint">Press a shortcut…</span>
    <span v-else class="rec-hint">Click here, then press a shortcut…</span>
    <span class="rec-esc">Esc cancels</span>
  </div>
</template>

<style scoped>
.recorder {
  background: var(--surface);
  border: 1px solid var(--border);
  border-radius: var(--r1);
  padding: 10px 12px;
  font-size: 12.5px;
  color: var(--muted);
  display: flex;
  flex-direction: column;
  gap: 5px;
  cursor: text;
  min-height: 62px;
}

.recorder:focus-visible {
  outline: 2px solid var(--accent);
  outline-offset: 2px;
}

.recorder.recording {
  border-color: var(--accent);
  box-shadow: 0 0 0 1px color-mix(in srgb, var(--accent) 30%, transparent);
}

.rchips {
  display: flex;
  gap: 5px;
  min-height: 20px;
}

.rchip {
  background: var(--surface-3);
  border: 1px solid var(--border);
  border-radius: 6px;
  padding: 1px 8px;
  font-family: var(--mono);
  font-size: 12px;
  color: var(--text);
}

.rec-live {
  font-family: var(--mono);
  font-size: 12px;
  color: var(--text);
}

.rec-hint {
  font-size: 12px;
}

.rec-esc {
  font-size: 10px;
  color: var(--faint);
}
</style>
