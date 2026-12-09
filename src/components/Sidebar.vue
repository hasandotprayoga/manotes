<script setup lang="ts">
import { nextTick, ref } from "vue";
import { Check, FingerprintPattern, Folder, FolderPlus, KeyRound, Lock, LockOpen, Monitor, Moon, Notebook, StickyNote, Sun, Trash, X } from "@lucide/vue";
import { refreshVault, requestSetPin, requestVault, vault } from "../lib/vault";
import { api, type Folder as FolderT, type Scope } from "../lib/api";
import { cycleTheme, themeMode } from "../lib/theme";

defineProps<{ folders: FolderT[]; scope: Scope; totalCount: number }>();
const emit = defineEmits<{ select: [scope: Scope]; newSticky: [] }>();

const adding = ref(false);
const newName = ref("");
const addInput = ref<HTMLInputElement>();
const renamingId = ref<string | null>(null);
const renameValue = ref("");
const confirmDeleteId = ref<string | null>(null);
let confirmTimer: ReturnType<typeof setTimeout> | undefined;

async function startAdd() {
  adding.value = true;
  newName.value = "";
  await nextTick();
  addInput.value?.focus();
}

async function commitAdd() {
  // Enter removes the input, which also fires blur; only commit once.
  if (!adding.value) return;
  const name = newName.value.trim();
  adding.value = false;
  if (!name) return;
  const id = await api.createFolder(name);
  emit("select", id);
}

function startRename(f: FolderT) {
  renamingId.value = f.id;
  renameValue.value = f.name;
  nextTick(() => (document.getElementById(`rename-${f.id}`) as HTMLInputElement | null)?.select());
}

async function commitRename() {
  const id = renamingId.value;
  renamingId.value = null;
  if (id && renameValue.value.trim()) await api.renameFolder(id, renameValue.value);
}

async function askDelete(f: FolderT, current: Scope) {
  if (confirmDeleteId.value !== f.id) {
    confirmDeleteId.value = f.id;
    clearTimeout(confirmTimer);
    confirmTimer = setTimeout(() => (confirmDeleteId.value = null), 3000);
    return;
  }
  confirmDeleteId.value = null;
  await api.deleteFolder(f.id);
  if (current === f.id) emit("select", "all");
}

const privacyOpen = ref(false);
async function lockNow() {
  privacyOpen.value = false;
  await api.lockVault();
}
async function openVault() {
  privacyOpen.value = false;
  await requestVault();
}
async function changePin() {
  privacyOpen.value = false;
  await requestSetPin();
}
async function removePin() {
  privacyOpen.value = false;
  if (!(await requestVault())) return;
  await api.setVaultPin(null);
  await refreshVault();
}

defineExpose({
  newFolder: async () => {
    await startAdd();
  },
});

const themeLabel = { system: "System", light: "Light", dark: "Dark" } as const;
</script>

