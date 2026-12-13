<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { ChevronDown, MousePointer2, Sparkles } from '@lucide/vue'
import type { Action, KeyGroup, LayerOp, Mod } from '../lib/types'
import { useDevice } from '../composables/useDevice'
import { useProfile } from '../composables/useProfile'
import { useDraft } from '../composables/useDraft'
import { detectOs, friendlyKeyName, isMediaKey, isMouseKey, mediaIconName } from '../lib/labels'
import { catalog, loadCatalog } from '../lib/keycodes'
import { resolveIcon } from '../lib/icons'
import KeyPicker from './KeyPicker.vue'
import ShortcutRecorder from './ShortcutRecorder.vue'
import IconPicker from './IconPicker.vue'
import TextPanel from './TextPanel.vue'
import MacroPanel from './MacroPanel.vue'
import TapDancePanel from './TapDancePanel.vue'

const props = defineProps<{ layer: number; row: number; col: number }>()

const { snapshot } = useDevice()
const { profile } = useProfile()
const draft = useDraft()
const os = detectOs()

void loadCatalog()

const id = computed(() => `${props.layer}:${props.row},${props.col}`)
const effective = computed(() => draft.effectiveEntry(props.layer, props.row, props.col))
const layerName = computed(() => profile.value?.layers[props.layer]?.name ?? `Layer ${props.layer}`)

type ChipId =
  | 'key' | 'shortcut' | 'media' | 'layer' | 'mouse'
  | 'text' | 'macro' | 'tapdance' | 'transparent' | 'none'

const CHIPS: { id: ChipId; label: string }[] = [
  { id: 'key', label: 'Key' },
  { id: 'shortcut', label: 'Shortcut' },
  { id: 'media', label: 'Media' },
  { id: 'layer', label: 'Layer' },
  { id: 'mouse', label: 'Mouse' },
  { id: 'text', label: 'Text' },
  { id: 'macro', label: 'Macro' },
  { id: 'tapdance', label: 'Tap-dance' },
  { id: 'transparent', label: 'Transparent' },
  { id: 'none', label: 'None' },
]

const chip = ref<ChipId>('key')

function deriveChip(effectiveValue: ReturnType<typeof draft.effectiveEntry>): ChipId {
  const action = effectiveValue?.entry?.action
  if (!action) return 'none'
  if (action.kind === 'key') {
    return isMediaKey(action.code) ? 'media' : isMouseKey(action.code) ? 'mouse' : 'key'
  }
  if (action.kind === 'shortcut' || action.kind === 'modTap' || action.kind === 'oneShotMod') return 'shortcut'
  if (action.kind === 'layer' || action.kind === 'layerTap' || action.kind === 'layerMod') return 'layer'
  if (action.kind === 'macro') return 'macro'
  if (action.kind === 'tapDance') return 'tapdance'
  if (action.kind === 'transparent') return 'transparent'
  return 'none'
}

watch(id, () => {
  chip.value = deriveChip(effective.value)
}, { immediate: true })

function setAction(action: Action): void {
  draft.setKey(props.layer, props.row, props.col, action)
}

const EDITOR_GROUPS: KeyGroup[] = ['letter', 'number', 'function', 'navigation', 'editing', 'symbol', 'modifier', 'numpad', 'international', 'special', 'system']

const sMods = ref<Mod[]>([])
const sRight = ref(false)
const sCode = ref<string | null>(null)

watch(chip, (c) => {
  if (c !== 'shortcut') return
  const action = effective.value?.entry?.action
  if (action && (action.kind === 'shortcut' || action.kind === 'modTap')) {
    sMods.value = [...action.mods.mods]
    sRight.value = action.mods.right
    sCode.value = action.code
  } else if (action && action.kind === 'oneShotMod') {
    sMods.value = [...action.mods.mods]
    sRight.value = action.mods.right
    sCode.value = null
  } else {
    sMods.value = []
    sRight.value = false
    sCode.value = null
  }
})

function toggleMod(m: Mod): void {
  sMods.value = sMods.value.includes(m)
    ? sMods.value.filter((x) => x !== m)
    : [...sMods.value, m]
  commitShortcut()
}

function onRecord(mods: Mod[], code: string): void {
  sMods.value = mods
  sCode.value = code
  commitShortcut()
}

function onCancelRecord(): void {
  sMods.value = []
}

function commitShortcut(): void {
  if (!sCode.value) return
  if (sMods.value.length > 0) {
    setAction({ kind: 'shortcut', mods: { mods: [...sMods.value], right: sRight.value }, code: sCode.value })
  } else {
    setAction({ kind: 'key', code: sCode.value })
  }
}

