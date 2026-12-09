<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { EditorContent, useEditor } from "@tiptap/vue-3";
import { Check, FingerprintPattern, Folder as FolderIcon, Lock, LockKeyhole, LockOpen, Pin, PinOff, StickyNote, Trash } from "@lucide/vue";
import { api, deriveTitle, onNoteChanged, onVaultChanged, type Folder, type Note, type NoteSummary } from "../lib/api";
import { requestVault, vault } from "../lib/vault";
import { debounced, editorExtensions, plainText } from "../lib/editor";
import { firstPane } from "../lib/layout";
import PaneToggles from "./PaneToggles.vue";
import BlockHandle from "./BlockHandle.vue";
import EditorBubble from "./EditorBubble.vue";

const props = defineProps<{ noteId: string; folders: Folder[] }>();
const emit = defineEmits<{ saved: [summary: NoteSummary]; deleted: [id: string] }>();

const note = ref<Note | null>(null);
// The id the editor content currently belongs to; saves always target this.
let editingId: string | null = null;

const bubble = ref<InstanceType<typeof EditorBubble>>();

const editor = useEditor({
  extensions: editorExtensions("", { blockEditor: true }),
  editorProps: {
    attributes: { class: "block-doc", spellcheck: "false" },
    handleKeyDown: (view, e) => {
      // ⌘K on a selection opens the link editor.
      if (e.metaKey && e.key.toLowerCase() === "k" && !view.state.selection.empty) {
        e.preventDefault();
        bubble.value?.openLink();
        return true;
      }
      return false;
    },
  },
  onUpdate: () => save.schedule(),
});

const save = debounced(async () => {
  const ed = editor.value;
  const id = editingId;
  if (!ed || !id) return;
  const plain = plainText(ed);
  try {
    const summary = await api.updateNote(id, deriveTitle(plain), ed.getHTML(), plain);
    if (summary) emit("saved", summary);
  } catch (e) {
    console.warn("save failed", e); // e.g. the vault auto-locked mid-edit
  }
}, 400);

/** A private note whose content is hidden because the vault is locked. */
const sealed = computed(() => !!note.value?.locked && !vault.unlocked);

async function unlock() {
  if (await requestVault()) await load(props.noteId);
}

const busyPrivate = ref(false);
async function togglePrivate() {
  if (!note.value || busyPrivate.value) return;
  const makePrivate = !note.value.locked;
  if (!(await requestVault())) return;
  busyPrivate.value = true;
  try {
    await save.flush();
    await api.setNotePrivate(note.value.id, makePrivate);
    note.value.locked = makePrivate;
    if (makePrivate) note.value.sticky = false;
  } finally {
    busyPrivate.value = false;
  }
}

async function load(id: string) {
  const n = await api.getNote(id);
  if (id !== props.noteId) return; // user already moved on
  note.value = n;
  editingId = n?.id ?? null;
  editor.value?.commands.setContent(n?.content || "", { emitUpdate: false });
  editor.value?.setEditable(!(n?.locked && !vault.unlocked));
  if (n && !n.content && !n.locked) editor.value?.commands.focus("start");
}

/** Save what's pending, then drop the note if it was left empty. */
async function leave(id: string | null) {
  await save.flush();
  if (id) await api.discardIfEmpty(id).catch(() => false);
}

watch(
  () => props.noteId,
  async (id, prev) => {
    const leaving = editingId ?? prev;
    await leave(leaving !== id ? leaving : null);
    await load(id);
  },
);

watch(editor, (ed) => ed && note.value && ed.commands.setContent(note.value.content || "", { emitUpdate: false }));

async function togglePin() {
  if (!note.value) return;
  note.value.pinned = !note.value.pinned;
  await api.setPinned(note.value.id, note.value.pinned);
}

async function toggleSticky() {
  if (!note.value) return;
  await save.flush();
  note.value.sticky = !note.value.sticky;
  await api.setSticky(note.value.id, note.value.sticky);
}

