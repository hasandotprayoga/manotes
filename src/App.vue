<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainApp from "./components/MainApp.vue";
import StickyApp from "./components/StickyApp.vue";
import "./lib/theme";

// Every window loads the same bundle; sticky windows are labelled `sticky-<noteId>`.
const label = getCurrentWindow().label;
const stickyId = label.startsWith("sticky-") ? label.slice("sticky-".length) : null;
</script>

<template>
  <StickyApp v-if="stickyId" :note-id="stickyId" />
  <MainApp v-else />
</template>
