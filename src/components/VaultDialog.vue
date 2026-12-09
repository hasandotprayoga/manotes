<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { Check, FingerprintPattern, KeyRound, LockKeyhole, ShieldCheck } from "@lucide/vue";
import { api } from "../lib/api";
import { closeVaultDialog, refreshVault, unlockWithSystem, vault, vaultDialog } from "../lib/vault";

const mode = computed(() => vaultDialog.value?.mode ?? "unlock");
const systemName = computed(() => (vault.biometricsAvailable ? "Touch ID" : "your Mac password"));

// setup: "touch" = Touch ID only, "pin" = Touch ID + PIN
const method = ref<"touch" | "pin">("touch");
const pin = ref("");
const confirm = ref("");
const busy = ref(false);
const error = ref("");
const pinInput = ref<HTMLInputElement>();

const needsNewPin = computed(() => mode.value === "set-pin" || (mode.value === "setup" && method.value === "pin"));
const newPinProblem = computed(() => {
  if (!needsNewPin.value) return "";
  if (pin.value.length < 4) return "PIN must be 4–6 digits";
  if (confirm.value.length && confirm.value !== pin.value) return "PINs don’t match";
  if (confirm.value !== pin.value) return "Repeat the PIN";
  return "";
});

const digitsOnly = (v: string) => v.replace(/\D/g, "").slice(0, 6);
function onPin(e: Event, target: "pin" | "confirm") {
  const el = e.target as HTMLInputElement;
  el.value = digitsOnly(el.value);
  if (target === "pin") pin.value = el.value;
  else confirm.value = el.value;
}

async function run(fn: () => Promise<void>) {
  if (busy.value) return;
  busy.value = true;
  error.value = "";
  try {
    await fn();
    await refreshVault();
    closeVaultDialog(true);
  } catch (e) {
    error.value = String(e);
    pin.value = confirm.value = "";
    await nextTick();
    pinInput.value?.focus();
  } finally {
    busy.value = false;
  }
}

function submit() {
  if (mode.value === "setup") {
    if (newPinProblem.value) return;
    run(() => api.setupVault(method.value === "pin" ? pin.value : null));
  } else if (mode.value === "set-pin") {
    if (newPinProblem.value) return;
    run(() => api.setVaultPin(pin.value));
  } else if (pin.value.length >= 4) {
    run(() => api.unlockVaultPin(pin.value));
  }
}

async function systemUnlock() {
  error.value = "";
  const r = await unlockWithSystem();
  if (r.ok) {
    await refreshVault();
    closeVaultDialog(true);
  } else if (r.error) error.value = r.error;
}

onMounted(async () => {
  await nextTick();
  pinInput.value?.focus();
  // Show the Touch ID prompt right away when unlocking.
  if (mode.value === "unlock") systemUnlock();
});
</script>

