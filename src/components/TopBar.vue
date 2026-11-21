<script setup lang="ts">
import { computed, ref } from 'vue'
import { Lock, LockOpen, Cpu, Settings } from '@lucide/vue'
import { useDevice } from '../composables/useDevice'
import UnlockDialog from './UnlockDialog.vue'
import SettingsPopover from './SettingsPopover.vue'

const { status } = useDevice()

const showUnlock = ref(false)
const showSettings = ref(false)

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
    <div class="settings-wrap">
      <button
        type="button"
        class="iconbtn-gear"
        aria-label="Display settings"
        aria-haspopup="dialog"
        :aria-expanded="showSettings"
        @click="showSettings = !showSettings"
      >
        <Settings aria-hidden="true" />
      </button>
      <SettingsPopover v-if="showSettings" @close="showSettings = false" />
    </div>
    <UnlockDialog v-if="showUnlock" @close="showUnlock = false" />
  </header>
</template>

<style scoped>
.settings-wrap {
  position: relative;
  flex: none;
}

.iconbtn-gear {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  border-radius: var(--r1);
  width: 28px;
  height: 28px;
  display: grid;
  place-items: center;
}

.iconbtn-gear:hover {
  color: var(--text);
}

.iconbtn-gear svg {
  width: 14px;
  height: 14px;
}
</style>
