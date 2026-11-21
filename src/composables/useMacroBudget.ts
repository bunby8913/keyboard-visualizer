import { computed } from 'vue'
import { canonical, catalog } from '../lib/keycodes'
import { macroBufferUsed } from '../lib/macroBudget'
import { useDevice } from './useDevice'
import { useDraft } from './useDraft'

export function useMacroBudget() {
  const device = useDevice()
  const draft = useDraft()
  return computed(() => {
    const snap = device.snapshot.value
    if (!snap) return null
    const rawOf = (code: string): number | undefined =>
      catalog.value.find((i) => i.qmk === canonical(code))?.raw
    const effective = snap.macros.map((steps, i) => draft.macros.get(i) ?? steps)
    const used = macroBufferUsed(effective, rawOf)
    return { used, total: snap.macroBufferSize, over: used > snap.macroBufferSize }
  })
}