const MOD_BUTTONS: { mod: Mod; glyph: string; label: string }[] = [
  { mod: 'ctrl', glyph: '⌃', label: 'Ctrl' },
  { mod: 'alt', glyph: '⌥', label: 'Alt' },
  { mod: 'shift', glyph: '⇧', label: 'Shift' },
  { mod: 'gui', glyph: '⌘', label: os === 'mac' ? 'Cmd' : 'Super' },
]

const layerOp = ref<'MO' | 'TG' | 'TO' | 'OSL' | 'TT' | 'DF' | 'LT'>('MO')
const targetLayer = ref(0)
const ltCode = ref('KC_SPACE')
const layerTouched = ref(false)

watch(chip, (c) => {
  if (c !== 'layer') return
  const action = effective.value?.entry?.action
  if (action && action.kind === 'layer') {
    layerOp.value = action.op
    targetLayer.value = action.layer
  } else if (action && action.kind === 'layerTap') {
    layerOp.value = 'LT'
    targetLayer.value = action.layer
    ltCode.value = action.code
  } else if (action && action.kind === 'layerMod') {
    layerOp.value = 'MO'
    targetLayer.value = action.layer
  } else {
    layerOp.value = 'MO'
    targetLayer.value = props.layer === 0 ? 1 : 0
  }
  layerTouched.value = false
})

function selectOp(op: 'MO' | 'TG' | 'TO' | 'OSL' | 'TT' | 'DF' | 'LT'): void {
  layerOp.value = op
  layerTouched.value = true
  commitLayer()
}

function pickTargetLayer(layer: number): void {
  targetLayer.value = layer
  layerTouched.value = true
  commitLayer()
}

function pickLtCode(code: string): void {
  ltCode.value = code
  layerTouched.value = true
  commitLayer()
}

function commitLayer(): void {
  if (!layerTouched.value) return
  if (layerOp.value === 'LT') {
    setAction({ kind: 'layerTap', layer: targetLayer.value, code: ltCode.value })
    return
  }
  const op: LayerOp = layerOp.value
  setAction({ kind: 'layer', op, layer: targetLayer.value })
}

const BEHAVIORS: { op: 'MO' | 'TG' | 'TO' | 'OSL' | 'TT' | 'DF' | 'LT'; title: string; sub: string }[] = [
  { op: 'MO', title: 'Hold for layer (MO)', sub: 'momentary' },
  { op: 'TG', title: 'Toggle (TG)', sub: 'flip on/off' },
  { op: 'TO', title: 'Go to (TO)', sub: 'switch base' },
  { op: 'OSL', title: 'One-shot (OSL)', sub: 'next key only' },
  { op: 'TT', title: 'Tap-toggle (TT)', sub: 'tap count toggles' },
  { op: 'DF', title: 'Set default (DF)', sub: 'startup layer' },
  { op: 'LT', title: 'Tap key / hold layer (LT)', sub: 'dual role' },
]

const mediaChips = computed(() => catalog.value.filter((i) => i.group === 'media'))
const mouseChips = computed(() => catalog.value.filter((i) => i.group === 'mouse'))

const metaLabel = ref('')
const metaIcon = ref<string | null>(null)
const showIcons = ref(false)

watch(id, () => {
  const m = draft.meta.get(id.value) ?? profile.value?.keys[id.value] ?? null
  metaLabel.value = m?.label ?? ''
  metaIcon.value = m?.icon ?? null
  showIcons.value = false
}, { immediate: true })

function commitMeta(): void {
  draft.setMeta(props.layer, props.row, props.col, metaLabel.value || null, metaIcon.value)
}

function pickIcon(icon: string | null): void {
  metaIcon.value = icon
  commitMeta()
}

const rawLine = computed(() => {
  if (draft.keyActions.has(id.value)) {
    const err = draft.encodeError(id.value)
    if (err) return { text: `encode failed: ${err}`, error: true }
    const entry = draft.encoded(id.value)
    if (!entry) return { text: 'encoding…', error: false }
    return { text: `${entry.qmk} · 0x${entry.raw.toString(16).toUpperCase().padStart(4, '0')}`, error: false }
  }
  const entry = effective.value?.entry
  if (!entry) return { text: '', error: false }
  return { text: `${entry.qmk} · 0x${entry.raw.toString(16).toUpperCase().padStart(4, '0')}`, error: false }
})
</script>

