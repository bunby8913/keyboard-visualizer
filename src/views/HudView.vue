<script setup lang="ts">
import { computed, watch } from 'vue'
import { Grip } from '@lucide/vue'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import KeyGrid from '../components/KeyGrid.vue'

const { status, snapshot, layerState, pressed, init } = useDevice()
const { profile, init: initProfile } = useProfile()

void init()
void initProfile()

const displayed = computed(() => layerState.value.active)

const accent = computed(() => profile.value?.layers[displayed.value]?.color ?? null)

const layerName = computed(
  () => profile.value?.layers[displayed.value]?.name ?? `Layer ${displayed.value}`,
)

const emptyTitle = computed(() => {
  switch (status.value.state) {
    case 'searching':
      return `Plug in ${status.value.deviceName ?? 'your keyboard'}`
    case 'permissionDenied':
      return 'No access to the pad — open Padlet for setup'
    case 'error':
      return 'Pad error'
    default:
      return 'Waiting for pad…'
  }
})

const emptyNote = computed(() => {
  const msg = status.value.message
  if (!msg) return null
  return msg.length > 80 ? `${msg.slice(0, 80)}…` : msg
})

async function openMain(): Promise<void> {
  if (!('__TAURI_INTERNALS__' in window)) return
  try {
    const { Window } = await import('@tauri-apps/api/window')
    const main = await Window.getByLabel('main')
    if (main) {
      await main.show()
      await main.setFocus()
    }
  } catch {
    return
  }
}

watch(
  displayed,
  (layer) => {
    const color = profile.value?.layers[layer]?.color
    if (color) document.documentElement.style.setProperty('--accent', color)
  },
  { immediate: true },
)

function isTauri(): boolean {
  return '__TAURI_INTERNALS__' in window
}

async function startResize(): Promise<void> {
  if (!isTauri()) return
  try {
    const { getCurrentWindow } = await import('@tauri-apps/api/window')
    await getCurrentWindow().startResizeDragging('SouthEast')
  } catch {
    return
  }
}
</script>

<template>
  <div class="hud-page">
    <div class="hud-panel">
      <div class="hud-header" data-tauri-drag-region>
        <i
          class="hud-dot"
          :style="{ background: accent ?? 'var(--muted)' }"
          data-tauri-drag-region
          aria-hidden="true"
        ></i>
        <span class="hud-layer" data-tauri-drag-region>L{{ displayed }} {{ layerName }}</span>
        <span class="hud-mark" data-tauri-drag-region>padlet</span>
      </div>
      <div class="hud-grid-wrap">
        <Transition name="crossfade">
          <div v-if="snapshot" :key="displayed" class="hud-grid-stage">
            <KeyGrid
              :snapshot="snapshot"
              :layer-mask="layerState.layerMask"
              :default-layer="layerState.defaultLayer"
              :view-layer="displayed"
              size="sm"
              :accent="accent"
              compact
              :profile="profile"
              :pressed-keys="pressed"
            />
          </div>
        </Transition>
        <div v-if="!snapshot" class="hud-empty">
          <div class="hud-empty-title">{{ emptyTitle }}</div>
          <div v-if="emptyNote" class="hud-empty-note">{{ emptyNote }}</div>
          <button type="button" class="hud-open" @click="openMain">Open Padlet</button>
        </div>
      </div>
      <button
        type="button"
        class="hud-grip"
        aria-label="Resize window"
        @pointerdown.prevent="startResize"
      >
        <Grip aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.hud-page {
  position: fixed;
  inset: 0;
  display: flex;
}

.hud-panel {
  position: relative;
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
  background: rgba(22, 25, 32, 0.92);
  border: 1px solid var(--border);
  border-radius: 14px;
  overflow: hidden;
  container-type: size;
}

.hud-header {
  height: 26px;
  flex: none;
  display: flex;
  align-items: center;
  gap: 7px;
  user-select: none;
}

.hud-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex: none;
}

.hud-layer {
  font-size: 11px;
  color: var(--text);
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.hud-mark {
  margin-left: auto;
  font-size: 9.5px;
  color: var(--faint);
  letter-spacing: 0.04em;
}

.hud-grid-wrap {
  flex: 1;
  min-height: 0;
  position: relative;
}

.hud-grid-stage {
  position: absolute;
  inset: 0;
}

.hud-grid-stage :deep(.keygrid) {
  width: 100%;
  height: 100%;
  gap: 6px;
}

.hud-grid-stage :deep(.keycap) {
  border-radius: 9px;
}

.hud-grid-stage :deep(.keycap .lbl) {
  font-size: clamp(6px, 5.5cqw, 11px);
}

.hud-grid-stage :deep(.keycap .sub) {
  font-size: clamp(4px, 4cqw, 8px);
}

.hud-grid-stage :deep(.keycap .kc-icon svg) {
  width: clamp(7px, 5.5cqw, 11px);
  height: clamp(7px, 5.5cqw, 11px);
}

.hud-grip {
  position: absolute;
  bottom: 2px;
  right: 2px;
  padding: 3px;
  color: var(--faint);
  border-radius: 6px;
  z-index: 2;
}

.hud-grip svg {
  width: 12px;
  height: 12px;
}

.hud-grip:hover {
  color: var(--muted);
}

.hud-empty {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 6px;
  padding: 12px;
  text-align: center;
}

.hud-empty-title {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text);
}

.hud-empty-note {
  font-size: 10px;
  color: var(--faint);
  overflow: hidden;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
}

.hud-open {
  margin-top: 2px;
  font-size: 10.5px;
  color: var(--accent);
  text-decoration: underline;
  padding: 2px 6px;
  border-radius: 4px;
}
</style>
