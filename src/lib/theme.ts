import { ref } from "vue";

export type ThemeMode = "system" | "light" | "dark";
const KEY = "manotes-theme";

const media = window.matchMedia("(prefers-color-scheme: dark)");
export const themeMode = ref<ThemeMode>((localStorage.getItem(KEY) as ThemeMode) || "system");

function apply() {
  const dark = themeMode.value === "dark" || (themeMode.value === "system" && media.matches);
  document.documentElement.classList.toggle("dark", dark);
}

export function setTheme(mode: ThemeMode) {
  themeMode.value = mode;
  localStorage.setItem(KEY, mode);
  apply();
}

export function cycleTheme() {
  const order: ThemeMode[] = ["system", "light", "dark"];
  setTheme(order[(order.indexOf(themeMode.value) + 1) % order.length]);
}

media.addEventListener("change", apply);
// Keep every window (main + stickies) in the same theme.
window.addEventListener("storage", (e) => {
  if (e.key === KEY) {
    themeMode.value = (e.newValue as ThemeMode) || "system";
    apply();
  }
});
apply();
