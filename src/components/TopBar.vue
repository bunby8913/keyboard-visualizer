<script setup lang="ts">
import { computed, ref } from 'vue'
import { Lock, LockOpen, Cpu } from '@lucide/vue'
import { useDevice } from '../composables/useDevice'
import UnlockDialog from './UnlockDialog.vue'

const { status } = useDevice()

const showUnlock = ref(false)

const deviceText = computed(() => {
  const st = status.value
  const name = st.deviceName ?? 'pad'
  switch (st.state) {
    case 'connected':
      return `${name} · connected`
    case 'searching':
      return `${name} · searching`
    case 'permissionDenied':
      return `${name} · no access`
    case 'error':
      return `${name} · error`
  }
})

const dotClass = computed(() => {
  switch (status.value.state) {
    case 'connected':
      return 'ok'
    case 'permissionDenied':
      return 'warn'
    case 'error':
      return 'bad'
    default:
      return ''
  }
})
</script>

<template>
  <header class="topbar">
    <span class="wordmark">pad<span>let</span></span>
    <nav class="seg" aria-label="Mode">
      <RouterLink to="/" exact-active-class="on" class="live-link">● Live</RouterLink>
      <RouterLink to="/configure" active-class="on">Configure</RouterLink>
    </nav>
    <span class="pill">
      <i class="gdot" :class="dotClass" aria-hidden="true"></i>
      {{ deviceText }}
    </span>
    <span
      v-if="status.padletFirmware"
      class="pill lockchip fw-chip"
      title="Permanently unlocked · exact layer reporting"
    >
      <Cpu aria-hidden="true" />
      Padlet firmware
    </span>
    <button
      v-else
      type="button"
      class="pill lockchip"
      :class="status.unlocked ? 'unlocked' : ''"
      :aria-label="status.unlocked ? 'Device unlocked' : 'Device locked, open unlock dialog'"
      @click="showUnlock = true"
    >
      <Lock v-if="!status.unlocked" aria-hidden="true" />
      <LockOpen v-else aria-hidden="true" />
      {{ status.unlocked ? 'Unlocked' : 'Locked' }}
    </button>
    <UnlockDialog v-if="showUnlock" @close="showUnlock = false" />
  </header>
</template>
