import { ref } from 'vue'
import type { Profile } from '../lib/types'
import { getProfile, saveProfile, onEvent } from '../lib/api'

const profile = ref<Profile | null>(null)

let initPromise: Promise<void> | null = null
let loadedUid: string | null = null

export function useProfile() {
  function init(): Promise<void> {
    if (initPromise) return initPromise
    initPromise = (async () => {
      profile.value = await getProfile()
      loadedUid = profile.value?.deviceUid ?? null
      await Promise.all([
        onEvent('profile://changed', (payload) => {
          profile.value = payload
          loadedUid = payload.deviceUid
        }),
        onEvent('device://snapshot', (snap) => {
          if (loadedUid !== null && snap.uid !== loadedUid) void load()
        }),
      ])
    })()
    return initPromise
  }

  async function load(): Promise<void> {
    profile.value = await getProfile()
    loadedUid = profile.value?.deviceUid ?? null
  }

  async function save(patch: Partial<Profile>): Promise<void> {
    const current: Profile =
      profile.value ?? { version: 1, deviceUid: null, layers: [], keys: {}, macroNames: {} }
    const merged: Profile = { ...current, ...patch, version: 1 }
    profile.value = await saveProfile(merged)
  }

  return { profile, init, load, save }
}