async function changeFolder(e: Event) {
  if (!note.value) return;
  const value = (e.target as HTMLSelectElement).value || null;
  note.value.folderId = value;
  await api.moveNote(note.value.id, value);
}

const confirmDelete = ref(false);
let confirmTimer: ReturnType<typeof setTimeout> | undefined;
async function remove() {
  if (!note.value) return;
  if (!confirmDelete.value) {
    confirmDelete.value = true;
    clearTimeout(confirmTimer);
    confirmTimer = setTimeout(() => (confirmDelete.value = false), 3000);
    return;
  }
  confirmDelete.value = false;
  const id = note.value.id;
  editingId = null; // drop any pending save for a note that is going away
  await api.deleteNote(id);
  emit("deleted", id);
}

const folderName = computed(() => props.folders.find((f) => f.id === note.value?.folderId)?.name ?? null);

/** Clicking the empty area below the text continues writing at the end. */
function focusEnd() {
  const ed = editor.value;
  if (!ed) return;
  const last = ed.state.doc.lastChild;
  if (last && last.type.name === "paragraph" && last.content.size === 0) ed.commands.focus("end");
  else ed.chain().insertContentAt(ed.state.doc.content.size, { type: "paragraph" }).focus("end").run();
}

let unlisten: (() => void) | undefined;
let unlistenVault: (() => void) | undefined;
onMounted(async () => {
  await load(props.noteId);
  // Locking must wipe a private note off the screen; unlocking reveals it.
  unlistenVault = await onVaultChanged(async () => {
    if (!note.value?.locked) return;
    editor.value?.commands.setContent("", { emitUpdate: false });
    await load(props.noteId);
  });
  unlisten = await onNoteChanged(async (e) => {
    if (e.origin === "main" || e.id !== editingId || e.deleted) return;
    // Edited elsewhere (e.g. its sticky): refresh flags, and content if we're not typing.
    const fresh = await api.getNote(e.id);
    if (!fresh || fresh.id !== editingId) return;
    if (note.value) {
      note.value.sticky = fresh.sticky;
      note.value.stickyColor = fresh.stickyColor;
      note.value.pinned = fresh.pinned;
      note.value.folderId = fresh.folderId;
    }
    const ed = editor.value;
    if (ed && !ed.isFocused && !save.pending && fresh.content !== ed.getHTML()) {
      ed.commands.setContent(fresh.content || "", { emitUpdate: false });
    }
  });
});

onBeforeUnmount(() => {
  leave(editingId);
  unlisten?.();
  unlistenVault?.();
  editor.value?.destroy();
});

async function deleteFromMenu() {
  // First press shows the "Delete?" confirm button, just like clicking the trash icon.
  await remove();
}

defineExpose({
  togglePin,
  togglePrivate,
  toggleSticky: () => (note.value?.locked ? undefined : toggleSticky()),
  remove: deleteFromMenu,
});

const editedLabel = (ms: number) => {
  const d = new Date(ms);
  const today = d.toDateString() === new Date().toDateString();
  return today
    ? `Edited ${d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })}`
    : `Edited ${d.toLocaleDateString("en-US", { month: "short", day: "numeric", year: "numeric" })}`;
};
</script>

