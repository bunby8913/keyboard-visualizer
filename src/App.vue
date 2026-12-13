<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import TopBar from './components/TopBar.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import Toasts from './components/Toasts.vue'
import { useDevice } from './composables/useDevice'
import { useProfile } from './composables/useProfile'
import { useSettings } from './composables/useSettings'

const route = useRoute()
const bare = computed(() => route.meta.bare === true)

const device = useDevice()
const profileComposable = useProfile()
const settingsComposable = useSettings()

onMounted(() => {
  void device.init()
  void profileComposable.init()
  void settingsComposable.init()
  window.addEventListener('keydown', onScaleShortcut)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onScaleShortcut)
})

function onScaleShortcut(e: KeyboardEvent): void {
  if (!(e.ctrlKey || e.metaKey) || e.altKey) return
  if (route.meta.bare === true) return
  const target = document.activeElement as HTMLElement | null
  const tag = target?.tagName
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target?.isContentEditable) return
  if (target?.closest('.recorder')) return
  const key = e.key
  if (key !== '=' && key !== '+' && key !== '-' && key !== '0') return
  e.preventDefault()
  const s = settingsComposable.settings.value
  if (key === '0') {
    settingsComposable.update({ keyTextScale: 1 })
    return
  }
  const delta = key === '-' ? -0.1 : 0.1
  const next = Math.min(2, Math.max(0.8, Math.round((s.keyTextScale + delta) * 10) / 10))
  settingsComposable.update({ keyTextScale: next })
}

watch(
  bare,
  (value) => {
    document.documentElement.classList.toggle('transparent-bg', value)
  },
  { immediate: true },
)

watch(
  () => settingsComposable.settings.value.keyPressAnimation,
  (enabled) => {
    document.documentElement.classList.toggle('no-key-anim', !enabled)
  },
  { immediate: true },
)
</script>

<template>
  <ConfirmDialog />
  <div v-if="bare" class="hud-root">
    <RouterView />
  </div>
  <div v-else class="app-shell">
    <TopBar />
    <RouterView />
    <Toasts />
  </div>
</template>
