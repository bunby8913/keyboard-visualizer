<script setup lang="ts">
import { computed, onMounted, watch } from 'vue'
import { useRoute } from 'vue-router'
import TopBar from './components/TopBar.vue'
import ConfirmDialog from './components/ConfirmDialog.vue'
import Toasts from './components/Toasts.vue'
import { useDevice } from './composables/useDevice'
import { useProfile } from './composables/useProfile'

const route = useRoute()
const bare = computed(() => route.meta.bare === true)

const device = useDevice()
const profileComposable = useProfile()

onMounted(() => {
  void device.init()
  void profileComposable.init()
})

watch(
  bare,
  (value) => {
    document.documentElement.classList.toggle('transparent-bg', value)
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
