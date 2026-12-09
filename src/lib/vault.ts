import { reactive, ref } from "vue";
import { api, onVaultChanged, type VaultStatus } from "./api";

/** Shared, reactive vault state for the main window. */
export const vault = reactive<VaultStatus>({
  exists: false,
  unlocked: false,
  hasPin: false,
  biometricsAvailable: false,
});

export async function refreshVault() {
  Object.assign(vault, await api.vaultStatus());
}

onVaultChanged(() => refreshVault());
refreshVault();

/**
 * One global dialog for first-time setup or unlocking.
 * `requestVault()` resolves true once the vault is open.
 */
export type VaultDialogMode = "setup" | "unlock" | "set-pin";
export const vaultDialog = ref<{ mode: VaultDialogMode; resolve: (ok: boolean) => void } | null>(null);

export async function requestVault(): Promise<boolean> {
  await refreshVault();
  if (vault.unlocked) return true;
  return new Promise((resolve) => {
    vaultDialog.value = { mode: vault.exists ? "unlock" : "setup", resolve };
  });
}

/** Set or change the PIN (opens the vault first if needed). */
export async function requestSetPin(): Promise<boolean> {
  if (!(await requestVault())) return false;
  return new Promise((resolve) => {
    vaultDialog.value = { mode: "set-pin", resolve };
  });
}

export function closeVaultDialog(ok: boolean) {
  vaultDialog.value?.resolve(ok);
  vaultDialog.value = null;
}

/** System prompt: Touch ID, or the Mac login password as fallback. */
export async function unlockWithSystem(): Promise<{ ok: boolean; error?: string }> {
  try {
    return { ok: await api.unlockVaultSystem() };
  } catch (e) {
    return { ok: false, error: String(e) };
  }
}
