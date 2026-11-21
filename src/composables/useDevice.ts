import { ref } from 'vue'
import type { DeviceStatus, LayerState, Snapshot, UnlockProgress } from '../lib/types'
import { onEvent, getStatus, getSnapshot, getLayerState, resetLayerState, unlockStart } from '../lib/api'

const status = ref<DeviceStatus>({ state: 'searching', deviceName: null, hidPath: null, unlocked: false, padletFirmware: false, message: null })
const snapshot = ref<Snapshot | null>(null)
const layerState = ref<LayerState>({ active: 0, layerMask: 1, defaultLayer: 0, source: 'simulated' })
const pressed = ref<Set<string>>(new Set())
const unlockProgress = ref<UnlockProgress>({ unlocked: false, inProgress: false, counter: 0, keys: [] })
const lastPressed = ref<string | null>(null)

let initPromise: Promise<void> | null = null

function applyKeys(keys: [number, number][]): void {
  const next = new Set<string>()
  for (const [r, c] of keys) next.add(`${r},${c}`)
  if (next.size > 0) {
    for (const key of next) {
      if (!pressed.value.has(key)) lastPressed.value = key
    }
  }
  pressed.value = next
}

export function useDevice() {
  function init(): Promise<void> {
    if (initPromise) return initPromise
    initPromise = (async () => {
      const [st, snap, ls] = await Promise.all([getStatus(), getSnapshot(), getLayerState()])
      status.value = st
      snapshot.value = snap
      layerState.value = ls
      await Promise.all([
        onEvent('device://status', (payload) => {
          status.value = payload
        }),
        onEvent('device://snapshot', (payload) => {
          snapshot.value = payload
        }),
        onEvent('device://keys', (payload) => {
          applyKeys(payload.keys)
        }),
        onEvent('device://layer', (payload) => {
          layerState.value = payload
        }),
        onEvent('device://unlock', (payload) => {
          unlockProgress.value = payload
          if (payload.unlocked && !status.value.unlocked) {
            status.value = { ...status.value, unlocked: true }
          }
        }),
      ])
    })()
    return initPromise
  }

  async function refresh(): Promise<void> {
    const [st, snap] = await Promise.all([getStatus(), getSnapshot()])
    status.value = st
    snapshot.value = snap
  }

  async function unlock(): Promise<void> {
    if (status.value.unlocked) return
    unlockProgress.value = { unlocked: false, inProgress: true, counter: 50, keys: [[0, 0], [0, 1]] }
    await unlockStart()
  }

  async function resetLayer(): Promise<void> {
    layerState.value = await resetLayerState()
  }

  return { status, snapshot, layerState, pressed, unlockProgress, lastPressed, init, refresh, unlock, resetLayer }
}
