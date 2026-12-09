<script setup lang="ts">
import { LayoutList, PanelLeft } from "@lucide/vue";
import { showList, showSidebar, toggleList, toggleSidebar } from "../lib/layout";
</script>

<template>
  <div class="flex shrink-0 items-center gap-0.5">
    <button
      class="pane-btn"
      :class="showSidebar && 'pane-on'"
      :title="showSidebar ? 'Sembunyikan sidebar (⌘\\)' : 'Tampilkan sidebar (⌘\\)'"
      @click="toggleSidebar"
    >
      <PanelLeft :size="16" />
    </button>
    <button
      class="pane-btn"
      :class="showList && 'pane-on'"
      :title="showList ? 'Sembunyikan daftar catatan (⇧⌘\\)' : 'Tampilkan daftar catatan (⇧⌘\\)'"
      @click="toggleList"
    >
      <LayoutList :size="16" />
    </button>
  </div>
</template>

<style scoped>
@reference "../style.css";
.pane-btn {
  @apply grid size-7 cursor-default place-items-center rounded-md text-neutral-400 hover:bg-black/5 hover:text-neutral-900 dark:hover:bg-white/10 dark:hover:text-white;
}
.pane-on {
  @apply text-neutral-600 dark:text-neutral-300;
}
</style>
