import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { OptimizeRunResult, OptimizeTask } from "@sweep/contracts";
import * as api from "../lib/api";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { useSweepStore } from "./sweep";

function isTaskBlocked(task: OptimizeTask): boolean {
  return task.requiresPrivilege || task.skipReasonKey != null;
}

export const useOptimizeStore = defineStore("optimize", () => {
  const tasks = ref<OptimizeTask[]>([]);
  const loading = ref(false);
  const running = ref(false);
  const lastResult = ref<OptimizeRunResult | null>(null);

  const selectedCount = computed(
    () => tasks.value.filter((task) => task.selected && !isTaskBlocked(task)).length,
  );

  const skippedCount = computed(
    () => tasks.value.filter((task) => isTaskBlocked(task)).length,
  );

  async function loadTasks(): Promise<void> {
    if (loading.value) return;
    loading.value = true;
    try {
      const list = await api.optimizeListTasks();
      tasks.value = list.map((task) => ({
        ...task,
        selected: isTaskBlocked(task) ? false : task.selected,
      }));
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    } finally {
      loading.value = false;
    }
  }

  function toggleTask(id: string): void {
    const task = tasks.value.find((entry) => entry.id === id);
    if (!task || isTaskBlocked(task)) return;
    task.selected = !task.selected;
  }

  async function runSelected(): Promise<OptimizeRunResult | null> {
    if (running.value) return null;
    const ids = tasks.value
      .filter((task) => task.selected && !isTaskBlocked(task))
      .map((task) => task.id);
    if (!ids.length) return null;

    running.value = true;
    try {
      const result = await api.optimizeRun(ids);
      lastResult.value = result;
      useSweepStore().showToast(t("optimize.doneTitle"));
      return result;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return null;
    } finally {
      running.value = false;
    }
  }

  function resetResult(): void {
    lastResult.value = null;
  }

  return {
    tasks,
    loading,
    running,
    lastResult,
    selectedCount,
    skippedCount,
    loadTasks,
    toggleTask,
    runSelected,
    resetResult,
  };
});
