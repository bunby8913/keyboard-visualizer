<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { ICON_NAMES, resolveIcon } from '../lib/icons'

const props = withDefaults(
  defineProps<{ modelValue?: string | null }>(),
  { modelValue: null },
)

const emit = defineEmits<{ select: [icon: string | null]; close: [] }>()

const search = ref('')
const searchInput = ref<HTMLInputElement | null>(null)

const filtered = computed(() => {
  const q = search.value.trim().toLowerCase()
  if (!q) return ICON_NAMES
  return ICON_NAMES.filter((n) => n.includes(q))
})

onMounted(() => {
  searchInput.value?.focus()
  window.addEventListener('keydown', onKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', onKeydown)
})

function onKeydown(e: KeyboardEvent): void {
  if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  }
}

function pick(icon: string | null): void {
  emit('select', icon)
  emit('close')
}
</script>

<template>
  <div class="ipop" role="dialog" aria-label="Pick an icon">
    <input
      ref="searchInput"
      v-model="search"
      type="text"
      class="ksearch"
      placeholder="Search icons…"
      aria-label="Search icons"
    >
    <div class="ipop-grid">
      <button type="button" class="ipop-item" :class="modelValue === null ? 'on' : ''" @click="pick(null)">
        <span class="ipop-none">None</span>
      </button>
      <button
        v-for="name in filtered"
        :key="name"
        type="button"
        class="ipop-item"
        :class="modelValue === name ? 'on' : ''"
        :title="name"
        :aria-label="`Icon ${name}`"
        @click="pick(name)"
      >
        <component :is="resolveIcon(name)" aria-hidden="true" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.ipop {
  position: absolute;
  right: 0;
  bottom: calc(100% + 6px);
  width: 250px;
  background: var(--surface-2);
  border: 1px solid var(--border);
  border-radius: var(--r2);
  padding: 10px;
  box-shadow: 0 10px 30px rgba(0, 0, 0, 0.45);
  z-index: 30;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.ipop-grid {
  display: grid;
  grid-template-columns: repeat(6, 1fr);
  gap: 4px;
  max-height: 190px;
  overflow-y: auto;
}

.ipop-item {
  aspect-ratio: 1;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  border-radius: 6px;
  background: var(--surface);
  color: var(--muted);
}

.ipop-item:hover {
  color: var(--text);
  border-color: var(--accent);
}

.ipop-item.on {
  border-color: var(--accent);
  color: var(--text);
}

.ipop-item svg {
  width: 14px;
  height: 14px;
}

.ipop-none {
  font-size: 9px;
}
</style>
