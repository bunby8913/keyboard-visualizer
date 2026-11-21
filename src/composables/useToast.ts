import { reactive } from 'vue'

export type ToastKind = 'info' | 'success' | 'error'

export interface Toast { id: number; kind: ToastKind; text: string }

const toasts = reactive<Toast[]>([])
let nextId = 1

export function useToast() {
  function toast(text: string, kind: ToastKind = 'info'): void {
    const id = nextId++
    toasts.push({ id, kind, text })
    setTimeout(() => {
      const i = toasts.findIndex((t) => t.id === id)
      if (i >= 0) toasts.splice(i, 1)
    }, 4000)
  }
  return { toasts, toast }
}