<template>
  <section class="flex min-w-0 flex-1 flex-col">
    <header
      data-tauri-drag-region
      class="flex h-12 shrink-0 items-center gap-1 pr-3 transition-[padding] duration-200"
      :class="firstPane === 'editor' ? 'pl-[84px]' : 'pl-3'"
    >
      <PaneToggles />
      <div data-tauri-drag-region class="ml-2 flex min-w-0 flex-1 items-center gap-1.5 text-[13px] text-neutral-500">
        <template v-if="note">
          <FolderIcon v-if="folderName" :size="13" class="shrink-0 opacity-70" />
          <span v-if="folderName" class="truncate">{{ folderName }}</span>
          <span v-if="folderName" class="opacity-40">/</span>
          <span class="truncate text-neutral-700 dark:text-neutral-300">{{ sealed ? "Locked note" : note.title || "Untitled" }}</span>
        </template>
      </div>

      <template v-if="note">
        <span class="mr-2 hidden shrink-0 text-[12px] text-neutral-400 tabular-nums lg:inline">{{ editedLabel(note.updatedAt) }}</span>
        <select
          :value="note.folderId ?? ''"
          class="mr-1 h-7 max-w-36 cursor-default truncate rounded-md bg-transparent px-1.5 text-[12px] text-neutral-500 outline-none hover:bg-black/5 dark:hover:bg-white/10"
          title="Move to folder"
          @change="changeFolder"
        >
          <option value="">No folder</option>
          <option v-for="f in folders" :key="f.id" :value="f.id">{{ f.name }}</option>
        </select>
        <button class="tb" :class="note.pinned && 'tb-on'" :title="note.pinned ? 'Unpin' : 'Pin'" @click="togglePin">
          <PinOff v-if="note.pinned" :size="15" />
          <Pin v-else :size="15" />
        </button>
        <button
          class="tb"
          :class="note.locked && 'tb-on'"
          :disabled="busyPrivate"
          :title="note.locked ? 'Make this a regular note (remove lock)' : 'Lock & encrypt this note'"
          @click="togglePrivate"
        >
          <Lock v-if="note.locked" :size="15" />
          <LockOpen v-else :size="15" />
        </button>
        <button
          v-if="!note.locked"
          class="tb"
          :class="note.sticky && 'tb-on'"
          :title="note.sticky ? 'Close sticky' : 'Pin to desktop as a sticky'"
          @click="toggleSticky"
        >
          <StickyNote :size="15" />
        </button>
        <button
          class="tb"
          :class="confirmDelete ? 'w-auto! bg-red-500! px-2 text-white!' : 'hover:text-red-500!'"
          :title="confirmDelete ? 'Click again to delete' : 'Delete note'"
          @click="remove"
        >
          <template v-if="confirmDelete"><Check :size="14" /><span class="ml-1 text-[12px] font-medium">Delete?</span></template>
          <Trash v-else :size="15" />
        </button>
      </template>
    </header>

    <!-- Locked private note -->
    <div v-if="sealed" class="flex flex-1 flex-col items-center justify-center gap-3 pb-16 text-center">
      <div class="grid size-16 place-items-center rounded-2xl bg-amber-400/15 text-amber-600 dark:text-amber-400">
        <LockKeyhole :size="30" />
      </div>
      <h2 class="mt-1 text-[17px] font-semibold">This note is locked</h2>
      <p class="max-w-72 text-[13px] text-neutral-500">Its content is encrypted. Unlock with {{ vault.biometricsAvailable ? "Touch ID" : "your Mac password" }}{{ vault.hasPin ? " or your PIN" : "" }}.</p>
      <button class="mt-2 inline-flex h-9 items-center gap-2 rounded-lg bg-amber-500 px-4 text-[13px] font-medium text-white hover:bg-amber-600" @click="unlock">
        <FingerprintPattern :size="16" />
        Unlock note
      </button>
    </div>

    <div v-show="!sealed" class="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div class="note-editor mx-auto w-full max-w-[760px] px-16 pt-14">
        <EditorContent :editor="editor" />
        <template v-if="editor">
          <BlockHandle :editor="editor" />
          <EditorBubble ref="bubble" :editor="editor" />
        </template>
      </div>
      <div class="min-h-40 flex-1 cursor-text" @click="focusEnd" />
    </div>
  </section>
</template>

<style scoped>
@reference "../style.css";
.tb {
  @apply inline-flex size-7 shrink-0 cursor-default items-center justify-center rounded-md text-neutral-500 hover:bg-black/5 hover:text-neutral-900 dark:text-neutral-400 dark:hover:bg-white/10 dark:hover:text-white;
}
.tb-on {
  @apply text-amber-600 dark:text-amber-400;
}
</style>
