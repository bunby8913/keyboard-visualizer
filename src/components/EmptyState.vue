<script setup lang="ts">
import { Keyboard } from '@lucide/vue'

defineProps<{
  title: string
  note?: string
}>()
</script>

<template>
  <div class="empty-state">
    <Keyboard aria-hidden="true" />
    <div class="title">{{ title }}</div>
    <div v-if="note" class="note">{{ note }}</div>
  </div>
</template>