<template>
  <aside class="flex h-full w-56 shrink-0 flex-col border-r border-black/5 bg-neutral-100/90 dark:border-white/5 dark:bg-neutral-950">
    <div data-tauri-drag-region class="h-12 shrink-0" />

    <nav class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-2.5 pb-3">
      <button class="side-item" :class="scope === 'all' && 'side-active'" @click="emit('select', 'all')">
        <Notebook :size="15" class="text-amber-500" />
        <span class="flex-1 truncate">All Notes</span>
        <span class="count">{{ totalCount }}</span>
      </button>
      <button class="side-item" :class="scope === 'stickies' && 'side-active'" @click="emit('select', 'stickies')">
        <StickyNote :size="15" class="text-amber-500" />
        <span class="flex-1 truncate">Sticky Notes</span>
      </button>

      <div class="mt-4 mb-1 flex items-center justify-between pr-1 pl-2.5">
        <span class="text-[11px] font-semibold tracking-wide text-neutral-400 uppercase">Folders</span>
        <button class="icon-btn" title="New folder" @click="startAdd"><FolderPlus :size="14" /></button>
      </div>

      <div
        v-for="f in folders"
        :key="f.id"
        class="side-item group"
        :class="scope === f.id && 'side-active'"
        @click="renamingId !== f.id && emit('select', f.id)"
        @dblclick="startRename(f)"
      >
        <Folder :size="15" class="shrink-0 text-amber-500" />
        <input
          v-if="renamingId === f.id"
          :id="`rename-${f.id}`"
          v-model="renameValue"
          class="side-input"
          @keydown.enter="commitRename"
          @keydown.esc="renamingId = null"
          @blur="commitRename"
          @click.stop
        />
        <template v-else>
          <span class="flex-1 truncate">{{ f.name }}</span>
          <button
            class="hidden size-5 place-items-center rounded group-hover:grid"
            :class="confirmDeleteId === f.id ? 'grid! bg-red-500 text-white' : 'text-neutral-400 hover:text-red-500'"
            :title="confirmDeleteId === f.id ? 'Click again to delete (notes are kept)' : 'Delete folder'"
            @click.stop="askDelete(f, scope)"
          >
            <Check v-if="confirmDeleteId === f.id" :size="12" />
            <Trash v-else :size="12" />
          </button>
          <span class="count group-hover:hidden">{{ f.noteCount }}</span>
        </template>
      </div>

      <div v-if="adding" class="side-item side-active">
        <Folder :size="15" class="shrink-0 text-amber-500" />
        <input
          ref="addInput"
          v-model="newName"
          placeholder="Folder name"
          class="side-input"
          @keydown.enter="commitAdd"
          @keydown.esc="adding = false"
          @blur="commitAdd"
        />
        <button class="icon-btn" @mousedown.prevent="adding = false"><X :size="12" /></button>
      </div>

      <p v-if="!folders.length && !adding" class="px-2.5 py-1 text-xs text-neutral-400">
        No folders yet. Click + to add one.
      </p>
    </nav>

    <div class="flex shrink-0 items-center gap-1 border-t border-black/5 px-2.5 py-2 dark:border-white/5">
      <button class="side-item flex-1" title="New sticky note (⇧⌘N)" @click="emit('newSticky')">
        <StickyNote :size="15" />
        <span>New sticky</span>
      </button>
      <div v-if="vault.exists" class="relative">
        <button
          class="icon-btn size-8!"
          :class="vault.unlocked && 'text-amber-600! dark:text-amber-400!'"
          :title="vault.unlocked ? 'Private notes unlocked' : 'Private notes locked'"
          @click="privacyOpen = !privacyOpen"
        >
          <LockOpen v-if="vault.unlocked" :size="15" />
          <Lock v-else :size="15" />
        </button>
        <div v-if="privacyOpen" class="fixed inset-0 z-40" @click="privacyOpen = false" />
        <div
          v-if="privacyOpen"
          class="absolute bottom-full left-0 z-50 mb-2 w-60 rounded-xl border border-black/10 bg-white p-1.5 shadow-xl dark:border-white/10 dark:bg-neutral-800"
        >
          <p class="px-2.5 pt-1.5 pb-2 text-[12px] text-neutral-500">
            Private notes {{ vault.unlocked ? "unlocked · auto-locks after 5 minutes of inactivity" : "locked" }}
          </p>
          <button v-if="vault.unlocked" class="menu-item" @click="lockNow"><Lock :size="15" /> Lock now</button>
          <button v-else class="menu-item" @click="openVault"><LockOpen :size="15" /> Unlock private notes</button>
          <div class="my-1 h-px bg-black/5 dark:bg-white/10" />
          <button class="menu-item" @click="changePin"><KeyRound :size="15" /> {{ vault.hasPin ? "Change PIN" : "Add PIN" }}</button>
          <button v-if="vault.hasPin" class="menu-item" @click="removePin">
            <FingerprintPattern :size="15" /> Remove PIN ({{ vault.biometricsAvailable ? "Touch ID only" : "Mac password only" }})
          </button>
        </div>
      </div>
      <button class="icon-btn size-8!" :title="`Theme: ${themeLabel[themeMode]}`" @click="cycleTheme">
        <Monitor v-if="themeMode === 'system'" :size="15" />
        <Sun v-else-if="themeMode === 'light'" :size="15" />
        <Moon v-else :size="15" />
      </button>
    </div>
  </aside>
</template>

<style scoped>
@reference "../style.css";
.side-item {
  @apply flex h-8 w-full cursor-default items-center gap-2 rounded-md px-2.5 text-left text-[13px] text-neutral-700 hover:bg-black/5 dark:text-neutral-300 dark:hover:bg-white/5;
}
.side-active {
  @apply bg-black/[0.08] font-medium text-neutral-900 dark:bg-white/10 dark:text-white;
}
.count {
  @apply text-xs text-neutral-400 tabular-nums;
}
.side-input {
  @apply min-w-0 flex-1 rounded bg-white px-1.5 py-0.5 text-[13px] outline-none ring-1 ring-amber-400 select-text dark:bg-neutral-800;
}
.menu-item {
  @apply flex h-8 w-full cursor-default items-center gap-2.5 rounded-md px-2.5 text-left text-[13px] hover:bg-black/5 dark:hover:bg-white/10;
}
.icon-btn {
  @apply grid size-6 place-items-center rounded-md text-neutral-500 hover:bg-black/5 hover:text-neutral-800 dark:hover:bg-white/10 dark:hover:text-neutral-200;
}
</style>
