<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { EditorContent, useEditor } from "@tiptap/vue-3";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Maximize2, X } from "@lucide/vue";
import { api, deriveTitle, onNoteChanged } from "../lib/api";
import { debounced, editorExtensions, plainText } from "../lib/editor";
import BlockHandle from "./BlockHandle.vue";
import EditorBubble from "./EditorBubble.vue";

/**
 * A sticky is the same editor as the main window, just in a small
 * frameless window that floats above other apps.
 */
const props = defineProps<{ noteId: string }>();
const label = getCurrentWindow().label;
document.documentElement.classList.add("is-sticky");

const title = ref("");
const updatedAt = ref<number | null>(null);
const bubble = ref<InstanceType<typeof EditorBubble>>();

const editor = useEditor({
  extensions: editorExtensions("", { blockEditor: true }),
  editorProps: {
    attributes: { class: "block-doc", spellcheck: "false" },
    handleKeyDown: (view, e) => {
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
  if (!ed) return;
  const plain = plainText(ed);
  title.value = deriveTitle(plain);
  const s = await api.updateNote(props.noteId, title.value, ed.getHTML(), plain);
  if (s) updatedAt.value = s.updatedAt;
}, 350);

const editedLabel = computed(() => {
  if (!updatedAt.value) return "";
  const d = new Date(updatedAt.value);
  const today = d.toDateString() === new Date().toDateString();
  return today
    ? d.toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })
    : d.toLocaleDateString("en-US", { day: "numeric", month: "short" });
});

async function load() {
  const note = await api.getNote(props.noteId);
  if (!note) {
    await getCurrentWindow().destroy();
    return;
  }
  title.value = note.title;
  updatedAt.value = note.updatedAt;
  editor.value?.commands.setContent(note.content || "", { emitUpdate: false });
}

async function closeSticky() {
  await save.flush();
  // Closes this window; an empty sticky is deleted by the backend.
  await api.setSticky(props.noteId, false);
}

async function openInMain() {
  await save.flush();
  await api.showMain(props.noteId);
}

function focusEnd() {
  const ed = editor.value;
  if (!ed) return;
  const last = ed.state.doc.lastChild;
  if (last && last.type.name === "paragraph" && last.content.size === 0) ed.commands.focus("end");
  else ed.chain().insertContentAt(ed.state.doc.content.size, { type: "paragraph" }).focus("end").run();
}

let unlisten: (() => void) | undefined;
onMounted(async () => {
  await load();
  editor.value?.commands.focus("end");
  unlisten = await onNoteChanged(async (e) => {
    if (e.id !== props.noteId || e.origin === label) return;
    const note = await api.getNote(props.noteId);
    if (!note) return;
    title.value = note.title;
    updatedAt.value = note.updatedAt;
    // Don't clobber what the user is typing here.
    if (!editor.value?.isFocused && !save.pending && note.content !== editor.value?.getHTML()) {
      editor.value?.commands.setContent(note.content || "", { emitUpdate: false });
    }
  });
});

onBeforeUnmount(() => {
  save.flush();
  unlisten?.();
  editor.value?.destroy();
});
</script>

<template>
  <div
    class="group flex h-full flex-col overflow-hidden rounded-xl bg-white ring-1 ring-black/10 ring-inset dark:bg-neutral-900 dark:ring-white/10"
  >
    <!-- Title bar: drag to move -->
    <header data-tauri-drag-region class="flex h-9 shrink-0 items-center gap-1 pr-1.5 pl-7">
      <span data-tauri-drag-region class="min-w-0 flex-1 truncate text-[12px] text-neutral-400">
        {{ title || "Untitled" }}
        <span v-if="editedLabel" class="opacity-70"> · {{ editedLabel }}</span>
      </span>
      <button class="sticky-btn" title="Open in MaNotes" @click="openInMain"><Maximize2 :size="13" /></button>
      <button class="sticky-btn" title="Close sticky" @click="closeSticky"><X :size="15" /></button>
    </header>

    <div class="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div class="note-editor compact w-full pr-4 pl-7 pt-2">
        <EditorContent :editor="editor" />
        <template v-if="editor">
          <BlockHandle :editor="editor" compact />
          <EditorBubble ref="bubble" :editor="editor" />
        </template>
      </div>
      <div class="min-h-16 flex-1 cursor-text" @click="focusEnd" />
    </div>
  </div>
</template>

<style scoped>
@reference "../style.css";
.sticky-btn {
  @apply grid size-6 place-items-center rounded-md text-neutral-400 opacity-60 transition group-hover:opacity-100 hover:bg-black/5 hover:text-neutral-700 dark:hover:bg-white/10 dark:hover:text-neutral-200;
}
</style>
