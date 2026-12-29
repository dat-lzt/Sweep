<script setup lang="ts">
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import { useAppsStore } from "../../stores/apps";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const appsStore = useAppsStore();
</script>

<template>
  <DialogSheet
    :open="appsStore.batchModalOpen"
    :title="t('apps.batchModalTitle')"
    max-width="580px"
    danger
    @close="appsStore.closeBatchUninstall()"
  >
    <p class="uninstall-summary-text">
      {{ t("apps.batchModalDesc", { count: appsStore.batchItems.length }) }}
    </p>

    <div class="batch-groups">
      <div
        v-for="group in appsStore.batchItems"
        :key="group.app.id"
        class="group-card batch-group-card"
      >
        <div class="group-row">
          <div class="group-meta">
            <strong>{{ group.app.name }}</strong>
            <span class="mono truncate">{{ shortenPath(group.app.installPath, 48) }}</span>
          </div>
          <span class="mono-num residual-size">{{ formatBytes(group.app.sizeBytes) }}</span>
        </div>

        <div v-if="group.loading" class="residuals-empty">
          <Icon name="spinner" :size="14" class="spin" />
          <span>{{ t("diskmap.calculating") }}</span>
        </div>

        <div v-else-if="group.residuals.length > 0" class="batch-residual-list">
          <label
            v-for="r in group.residuals"
            :key="r.id"
            class="residual-row"
            :class="{ disabled: Boolean(r.protectedReasonKey) || appsStore.batchRunning }"
          >
            <input
              type="checkbox"
              class="check-box"
              :checked="r.selected && !r.protectedReasonKey"
              :disabled="Boolean(r.protectedReasonKey) || appsStore.batchRunning"
              @change="appsStore.toggleBatchResidual(group.app.id, r.id)"
            />
            <div class="residual-main">
              <div class="residual-title-line">
                <span class="residual-name truncate">{{ r.name }}</span>
                <span
                  class="badge"
                  :class="r.confidence === 'exact' ? 'badge-success' : ''"
                >
                  {{ r.confidence === "exact" ? t("apps.residualExact") : t("apps.residualFuzzy") }}
                </span>
              </div>
              <div class="mono truncate residual-path">{{ shortenPath(r.path, 48) }}</div>
            </div>
            <span class="mono-num residual-size">{{ formatBytes(r.sizeBytes) }}</span>
          </label>
        </div>
      </div>
    </div>

    <template #footer>
      <button
        type="button"
        class="btn"
        :disabled="appsStore.batchRunning"
        @click="appsStore.closeBatchUninstall()"
      >
        {{ t("app.cancel") }}
      </button>
      <button
        type="button"
        class="btn btn-danger"
        :disabled="appsStore.batchRunning || appsStore.batchItems.length === 0"
        @click="appsStore.confirmBatchUninstall()"
      >
        <Icon v-if="appsStore.batchRunning" name="spinner" :size="13" class="spin" />
        <span>{{ t("apps.batchUninstallBtn", { count: appsStore.batchItems.length }) }}</span>
      </button>
    </template>
  </DialogSheet>
</template>