<template>
  <aside class="insp">
    <h4>Key {{ row }},{{ col }} · <span class="dim">{{ layerName }}</span></h4>

    <div class="chips" role="radiogroup" aria-label="Action type">
      <button
        v-for="c in CHIPS"
        :key="c.id"
        type="button"
        role="radio"
        class="chip-btn"
        :class="chip === c.id ? 'on' : ''"
        :aria-checked="chip === c.id"
        @click="chip = c.id"
      >
        {{ c.label }}
      </button>
    </div>

    <div v-if="chip === 'key'" class="panel on">
      <KeyPicker :groups="EDITOR_GROUPS" :model-value="null" @select="setAction({ kind: 'key', code: $event })" />
      <div class="pnote">One key, including standalone modifiers</div>
    </div>

    <div v-else-if="chip === 'shortcut'" class="panel on">
      <ShortcutRecorder @record="onRecord" @cancel="onCancelRecord" />
      <div class="pnote">Shown as ⌘ on macOS, Super on Linux</div>
      <div class="modrow">
        <button
          v-for="b in MOD_BUTTONS"
          :key="b.mod"
          type="button"
          class="modbtn"
          :class="sMods.includes(b.mod) ? 'on' : ''"
          :aria-pressed="sMods.includes(b.mod)"
          :aria-label="b.label"
          @click="toggleMod(b.mod)"
        >
          {{ os === 'mac' ? b.glyph : b.label.slice(0, 2) }}
        </button>
        <button
          type="button"
          class="side-toggle"
          @click="sRight = !sRight; commitShortcut()"
        >
          {{ sRight ? 'Right' : 'Left' }}
        </button>
      </div>
      <KeyPicker compact :model-value="sCode" @select="sCode = $event; commitShortcut()" />
      <div v-if="sMods.length === 0 && sCode" class="pnote">No modifiers → saved as a plain key</div>
    </div>

    <div v-else-if="chip === 'media'" class="panel on">
      <div class="mediagrid">
        <button
          v-for="m in mediaChips"
          :key="m.qmk"
          type="button"
          class="mchip"
          @click="setAction({ kind: 'key', code: m.qmk })"
        >
          <component :is="resolveIcon(mediaIconName(m.qmk))" aria-hidden="true" />
          <span>{{ friendlyKeyName(m.qmk, os) }}</span>
        </button>
      </div>
    </div>

    <div v-else-if="chip === 'layer'" class="panel on">
      <div class="cards2">
        <button
          v-for="b in BEHAVIORS"
          :key="b.op"
          type="button"
          class="lcard"
          :class="layerOp === b.op ? 'sel' : ''"
          :aria-pressed="layerOp === b.op"
          @click="selectOp(b.op)"
        >
          <b>{{ b.title }}</b>
          {{ b.sub }}
        </button>
      </div>
      <label class="sel-row">
        <span class="sel-label">Target layer</span>
        <select :value="targetLayer" aria-label="Target layer" @change="pickTargetLayer(Number(($event.target as HTMLSelectElement).value))">
          <option
            v-for="l in (profile?.layers ?? []).slice(0, snapshot?.layerCount ?? 0)"
            :key="profile?.layers.indexOf(l)"
            :value="profile?.layers.indexOf(l)"
          >
            L{{ profile?.layers.indexOf(l) }} · {{ l.name }}
          </option>
        </select>
      </label>
      <div v-if="layerOp === 'LT'" class="lt-pick">
        <div class="pnote">Tap key</div>
        <KeyPicker compact :groups="['letter', 'number', 'function', 'navigation', 'editing', 'symbol', 'media']" :model-value="ltCode" @select="pickLtCode" />
      </div>
    </div>

    <div v-else-if="chip === 'mouse'" class="panel on">
      <div class="mediagrid">
        <button
          v-for="m in mouseChips"
          :key="m.qmk"
          type="button"
          class="mchip"
          @click="setAction({ kind: 'key', code: m.qmk })"
        >
          <MousePointer2 aria-hidden="true" />
          <span>{{ friendlyKeyName(m.qmk, os) }}</span>
        </button>
      </div>
    </div>

    <div v-else-if="chip === 'text'" class="panel on">
      <TextPanel :layer="layer" :row="row" :col="col" />
    </div>

    <div v-else-if="chip === 'macro'" class="panel on">
      <MacroPanel :layer="layer" :row="row" :col="col" />
    </div>

    <div v-else-if="chip === 'tapdance'" class="panel on">
      <TapDancePanel :layer="layer" :row="row" :col="col" />
    </div>

    <div v-else-if="chip === 'transparent'" class="panel on">
      <button type="button" class="btn big" @click="setAction({ kind: 'transparent' })">Transparent</button>
      <div class="pnote">KC_TRNS — the key falls through to the next active layer.</div>
    </div>

    <div v-else class="panel on">
      <button type="button" class="btn big" @click="setAction({ kind: 'none' })">None</button>
      <div class="pnote">KC_NO — the key does nothing. The pad will ignore it.</div>
    </div>

    <div class="insp-foot">
      <div class="row">
        <input
          v-model="metaLabel"
          type="text"
          class="ksearch"
          placeholder="Display label"
          aria-label="Display label"
          @input="commitMeta"
        >
        <div class="iconwrap">
          <button
            type="button"
            class="iconbtn"
            aria-label="Pick icon"
            @click="showIcons = !showIcons"
          >
            <Sparkles aria-hidden="true" />
            <ChevronDown aria-hidden="true" class="caret" />
          </button>
          <IconPicker
            v-if="showIcons"
            :model-value="metaIcon"
            @select="pickIcon"
            @close="showIcons = false"
          />
        </div>
      </div>
      <div class="rawcode" :class="rawLine.error ? 'raw-error' : ''">{{ rawLine.text }}</div>
    </div>
  </aside>
