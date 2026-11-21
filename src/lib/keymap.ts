import type { Snapshot } from './types'

export interface ResolvedKey {
  entry: Snapshot['keymap'][number][number][number]
  fromLayer: number
  transparent: boolean
}

export function resolveKey(
  snapshot: Snapshot,
  layerMask: number,
  defaultLayer: number,
  viewLayer: number,
  row: number,
  col: number,
): ResolvedKey | null {
  const top = snapshot.keymap[viewLayer]?.[row]?.[col]
  if (!top) return null
  if (top.action.kind !== 'transparent') {
    return { entry: top, fromLayer: viewLayer, transparent: false }
  }
  const mask = layerMask | (1 << defaultLayer)
  for (let l = viewLayer; l >= 0; l--) {
    if (l !== viewLayer && (mask & (1 << l)) === 0) continue
    const entry = snapshot.keymap[l]?.[row]?.[col]
    if (!entry) continue
    if (entry.action.kind !== 'transparent') {
      return { entry, fromLayer: l, transparent: false }
    }
  }
  return { entry: top, fromLayer: viewLayer, transparent: true }
}
