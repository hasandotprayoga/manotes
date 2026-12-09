<script setup lang="ts">
import { nextTick, ref, watch } from "vue";
import type { BlockType } from "../lib/blocks";

const props = defineProps<{ items: BlockType[]; command: (item: BlockType) => void }>();

const active = ref(0);
const listEl = ref<HTMLElement>();

watch(
  () => props.items,
  () => (active.value = 0),
);

watch(active, async (i) => {
  await nextTick();
  listEl.value?.querySelector<HTMLElement>(`[data-index="${i}"]`)?.scrollIntoView({ block: "nearest" });
});

function select(i: number) {
  const item = props.items[i];
  if (item) props.command(item);
}

/** Called by the suggestion plugin; return true when the key is handled. */
function onKeyDown(e: KeyboardEvent): boolean {
  if (!props.items.length) return false;
  if (e.key === "ArrowDown") {
    active.value = (active.value + 1) % props.items.length;
    return true;
  }
  if (e.key === "ArrowUp") {
    active.value = (active.value - 1 + props.items.length) % props.items.length;
    return true;
  }
  if (e.key === "Enter" || e.key === "Tab") {
    select(active.value);
    return true;
  }
  return false;
}

defineExpose({ onKeyDown });
</script>

<template>
  <div
    ref="listEl"
    class="z-50 max-h-80 w-72 overflow-y-auto rounded-xl border border-black/10 bg-white p-1.5 shadow-xl shadow-black/10 select-none dark:border-white/10 dark:bg-neutral-800 dark:shadow-black/40"
  >
    <template v-if="items.length">
      <div class="px-2 pt-1 pb-1.5 text-[11px] font-medium text-neutral-400">Blok dasar</div>
      <button
        v-for="(item, i) in items"
        :key="item.id"
        :data-index="i"
        class="flex w-full cursor-default items-center gap-3 rounded-lg px-2 py-1.5 text-left"
        :class="i === active ? 'bg-black/[0.06] dark:bg-white/10' : ''"
        @mouseenter="active = i"
        @mousedown.prevent="select(i)"
      >
        <span class="grid size-10 shrink-0 place-items-center rounded-lg border border-black/10 bg-white text-neutral-600 dark:border-white/10 dark:bg-neutral-900 dark:text-neutral-300">
          <component :is="item.icon" :size="18" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block text-[13.5px] font-medium text-neutral-800 dark:text-neutral-100">{{ item.label }}</span>
          <span class="block truncate text-[12px] text-neutral-400">{{ item.hint }}</span>
        </span>
        <span v-if="item.shortcut" class="shrink-0 font-mono text-[11px] text-neutral-400">{{ item.shortcut }}</span>
      </button>
    </template>
    <p v-else class="px-2 py-2 text-[13px] text-neutral-400">Tidak ada blok yang cocok</p>
  </div>
</template>
