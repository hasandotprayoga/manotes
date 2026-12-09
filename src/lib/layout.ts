import { computed, ref, watch } from "vue";

const KEY = "catatan-layout";
const saved = JSON.parse(localStorage.getItem(KEY) || "{}") as { sidebar?: boolean; list?: boolean };

export const showSidebar = ref(saved.sidebar ?? true);
export const showList = ref(saved.list ?? true);

watch([showSidebar, showList], () =>
  localStorage.setItem(KEY, JSON.stringify({ sidebar: showSidebar.value, list: showList.value })),
);

export const toggleSidebar = () => (showSidebar.value = !showSidebar.value);
export const toggleList = () => (showList.value = !showList.value);

/** Which pane sits under the macOS traffic lights and needs left padding. */
export const firstPane = computed<"sidebar" | "list" | "editor">(() =>
  showSidebar.value ? "sidebar" : showList.value ? "list" : "editor",
);
