import { ref } from 'vue'
import type { Settings } from '../lib/types'
import { getSettings, saveSettings, onEvent } from '../lib/api'

const DEFAULTS: Settings = {
  keyTextScale: 1,
  hudTextScale: 1,
  hudKeySize: 54,
  keyPressAnimation: true,
  keySounds: false,
  keySoundVolume: 35,
  hudShowMode: 'always',
  hudApps: [],
}

const settings = ref<Settings>({ ...DEFAULTS })

let initPromise: Promise<void> | null = null
let saveTimer: ReturnType<typeof setTimeout> | null = null

export function useSettings() {
  function init(): Promise<void> {
    if (initPromise) return initPromise
    initPromise = (async () => {
      settings.value = { ...DEFAULTS, ...(await getSettings()) }
      await onEvent('settings://changed', (payload) => {
        settings.value = { ...DEFAULTS, ...payload }
      })
    })()
    return initPromise
  }

  function update(patch: Partial<Settings>): void {
    settings.value = { ...settings.value, ...patch }
    if (saveTimer) clearTimeout(saveTimer)
    saveTimer = setTimeout(() => {
      saveTimer = null
      void saveSettings(settings.value).then((saved) => {
        settings.value = saved
      })
    }, 150)
  }

  return { settings, init, update }
}
