<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import type { OptimizeTask, OptimizeTaskResult } from "@sweep/contracts";
import Icon from "../../components/Icon.vue";
import { useOptimizeStore } from "../../stores/optimize";
import { t } from "../../i18n";

const optimizeStore = useOptimizeStore();
const showTasks = ref(false);

const categoryKeys: Record<string, string> = {
  ui: "optimize.categoryUi",
  cache: "optimize.categoryCache",
  system: "optimize.categorySystem",
  network: "optimize.categoryNetwork",
};

const resultById = computed(() => {
  const map = new Map<string, OptimizeTaskResult>();
  for (const entry of optimizeStore.lastResult?.results ?? []) {
    map.set(entry.id, entry);
  }
  return map;
});

function isBlocked(task: OptimizeTask): boolean {
  return task.requiresPrivilege || task.skipReasonKey != null;
}

function categoryLabel(category: string): string {
  const key = categoryKeys[category];
  return key ? t(key) : category;
}

function statusBadgeClass(result: OptimizeTaskResult): string {
  if (result.status === "executed") return "badge-success";
  if (result.status === "failed") return "badge-danger";
  if (result.status === "requiresPrivilege") return "badge-caution";
  return "";
}

function statusBadgeText(result: OptimizeTaskResult): string {
  if (result.status === "executed") return t("optimize.statusExecuted");
  if (result.status === "failed") return t("optimize.statusFailed");
  if (result.status === "requiresPrivilege") return t("optimize.requiresHelper");
  return result.reasonKey ? t(result.reasonKey) : t("optimize.statusSkipped");
}

const summaryText = computed(() => {
  if (optimizeStore.lastResult) {
    return t("optimize.lastResultSummary", {
      executed: optimizeStore.lastResult.executedCount,
      skipped: optimizeStore.lastResult.skippedCount,
      failed: optimizeStore.lastResult.failedCount,
    });
  }
  if (!optimizeStore.loading && optimizeStore.tasks.length === 0) {
    return t("optimize.emptyTitle");
  }
  return t("optimize.readySummary", { count: optimizeStore.selectedCount });
});

async function handleRun(): Promise<void> {
  await optimizeStore.runSelected();
}

onMounted(() => {
  void optimizeStore.loadTasks();
});
</script>

