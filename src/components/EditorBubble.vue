<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import type { Editor } from "@tiptap/vue-3";
import type { Editor as CoreEditor } from "@tiptap/core";
import type { EditorState } from "@tiptap/pm/state";
import { BubbleMenu } from "@tiptap/vue-3/menus";
import { NodeSelection } from "@tiptap/pm/state";
import { Check, ChevronDown, Code, Highlighter, Italic, Link, Strikethrough, Underline, X } from "@lucide/vue";
import { BLOCKS } from "../lib/blocks";

const props = defineProps<{ editor: Editor }>();

const turnIntoOpen = ref(false);
const linkOpen = ref(false);
const linkValue = ref("");
const linkInput = ref<HTMLInputElement>();

const shouldShow = ({ editor, state }: { editor: CoreEditor; state: EditorState }) => {
  const { selection } = state;
  if (selection.empty || selection instanceof NodeSelection) return false;
  // Keep it open while typing a link or choosing a block type (focus is in the menu).
  if (linkOpen.value || turnIntoOpen.value) return true;
  if (editor.isActive("codeBlock")) return false;
  return editor.isEditable && editor.view.hasFocus();
};

const chain = () => props.editor.chain().focus();
const active = (name: string) => props.editor.isActive(name);

const convertible = BLOCKS.filter((b) => b.convertible);
const currentBlock = computed(
  () => [...convertible].reverse().find((b) => b.isActive?.(props.editor))?.label ?? "Text",
);

function turnInto(id: string) {
  const block = convertible.find((b) => b.id === id);
  if (block) block.run(chain()).run();
  turnIntoOpen.value = false;
}

async function openLink() {
  turnIntoOpen.value = false;
  linkValue.value = props.editor.getAttributes("link").href ?? "";
  linkOpen.value = true;
  await nextTick();
  linkInput.value?.select();
}

function applyLink() {
  const url = linkValue.value.trim();
  if (!url) chain().extendMarkRange("link").unsetLink().run();
  else {
    const href = /^[a-z]+:/i.test(url) ? url : `https://${url}`;
    chain().extendMarkRange("link").setLink({ href }).run();
  }
  linkOpen.value = false;
}

function removeLink() {
  chain().extendMarkRange("link").unsetLink().run();
  linkOpen.value = false;
}

defineExpose({ openLink });

function onHide() {
  turnIntoOpen.value = false;
  linkOpen.value = false;
}
</script>

<template>
  <BubbleMenu
    :editor="editor"
    :should-show="shouldShow"
    :options="{ placement: 'top', offset: 8, onHide }"
    class="z-40"
  >
    <div
      class="relative flex items-center gap-0.5 rounded-lg border border-black/10 bg-white p-1 shadow-lg shadow-black/10 dark:border-white/10 dark:bg-neutral-800 dark:shadow-black/40"
    >
      <!-- Link editor replaces the buttons while open -->
      <template v-if="linkOpen">
        <Link :size="14" class="ml-1.5 shrink-0 text-neutral-400" />
        <input
          ref="linkInput"
          v-model="linkValue"
          placeholder="Paste or type a link…"
          class="w-60 bg-transparent px-1.5 py-1 text-[13px] outline-none select-text"
          @keydown.enter.prevent="applyLink"
          @keydown.esc.prevent="linkOpen = false"
        />
        <button class="bb" title="Save" @click="applyLink"><Check :size="15" /></button>
        <button class="bb" title="Remove link" @click="removeLink"><X :size="15" /></button>
      </template>

      <template v-else>
        <button class="bb w-auto! gap-1 px-2 text-[13px]" @click="turnIntoOpen = !turnIntoOpen">
          {{ currentBlock }}
          <ChevronDown :size="13" class="opacity-60" />
        </button>
        <span class="sep" />
        <button class="bb" :class="active('bold') && 'bb-on'" title="Bold (⌘B)" @click="chain().toggleBold().run()">
          <span class="text-[14px] font-bold">B</span>
        </button>
        <button class="bb" :class="active('italic') && 'bb-on'" title="Italic (⌘I)" @click="chain().toggleItalic().run()"><Italic :size="15" /></button>
        <button class="bb" :class="active('underline') && 'bb-on'" title="Underline (⌘U)" @click="chain().toggleUnderline().run()"><Underline :size="15" /></button>
        <button class="bb" :class="active('strike') && 'bb-on'" title="Strikethrough (⌘⇧S)" @click="chain().toggleStrike().run()"><Strikethrough :size="15" /></button>
        <button class="bb" :class="active('code') && 'bb-on'" title="Code (⌘E)" @click="chain().toggleCode().run()"><Code :size="15" /></button>
        <button class="bb" :class="active('highlight') && 'bb-on'" title="Highlight (⌘⇧H)" @click="chain().toggleHighlight().run()"><Highlighter :size="15" /></button>
        <span class="sep" />
        <button class="bb" :class="active('link') && 'bb-on'" title="Link (⌘K)" @click="openLink"><Link :size="15" /></button>
      </template>

      <!-- Turn into -->
      <div
        v-if="turnIntoOpen && !linkOpen"
        class="absolute top-full left-0 mt-1.5 w-52 rounded-lg border border-black/10 bg-white p-1 shadow-xl shadow-black/10 dark:border-white/10 dark:bg-neutral-800"
      >
        <div class="px-2 pt-1 pb-1 text-[11px] font-medium text-neutral-400">Turn into</div>
        <button
          v-for="b in convertible"
          :key="b.id"
          class="flex w-full cursor-default items-center gap-2 rounded-md px-2 py-1.5 text-left text-[13px] hover:bg-black/5 dark:hover:bg-white/10"
          @click="turnInto(b.id)"
        >
          <component :is="b.icon" :size="15" class="text-neutral-500" />
          <span class="flex-1">{{ b.label }}</span>
          <Check v-if="b.label === currentBlock" :size="14" class="text-neutral-500" />
        </button>
      </div>
    </div>
  </BubbleMenu>
</template>

<style scoped>
@reference "../style.css";
.bb {
  @apply inline-flex h-7 w-7 shrink-0 cursor-default items-center justify-center rounded-md text-neutral-600 hover:bg-black/5 dark:text-neutral-300 dark:hover:bg-white/10;
}
.bb-on {
  @apply text-sky-600 dark:text-sky-400;
}
.sep {
  @apply mx-0.5 h-5 w-px shrink-0 bg-black/10 dark:bg-white/10;
}
</style>
