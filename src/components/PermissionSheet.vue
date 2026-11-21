<script setup lang="ts">
import { ref } from 'vue'
import { useDevice } from '../composables/useDevice'

const { refresh } = useDevice()

const UDEV_RULE =
  'KERNEL=="hidraw*", SUBSYSTEM=="hidraw", ATTRS{serial}=="*vial:f64c2b3c*", MODE="0660", TAG+="uaccess"'
const INSTALL_CMD = `echo '${UDEV_RULE}' | sudo tee /etc/udev/rules.d/59-vial.rules`
const RELOAD_CMD = 'sudo udevadm control --reload-rules && sudo udevadm trigger'

const copied = ref<string | null>(null)

let copiedTimer: ReturnType<typeof setTimeout> | null = null

async function copy(text: string, tag: string): Promise<void> {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = tag
    if (copiedTimer) clearTimeout(copiedTimer)
    copiedTimer = setTimeout(() => {
      copied.value = null
    }, 1500)
  } catch {
    copied.value = null
  }
}
</script>

<template>
  <div class="sheet" role="alert">
    <h3>⚠ Padlet can see kowgary16 but can't open it</h3>
    <p>
      On Linux, raw HID devices (<span class="mono">/dev/hidraw*</span>) belong to
      <span class="mono">root:root</span> with mode <span class="mono">0600</span>. A udev rule grants your
      desktop session access via <span class="mono">uaccess</span> — no group changes, no chmod. You install
      this rule yourself.
    </p>
    <pre class="code">{{ UDEV_RULE }}</pre>
    <div class="filerow">→ /etc/udev/rules.d/59-vial.rules</div>
    <div class="btnrow">
      <button type="button" class="btn" @click="copy(UDEV_RULE, 'rule')">
        {{ copied === 'rule' ? 'Copied ✓' : 'Copy rule' }}
      </button>
      <button type="button" class="btn" @click="copy(INSTALL_CMD, 'install')">
        {{ copied === 'install' ? 'Copied ✓' : 'Copy install command' }}
      </button>
      <button type="button" class="btn" @click="copy(RELOAD_CMD, 'reload')">
        {{ copied === 'reload' ? 'Copied ✓' : 'Copy reload command' }}
      </button>
      <button type="button" class="btn primary" @click="refresh()">Retry</button>
    </div>
    <pre class="code">{{ INSTALL_CMD }}</pre>
    <pre class="code">{{ RELOAD_CMD }}</pre>
    <div class="mnote">
      Install the rule yourself, run the reload command, then hit Retry. macOS needs no setup: the raw HID
      (vendor <span class="mono">0xFF60</span>) interface needs no Input Monitoring permission.
    </div>
  </div>
</template>
