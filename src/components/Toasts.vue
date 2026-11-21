<script setup lang="ts">
import { useToast } from '../composables/useToast'

const { toasts } = useToast()
</script>

<template>
  <div class="toasts" role="status" aria-live="polite">
    <div v-for="t in toasts" :key="t.id" class="toast" :class="`toast-${t.kind}`">
      <span class="toast-text">{{ t.text }}</span>
    </div>
  </div>
</template>

<style scoped>
.toasts {
  position: fixed;
  right: 16px;
  bottom: 16px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  z-index: 60;
  max-width: 360px;
}

.toast {
  display: flex;
  align-items: center;
  gap: 8px;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r2);
  padding: 9px 13px;
  font-size: 12px;
  color: var(--text);
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
}

.toast-success {
  border-color: color-mix(in srgb, var(--l5) 50%, var(--border));
}

.toast-error {
  border-color: color-mix(in srgb, var(--l9) 50%, var(--border));
}

.toast-text {
  word-break: break-word;
}

.toast svg {
  width: 12px;
  height: 12px;
  flex: none;
  color: var(--faint);
}
</style>
