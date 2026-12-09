<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { NotebookPen } from "@lucide/vue";
import Sidebar from "./Sidebar.vue";
import NoteList from "./NoteList.vue";
import NoteEditor from "./NoteEditor.vue";
import PaneToggles from "./PaneToggles.vue";
import VaultDialog from "./VaultDialog.vue";
import { vaultDialog } from "../lib/vault";
import { firstPane, showList, showSidebar, toggleList, toggleSidebar } from "../lib/layout";
import { setTheme } from "../lib/theme";
import { api, onFoldersChanged, onMenuAction, onNoteChanged, onOpenNote, onVaultChanged, type Folder, type NoteSummary, type Scope } from "../lib/api";

const folders = ref<Folder[]>([]);
const notes = ref<NoteSummary[]>([]);
const totalCount = ref(0);
const scope = ref<Scope>("all");
const query = ref("");
const selectedId = ref<string | null>(null);
const loading = ref(true);
const list = ref<InstanceType<typeof NoteList>>();
const sidebar = ref<InstanceType<typeof Sidebar>>();
const editor = ref<InstanceType<typeof NoteEditor>>();

const heading = computed(() => {
  if (scope.value === "all") return "All Notes";
  if (scope.value === "stickies") return "Sticky Notes";
  return folders.value.find((f) => f.id === scope.value)?.name ?? "Folder";
});

async function loadFolders() {
  folders.value = await api.listFolders();
}

let loadSeq = 0;
async function loadNotes() {
  const seq = ++loadSeq;
  const [rows, all] = await Promise.all([api.listNotes(scope.value, query.value.trim()), api.listNotes("all")]);
  if (seq !== loadSeq) return; // a newer search finished first
  notes.value = keepActiveInPlace(rows);
  totalCount.value = all.length;
  loading.value = false;
  if (!selectedId.value || !rows.some((n) => n.id === selectedId.value)) {
    // Keep the open note while typing a search; otherwise pick the first one.
    if (!query.value || !selectedId.value) selectedId.value = rows[0]?.id ?? null;
  }
}

let searchTimer: ReturnType<typeof setTimeout> | undefined;
watch(query, () => {
  clearTimeout(searchTimer);
  searchTimer = setTimeout(loadNotes, 120);
});
watch(scope, () => {
  selectedId.value = null;
  loadNotes();
});

/**
 * The list is sorted by last edit, but the note you're editing stays where it
 * was until you move to another note (so it doesn't jump while typing).
 * Pinning or unpinning still moves it, since that's the point.
 */
function keepActiveInPlace(rows: NoteSummary[]): NoteSummary[] {
  const id = selectedId.value;
  const prevIndex = notes.value.findIndex((n) => n.id === id);
  const index = rows.findIndex((n) => n.id === id);
  if (prevIndex < 0 || index < 0 || notes.value[prevIndex].pinned !== rows[index].pinned) return rows;
  const out = rows.slice();
  const [active] = out.splice(index, 1);
  out.splice(Math.min(prevIndex, out.length), 0, active);
  return out;
}

function onSaved(s: NoteSummary) {
  const i = notes.value.findIndex((n) => n.id === s.id);
  if (i >= 0) notes.value[i] = s; // update title/preview in place, no reordering
}

// Leaving a note lets the list settle into its real order.
watch(selectedId, (id, prev) => {
  if (prev && id !== prev) loadNotes();
});

async function createNote() {
  const folderId = scope.value !== "all" && scope.value !== "stickies" ? scope.value : null;
  if (scope.value === "stickies") scope.value = "all";
  query.value = "";
  const note = await api.createNote(folderId);
  await loadNotes();
  selectedId.value = note.id;
}

async function onDeleted(id: string) {
  const i = notes.value.findIndex((n) => n.id === id);
  notes.value = notes.value.filter((n) => n.id !== id);
  selectedId.value = notes.value[Math.min(i, notes.value.length - 1)]?.id ?? null;
  await loadNotes();
}

async function openNote(id: string) {
  query.value = "";
  if (scope.value !== "all") scope.value = "all";
  await loadNotes();
  selectedId.value = id;
}

/** Keyboard shortcuts live in the native app menu, which sends these here. */
function onMenu(action: string) {
  switch (action) {
    case "new-note":
      return createNote();
    case "new-folder":
      showSidebar.value = true;
      return requestAnimationFrame(() => sidebar.value?.newFolder());
    case "find":
      showList.value = true; // search lives in the list
      return requestAnimationFrame(() => list.value?.focusSearch());
    case "toggle-sidebar":
      return toggleSidebar();
    case "toggle-list":
      return toggleList();
    case "theme-system":
      return setTheme("system");
    case "theme-light":
      return setTheme("light");
    case "theme-dark":
      return setTheme("dark");
    case "note-pin":
      return editor.value?.togglePin();
    case "note-lock":
      return editor.value?.togglePrivate();
    case "note-sticky":
      return editor.value?.toggleSticky();
    case "note-delete":
      return editor.value?.remove();
  }
}

const unlisteners: (() => void)[] = [];
onMounted(async () => {
  await api.purgeEmptyNotes().catch(() => 0); // leftovers from earlier sessions
  await Promise.all([loadFolders(), loadNotes()]);
  unlisteners.push(
    // Local SQLite is fast, so any change anywhere just refreshes the list.
    await onNoteChanged(() => loadNotes()),
    await onFoldersChanged(loadFolders),
    await onVaultChanged(() => loadNotes()),
    await onOpenNote(openNote),
    await onMenuAction(onMenu),
  );
});

onBeforeUnmount(() => {
  unlisteners.forEach((u) => u());
});
</script>

<template>
  <div class="flex h-full overflow-hidden">
    <div class="pane" :style="{ width: showSidebar ? '14rem' : '0px' }" :inert="!showSidebar">
      <Sidebar ref="sidebar" :folders="folders" :scope="scope" :total-count="totalCount" @select="scope = $event" @new-sticky="api.newSticky()" />
    </div>
    <div class="pane" :style="{ width: showList ? '20rem' : '0px' }" :inert="!showList">
      <NoteList
        ref="list"
        v-model:query="query"
        :notes="notes"
        :selected-id="selectedId"
        :heading="heading"
        :loading="loading"
        @select="selectedId = $event"
        @create="createNote"
      />
    </div>
    <NoteEditor v-if="selectedId" ref="editor" :note-id="selectedId" :folders="folders" @saved="onSaved" @deleted="onDeleted" />
    <div v-else class="flex min-w-0 flex-1 flex-col">
      <header
        data-tauri-drag-region
        class="flex h-12 shrink-0 items-center pr-3 transition-[padding] duration-200"
        :class="firstPane === 'editor' ? 'pl-[84px]' : 'pl-3'"
      >
        <PaneToggles />
      </header>
      <div data-tauri-drag-region class="flex flex-1 flex-col items-center justify-center gap-3 pb-12 text-neutral-400">
        <NotebookPen :size="36" class="opacity-40" />
        <p>Select a note, or create one with ⌘N.</p>
      </div>
    </div>
    <VaultDialog v-if="vaultDialog" :key="vaultDialog.mode" />
  </div>
</template>

<style scoped>
.pane {
  flex-shrink: 0;
  overflow: hidden;
  transition: width 220ms cubic-bezier(0.2, 0.8, 0.2, 1);
}
</style>
