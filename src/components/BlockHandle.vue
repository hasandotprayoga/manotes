<script setup lang="ts">
import type { Editor } from "@tiptap/vue-3";
import type { Node as PMNode } from "@tiptap/pm/model";
import { NodeSelection } from "@tiptap/pm/state";
import { DragHandle } from "@tiptap/extension-drag-handle-vue-3";
import { GripVertical, Plus } from "@lucide/vue";

/** `compact` (stickies) shows only the grip, so the text can sit closer to the edge. */
const props = defineProps<{ editor: Editor; compact?: boolean }>();

// The block the handle is currently next to.
let current: { node: PMNode | null; pos: number } = { node: null, pos: -1 };
const onNodeChange = ({ node, pos }: { node: PMNode | null; pos: number }) => {
  current = { node, pos };
};

/** "+" adds an empty line below the block and opens the "/" menu, like a block editor. */
function addBelow(e: MouseEvent) {
  const { node, pos } = current;
  if (!node || pos < 0) return;
  const ed = props.editor;
  // Option-click adds above instead.
  const above = e.altKey;

  if (node.type.name === "paragraph" && node.content.size === 0) {
    ed.chain().focus(pos + 1).insertContent("/").run();
    return;
  }
  const at = above ? pos : pos + node.nodeSize;
  ed.chain()
    .insertContentAt(at, { type: "paragraph", content: [{ type: "text", text: "/" }] })
    .focus(at + 2)
    .run();
}

/** Clicking the grip selects the whole block (then Delete, ⌘C, etc. work on it). */
function selectBlock() {
  const { pos } = current;
  if (pos < 0) return;
  const { view } = props.editor;
  view.dispatch(view.state.tr.setSelection(NodeSelection.create(view.state.doc, pos)));
  view.focus();
}
</script>

<template>
  <DragHandle :editor="editor" :on-node-change="onNodeChange" class="block-handle">
    <div class="flex items-center" :class="compact ? 'pr-0.5' : 'pr-1.5'">
      <button v-if="!compact" class="handle-btn" title="Klik: tambah blok di bawah · ⌥-klik: di atas" @mousedown.prevent @click="addBelow">
        <Plus :size="16" />
      </button>
      <div class="handle-btn cursor-grab active:cursor-grabbing" title="Seret untuk memindah · klik untuk memilih blok" @click="selectBlock">
        <GripVertical :size="16" />
      </div>
    </div>
  </DragHandle>
</template>

<style scoped>
@reference "../style.css";
.handle-btn {
  @apply grid h-6 w-5 place-items-center rounded text-neutral-300 transition-colors hover:bg-black/5 hover:text-neutral-500 dark:text-neutral-600 dark:hover:bg-white/10 dark:hover:text-neutral-400;
}
</style>