<template>
  <div class="fixed inset-0 z-50 grid place-items-center bg-black/25 backdrop-blur-[2px] dark:bg-black/50" @mousedown.self="closeVaultDialog(false)">
    <form
      class="w-[380px] rounded-2xl border border-black/10 bg-white p-6 shadow-2xl dark:border-white/10 dark:bg-neutral-800"
      @submit.prevent="submit"
      @keydown.esc="closeVaultDialog(false)"
    >
      <div class="mb-4 grid size-12 place-items-center rounded-xl bg-amber-400/20 text-amber-600 dark:text-amber-400">
        <ShieldCheck v-if="mode === 'setup'" :size="24" />
        <KeyRound v-else-if="mode === 'set-pin'" :size="24" />
        <LockKeyhole v-else :size="24" />
      </div>

      <!-- First time -->
      <template v-if="mode === 'setup'">
        <h2 class="text-[17px] font-semibold">Turn on private notes</h2>
        <p class="mt-1 text-[13px] leading-relaxed text-neutral-500">
          Private notes are encrypted. The key is kept safely in this Mac’s Keychain and only unlocked with {{ systemName }}.
        </p>

        <div class="mt-5 space-y-2">
          <button type="button" class="choice" :class="method === 'touch' && 'choice-on'" @click="method = 'touch'">
            <FingerprintPattern :size="18" class="shrink-0" />
            <span class="flex-1">
              <span class="block font-medium">{{ vault.biometricsAvailable ? "Touch ID only" : "Mac password only" }}</span>
              <span class="block text-[12px] text-neutral-500">Simplest</span>
            </span>
            <Check v-if="method === 'touch'" :size="16" class="text-amber-500" />
          </button>
          <button
            type="button"
            class="choice"
            :class="method === 'pin' && 'choice-on'"
            @click="method = 'pin'; nextTick(() => pinInput?.focus())"
          >
            <KeyRound :size="18" class="shrink-0" />
            <span class="flex-1">
              <span class="block font-medium">{{ vault.biometricsAvailable ? "Touch ID + PIN" : "Mac password + PIN" }}</span>
              <span class="block text-[12px] text-neutral-500">A 4–6 digit PIN as another quick way in</span>
            </span>
            <Check v-if="method === 'pin'" :size="16" class="text-amber-500" />
          </button>
        </div>
      </template>

      <!-- Change PIN -->
      <template v-else-if="mode === 'set-pin'">
        <h2 class="text-[17px] font-semibold">{{ vault.hasPin ? "Change PIN" : "Set a PIN" }}</h2>
        <p class="mt-1 text-[13px] text-neutral-500">A 4–6 digit PIN to unlock private notes.</p>
      </template>

      <!-- Unlock -->
      <template v-else>
        <h2 class="text-[17px] font-semibold">Unlock private notes</h2>
        <p class="mt-1 text-[13px] text-neutral-500">
          Use {{ systemName }}{{ vault.hasPin ? " or your PIN" : "" }}.
        </p>
        <button
          type="button"
          class="mt-5 flex h-11 w-full items-center justify-center gap-2 rounded-lg bg-black/[0.05] text-[14px] font-medium hover:bg-black/[0.08] dark:bg-white/[0.07] dark:hover:bg-white/[0.12]"
          @click="systemUnlock"
        >
          <FingerprintPattern :size="18" class="text-amber-500" />
          Unlock with {{ systemName }}
        </button>
      </template>

      <!-- PIN fields -->
      <div v-if="needsNewPin || (mode === 'unlock' && vault.hasPin)" class="mt-4 space-y-2.5">
        <div v-if="mode === 'unlock'" class="flex items-center gap-3 text-[11px] text-neutral-400">
          <span class="h-px flex-1 bg-black/10 dark:bg-white/10" />or PIN<span class="h-px flex-1 bg-black/10 dark:bg-white/10" />
        </div>
        <input
          ref="pinInput"
          :value="pin"
          type="password"
          inputmode="numeric"
          autocomplete="off"
          maxlength="6"
          :placeholder="mode === 'unlock' ? 'PIN' : 'New PIN'"
          class="pin-field"
          @input="onPin($event, 'pin')"
        />
        <input
          v-if="needsNewPin"
          :value="confirm"
          type="password"
          inputmode="numeric"
          autocomplete="off"
          maxlength="6"
          placeholder="Repeat PIN"
          class="pin-field"
          @input="onPin($event, 'confirm')"
        />
        <p v-if="needsNewPin && pin && newPinProblem" class="text-center text-[12px] text-neutral-500">{{ newPinProblem }}</p>
      </div>

      <p v-if="error" class="mt-3 rounded-lg bg-red-500/10 px-3 py-2 text-[12.5px] text-red-600 dark:text-red-400">{{ error }}</p>

      <div class="mt-6 flex items-center justify-end gap-2">
        <button type="button" class="btn-secondary" @click="closeVaultDialog(false)">Cancel</button>
        <button
          v-if="mode !== 'unlock' || vault.hasPin"
          type="submit"
          class="btn-primary"
          :disabled="busy || (mode === 'unlock' ? pin.length < 4 : !!newPinProblem)"
        >
          {{ busy ? "Working…" : mode === "setup" ? "Turn on" : mode === "set-pin" ? "Save PIN" : "Unlock" }}
        </button>
      </div>
    </form>
  </div>
</template>

<style scoped>
@reference "../style.css";
.choice {
  @apply flex w-full cursor-default items-center gap-3 rounded-xl border border-black/10 px-3.5 py-2.5 text-left text-[13.5px] hover:bg-black/[0.03] dark:border-white/10 dark:hover:bg-white/[0.04];
}
.choice-on {
  @apply border-amber-400 bg-amber-400/10 hover:bg-amber-400/10 dark:border-amber-400/70;
}
.pin-field {
  @apply h-11 w-full rounded-lg bg-black/[0.05] text-center text-[20px] tracking-[0.5em] outline-none select-text placeholder:text-[14px] placeholder:tracking-normal placeholder:text-neutral-400 focus:ring-2 focus:ring-amber-400/60 dark:bg-white/[0.07];
}
.btn-primary {
  @apply h-9 rounded-lg bg-amber-500 px-4 text-[13px] font-medium text-white hover:bg-amber-600 disabled:opacity-40;
}
.btn-secondary {
  @apply inline-flex h-9 items-center gap-1.5 rounded-lg px-3 text-[13px] text-neutral-600 hover:bg-black/5 dark:text-neutral-300 dark:hover:bg-white/10;
}
</style>