</template>

<style scoped>
.insp {
  flex: 1;
  min-height: 0;
  padding: 14px;
  display: flex;
  flex-direction: column;
  gap: 12px;
}

.insp h4 {
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text);
}

.insp h4 .dim {
  color: var(--faint);
  font-weight: 500;
}

.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 5px;
}

.chip-btn {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  font-size: 11px;
  padding: 3px 10px;
  border-radius: 999px;
}

.chip-btn.on {
  background: var(--surface-3);
  color: var(--text);
  border-color: var(--accent);
}

.panel {
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}

.panel > .kpicker {
  flex: 1;
}

.modrow {
  display: flex;
  align-items: center;
  gap: 6px;
}

.modbtn {
  min-width: 30px;
  height: 26px;
  display: grid;
  place-items: center;
  border: 1px solid var(--border);
  background: var(--surface);
  border-radius: 6px;
  color: var(--muted);
  font-size: 12px;
  padding: 0 6px;
}

.modbtn.on {
  color: var(--text);
  border-color: var(--accent);
  background: var(--surface-3);
}

.side-toggle {
  font-size: 10px;
  color: var(--faint);
  border: 1px solid var(--border);
  border-radius: 4px;
  padding: 2px 6px;
  margin-left: 6px;
}

.cards2 {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 7px;
}

.lcard {
  border: 1px solid var(--border);
  background: var(--surface);
  border-radius: var(--r1);
  padding: 8px 10px;
  font-size: 12px;
  color: var(--muted);
  text-align: left;
}

.lcard b {
  display: block;
  color: var(--text);
  font-weight: 600;
  font-size: 12px;
}

.lcard.sel {
  border-color: var(--accent);
}

.sel-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.sel-label {
  font-size: 11px;
  color: var(--faint);
}

select {
  background: var(--surface);
  border: 1px solid var(--border);
  color: var(--text);
  font: inherit;
  font-size: 12px;
  padding: 5px 8px;
  border-radius: var(--r1);
}

.lt-pick {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.mediagrid {
  display: grid;
  grid-template-columns: 1fr 1fr 1fr;
  gap: 6px;
}

.mchip {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  font-size: 11px;
  padding: 8px 4px;
  border-radius: var(--r1);
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 4px;
}

.mchip svg {
  width: 14px;
  height: 14px;
}

.mchip:hover {
  color: var(--text);
  border-color: var(--accent);
}

.stub {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  padding: 26px 12px;
  color: var(--muted);
  text-align: center;
}

.stub svg {
  width: 20px;
  height: 20px;
  color: var(--faint);
}

.stub b {
  color: var(--text);
  font-size: 13px;
}

.stub p {
  font-size: 12px;
  color: var(--faint);
}

.btn.big {
  align-self: flex-start;
}

.insp-foot {
  border-top: 1px solid var(--border);
  padding-top: 11px;
  display: flex;
  flex-direction: column;
  gap: 8px;
}

.insp-foot .row {
  display: flex;
  gap: 8px;
}

.iconwrap {
  position: relative;
  flex: none;
}

.iconbtn {
  border: 1px solid var(--border);
  background: var(--surface);
  color: var(--muted);
  border-radius: var(--r1);
  height: 32px;
  padding: 0 8px;
  display: flex;
  align-items: center;
  gap: 2px;
}

.iconbtn:hover {
  color: var(--text);
}

.iconbtn svg {
  width: 13px;
  height: 13px;
}

.iconbtn .caret {
  width: 10px;
  height: 10px;
}

.rawcode {
  font-family: var(--mono);
  font-size: 10.5px;
  color: var(--faint);
}

.raw-error {
  color: var(--l9);
}
</style>
