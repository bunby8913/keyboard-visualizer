<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useConfirm } from '../composables/useConfirm'

const { state, settle } = useConfirm()

const confirmBtn = ref<HTMLButtonElement | null>(null)

function onKeydown(e: KeyboardEvent): void {
  if (!state.open) return
  if (e.key === 'Escape') {
    e.preventDefault()
    settle(false)
    return
  }
  if (e.key === 'Tab') {
    e.preventDefault()
    const dialog = document.querySelector('.confirm-dialog')
    const buttons = dialog?.querySelectorAll('button')
    if (buttons && buttons.length > 0) {
      const list = Array.from(buttons)
      const idx = list.indexOf(document.activeElement as HTMLButtonElement)
      const next = e.shiftKey ? (idx <= 0 ? list.length - 1 : idx - 1) : (idx === list.length - 1 ? 0 : idx + 1)
      list[next]?.focus()
    }
  }
}

onMounted(() => {
  window.addEventListener('keydown', onKeydown, true)
  confirmBtn.value?.focus()
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown, true)
})
</script>

<template>
  <div v-if="state.open" class="dialog-backdrop" @click.self="settle(false)">
    <div
      class="dialog confirm-dialog"
      role="alertdialog"
      aria-modal="true"
      :aria-labelledby="'confirm-title'"
      :aria-describedby="'confirm-message'"
    >
      <h5 id="confirm-title">{{ state.title }}</h5>
      <p id="confirm-message" class="dsub">{{ state.message }}</p>
      <div class="dactions">
        <button type="button" class="btn" @click="settle(false)">{{ state.cancelLabel }}</button>
        <button
          ref="confirmBtn"
          type="button"
          class="btn"
          :class="state.danger ? 'danger' : 'primary'"
          @click="settle(true)"
        >
          {{ state.confirmLabel }}
        </button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.dialog-backdrop {
  z-index: 60;
}

.confirm-dialog {
  max-width: 460px;
}

.dactions {
  display: flex;
  gap: 8px;
  justify-content: flex-end;
  margin-top: 14px;
}

.btn.danger {
  background: var(--l9);
  border-color: var(--l9);
  color: #0e1014;
  font-weight: 600;
}
</style>
