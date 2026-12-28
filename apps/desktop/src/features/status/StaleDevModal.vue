<script setup lang="ts">
import DialogSheet from "../../components/DialogSheet.vue";
import EmptyState from "../../components/EmptyState.vue";
import Icon from "../../components/Icon.vue";
import { useStatusStore } from "../../stores/status";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const statusStore = useStatusStore();
</script>

<template>
  <DialogSheet
    :open="statusStore.staleModalOpen"
    :title="t('status.staleDevTitle')"
    max-width="600px"
    @close="statusStore.closeStaleDev()"
  >
    <template #header-icon>
      <Icon name="terminal" :size="16" style="color: var(--primary)" />
    </template>

    <p class="stale-dev-desc">{{ t("status.staleDevDesc") }}</p>

    <EmptyState
      v-if="statusStore.staleDevProcesses.length === 0"
      :title="t('status.staleDevEmpty')"
      description=""
      icon="check"
    />

    <div v-else class="stale-dev-list">
      <div
        v-for="proc in statusStore.staleDevProcesses"
        :key="proc.pid"
        class="stale-dev-row"
      >
        <div class="stale-dev-meta">
          <div class="stale-dev-head">
            <span class="stale-dev-name">{{ proc.name }}</span>
            <span class="badge mono-num">PID {{ proc.pid }}</span>
            <span v-if="proc.origin" class="badge badge-caution">{{ proc.origin }}</span>
          </div>
          <div
            v-if="proc.exePath"
            class="stale-dev-path mono truncate"
            :title="proc.exePath"
          >
            {{ shortenPath(proc.exePath, 60) }}
          </div>
        </div>

        <div class="stale-dev-stats mono-num">
          <span>{{ formatBytes(proc.memoryBytes) }}</span>
          <span class="muted">{{ proc.cpuPercent.toFixed(1) }}%</span>
        </div>

        <button
          type="button"
          class="btn btn-sm btn-danger"
          :disabled="proc.protected"
          @click="statusStore.requestKill(proc, false)"
        >
          {{ t("status.killBtn") }}
        </button>
      </div>
    </div>

    <template #footer>
      <button type="button" class="btn" @click="statusStore.closeStaleDev()">
        {{ t("app.close") }}
      </button>
    </template>
  </DialogSheet>
</template>
