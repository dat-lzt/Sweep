import { onMounted, onUnmounted } from "vue";

export function useShortcuts(handlers: {
  onEscape?: () => void;
  onRescan?: () => void;
}): void {
  function onKeydown(e: KeyboardEvent): void {
    if (e.key === "Escape" && handlers.onEscape) {
      handlers.onEscape();
    } else if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "r" && handlers.onRescan) {
      e.preventDefault();
      handlers.onRescan();
    }
  }

  onMounted(() => window.addEventListener("keydown", onKeydown));
  onUnmounted(() => window.removeEventListener("keydown", onKeydown));
}
