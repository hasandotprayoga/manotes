<script setup lang="ts">
import { computed, ref } from "vue";
import { Lock, Pin, Search, SquarePen, StickyNote, X } from "@lucide/vue";
import { formatDate, type NoteSummary } from "../lib/api";
import { stickyDot } from "../lib/sticky";
import { firstPane } from "../lib/layout";

const props = defineProps<{ notes: NoteSummary[]; selectedId: string | null; heading: string; loading: boolean }>();
const query = defineModel<string>("query", { required: true });
const emit = defineEmits<{ select: [id: string]; create: [] }>();

const searchInput = ref<HTMLInputElement>();
defineExpose({ focusSearch: () => searchInput.value?.focus() });

const pinned = computed(() => props.notes.filter((n) => n.pinned));
const others = computed(() => props.notes.filter((n) => !n.pinned));
const groups = computed(() =>
  [
    { key: "pinned", label: "Disematkan", items: pinned.value },
    { key: "others", label: pinned.value.length ? "Catatan" : "", items: others.value },
  ].filter((g) => g.items.length),
);
</script>

<template>
  <section class="flex h-full w-80 shrink-0 flex-col border-r border-black/5 dark:border-white/5">
    <header
      data-tauri-drag-region
      class="flex h-12 shrink-0 items-center gap-2 pr-4 transition-[padding] duration-200"
      :class="firstPane === 'list' ? 'pl-[84px]' : 'pl-4'"
    >
      <h1 data-tauri-drag-region class="flex-1 truncate text-[15px] font-semibold">{{ heading }}</h1>
      <span data-tauri-drag-region class="text-xs text-neutral-400 tabular-nums">{{ notes.length }}</span>
      <button
        class="grid size-7 place-items-center rounded-md text-neutral-500 hover:bg-black/5 hover:text-neutral-900 dark:hover:bg-white/10 dark:hover:text-white"
        title="Catatan baru (⌘N)"
        @click="emit('create')"
      >
        <SquarePen :size="16" />
      </button>
    </header>

    <div class="px-3 pb-2">
      <label
        class="flex h-8 items-center gap-2 rounded-lg bg-black/[0.05] px-2.5 text-neutral-500 focus-within:ring-2 focus-within:ring-amber-400/60 dark:bg-white/[0.07]"
      >
        <Search :size="14" class="shrink-0" />
        <input
          ref="searchInput"
          v-model="query"
          placeholder="Cari catatan (⌘F)"
          class="min-w-0 flex-1 bg-transparent text-[13px] text-neutral-900 outline-none select-text placeholder:text-neutral-400 dark:text-neutral-100"
          @keydown.esc="query = ''"
        />
        <button v-if="query" class="shrink-0 hover:text-neutral-800 dark:hover:text-neutral-200" @click="query = ''">
          <X :size="13" />
        </button>
      </label>
    </div>

    <div class="min-h-0 flex-1 overflow-y-auto px-2 pb-3">
      <template v-for="g in groups" :key="g.key">
        <div v-if="g.label" class="flex items-center gap-1 px-2.5 pt-3 pb-1 text-[11px] font-semibold tracking-wide text-neutral-400 uppercase">
          <Pin v-if="g.key === 'pinned'" :size="11" />{{ g.label }}
        </div>
        <button
          v-for="n in g.items"
          :key="n.id"
          class="mb-0.5 block w-full cursor-default rounded-lg px-3 py-2.5 text-left"
          :class="
            n.id === selectedId
              ? 'bg-amber-400/25 dark:bg-amber-400/20'
              : 'hover:bg-black/[0.04] dark:hover:bg-white/[0.05]'
          "
          @click="emit('select', n.id)"
        >
          <div class="flex items-center gap-1.5">
            <Lock v-if="n.locked" :size="12" class="shrink-0 text-amber-500" />
            <span class="flex-1 truncate font-semibold" :class="!n.title && 'text-neutral-400'">
              {{ n.title || (n.locked ? "Catatan terkunci" : "Catatan baru") }}
            </span>
            <span v-if="n.sticky" class="size-2 shrink-0 rounded-full" :class="stickyDot[n.stickyColor]" title="Terbuka sebagai sticky" />
          </div>
          <div class="mt-0.5 flex gap-2 text-[12px]">
            <span class="shrink-0 text-neutral-500 tabular-nums dark:text-neutral-400">{{ formatDate(n.updatedAt) }}</span>
            <span class="truncate text-neutral-400 dark:text-neutral-500">{{ n.locked && !n.title ? "Privat" : n.snippet || "Tidak ada teks tambahan" }}</span>
          </div>
        </button>
      </template>

      <div v-if="!notes.length && !loading" class="flex flex-col items-center gap-2 px-6 pt-16 text-center text-neutral-400">
        <StickyNote v-if="!query" :size="28" class="opacity-50" />
        <Search v-else :size="28" class="opacity-50" />
        <p class="text-[13px]">
          {{ query ? `Tidak ada catatan yang cocok dengan “${query}”.` : "Belum ada catatan di sini." }}
        </p>
        <button v-if="!query" class="mt-1 text-[13px] font-medium text-amber-600 hover:underline dark:text-amber-400" @click="emit('create')">
          Buat catatan
        </button>
      </div>
    </div>
  </section>
</template>