<template>
  <main class="optimize-shell">
    <div class="optimize-stage" :class="{ expanded: showTasks && optimizeStore.tasks.length > 0 }">
      <section class="optimize-hero">
        <div class="optimize-emblem" aria-hidden="true">
          <svg
            class="optimize-emblem-arc"
            :class="{ spinning: optimizeStore.running }"
            viewBox="0 0 196 196"
            fill="none"
          >
            <defs>
              <linearGradient
                id="sw-opt-arc"
                x1="18"
                y1="18"
                x2="178"
                y2="178"
                gradientUnits="userSpaceOnUse"
              >
                <stop offset="0%" stop-color="var(--primary)" stop-opacity="0.72" />
                <stop offset="52%" stop-color="var(--secondary)" stop-opacity="0.54" />
                <stop offset="100%" stop-color="var(--primary)" stop-opacity="0.12" />
              </linearGradient>
            </defs>
            <circle
              cx="98"
              cy="98"
              r="92"
              stroke="url(#sw-opt-arc)"
              stroke-width="1.25"
              stroke-dasharray="44 16 10 16"
            />
            <circle
              cx="98"
              cy="98"
              r="78"
              stroke="var(--border-strong)"
              stroke-width="1"
              stroke-dasharray="3 7"
            />
          </svg>
          <div class="optimize-emblem-ring">
            <div class="optimize-emblem-core">
              <Icon
                :name="
                  optimizeStore.running
                    ? 'spinner'
                    : optimizeStore.lastResult && optimizeStore.lastResult.failedCount === 0
                      ? 'check'
                      : 'bolt'
                "
                :size="34"
                class="optimize-emblem-icon"
              />
            </div>
          </div>
        </div>

        <div class="optimize-heading">
          <h1 class="optimize-title">{{ t("optimize.title") }}</h1>
          <p class="optimize-summary mono-num">{{ summaryText }}</p>
        </div>

        <div v-if="optimizeStore.lastResult" class="optimize-result-pills" role="status">
          <span class="badge badge-success mono-num">
            {{ t("optimize.executedCount", { count: optimizeStore.lastResult.executedCount }) }}
          </span>
          <span
            v-if="optimizeStore.lastResult.skippedCount > 0"
            class="badge badge-caution mono-num"
          >
            {{ t("optimize.skippedCount", { count: optimizeStore.lastResult.skippedCount }) }}
          </span>
          <span
            v-if="optimizeStore.lastResult.failedCount > 0"
            class="badge badge-danger mono-num"
          >
            {{ t("optimize.failedCount", { count: optimizeStore.lastResult.failedCount }) }}
          </span>
        </div>

        <button
          type="button"
          class="btn btn-primary btn-lg optimize-cta"
          :disabled="optimizeStore.selectedCount === 0 || optimizeStore.running"
          @click="handleRun"
        >
          <Icon :name="optimizeStore.running ? 'spinner' : 'bolt'" :size="15" />
          <span>{{ optimizeStore.running ? t("optimize.runningBtn") : t("optimize.runBtn") }}</span>
        </button>

        <p v-if="optimizeStore.skippedCount > 0" class="optimize-skip-line mono-num">
          <Icon name="info" :size="12" />
          <span>{{ t("optimize.skippedSummary", { count: optimizeStore.skippedCount }) }}</span>
        </p>

        <button
          v-if="optimizeStore.tasks.length > 0"
          type="button"
          class="link-btn subtle optimize-toggle-btn"
          :aria-expanded="showTasks"
          @click="showTasks = !showTasks"
        >
          <Icon
            name="chevronDown"
            :size="13"
            class="optimize-chevron"
            :class="{ open: showTasks }"
          />
          <span>{{ showTasks ? t("optimize.hideTasks") : t("optimize.toggleTasks") }}</span>
        </button>
      </section>

      <Transition name="fade-slide">
        <section
          v-if="showTasks && optimizeStore.tasks.length > 0"
          class="glass-panel optimize-task-panel"
          :aria-label="t('optimize.title')"
        >
          <div
            v-for="task in optimizeStore.tasks"
            :key="task.id"
            class="optimize-task-row"
            :class="{ blocked: isBlocked(task) }"
          >
            <input
              type="checkbox"
              class="check-box"
              :checked="task.selected && !isBlocked(task)"
              :disabled="isBlocked(task) || optimizeStore.running"
              :aria-label="t(task.titleKey)"
              @change="optimizeStore.toggleTask(task.id)"
            />

            <div class="optimize-task-meta">
              <div class="optimize-task-head">
                <span class="optimize-task-name">{{ t(task.titleKey) }}</span>
                <span class="badge optimize-cat-badge">{{ categoryLabel(task.category) }}</span>
              </div>
              <p class="optimize-task-desc">{{ t(task.descKey) }}</p>
            </div>

            <div class="optimize-task-status">
              <span v-if="task.requiresPrivilege" class="badge badge-caution">
                <Icon name="lock" :size="11" />
                <span>{{ t("optimize.requiresHelper") }}</span>
              </span>
              <span v-else-if="task.skipReasonKey" class="badge">
                {{ t(task.skipReasonKey) }}
              </span>
              <span
                v-else-if="resultById.get(task.id)"
                class="badge"
                :class="statusBadgeClass(resultById.get(task.id)!)"
                :title="resultById.get(task.id)?.detail ?? undefined"
              >
                {{ statusBadgeText(resultById.get(task.id)!) }}
              </span>
            </div>
          </div>
        </section>
      </Transition>
    </div>
  </main>
</template>
