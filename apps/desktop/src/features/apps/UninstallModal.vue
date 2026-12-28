<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type { AppResidual, UninstallMode } from "@sweep/contracts";
import DialogSheet from "../../components/DialogSheet.vue";
import Icon from "../../components/Icon.vue";
import Toggle from "../../components/Toggle.vue";
import { useAppsStore } from "../../stores/apps";
import * as api from "../../lib/api";
import { formatBytes, shortenPath } from "../../lib/format";
import { t } from "../../i18n";

const appsStore = useAppsStore();
const iconFailed = ref(false);

const modal = computed(() => appsStore.uninstallModal);
const app = computed(() => modal.value.app);

watch(
  () => app.value?.iconPath,
  () => {
    iconFailed.value = false;
  },
);

const appIconSrc = computed(() => {
  const path = app.value?.iconPath;
  if (!path || iconFailed.value || !api.inTauri()) return "";
  return api.fileAssetUrl(path);
});

const fullDisabled = computed(() =>
  Boolean(app.value?.protectedReasonKey || app.value?.isCli),
);

const selectedResidualBytes = computed(() =>
  appsStore.selectedResiduals.reduce((acc, r) => acc + r.sizeBytes, 0),
);

const summaryCount = computed(() =>
  modal.value.mode === "full"
    ? appsStore.selectedResiduals.length + 1
    : appsStore.selectedResiduals.length,
);

const summaryBytes = computed(() =>
  modal.value.mode === "full"
    ? (app.value?.sizeBytes ?? 0) + selectedResidualBytes.value
    : selectedResidualBytes.value,
);

const confirmDisabled = computed(
  () =>
    !app.value ||
    appsStore.uninstalling ||
    appsStore.residualsLoading ||
    (modal.value.mode === "dataOnly" && appsStore.selectedResiduals.length === 0) ||
    (modal.value.mode === "full" && fullDisabled.value),
);

function setMode(next: UninstallMode): void {
  if (next === "full" && fullDisabled.value) return;
  appsStore.uninstallModal.mode = next;
}

function isResidualDisabled(r: AppResidual): boolean {
  return (
    Boolean(r.protectedReasonKey) ||
    (modal.value.keepPreferences && r.isPreference) ||
    appsStore.uninstalling
  );
}

function isResidualChecked(r: AppResidual): boolean {
  if (r.protectedReasonKey) return false;
  if (modal.value.keepPreferences && r.isPreference) return false;
  return r.selected;
}

function onClose(): void {
  if (appsStore.uninstalling) return;
  appsStore.closeUninstall();
}
</script>

<template>
  <DialogSheet
    :open="modal.open"
    :title="t('apps.modalTitle')"
    max-width="560px"
    :danger="modal.mode === 'full'"
    @close="onClose"
  >
    <template v-if="app">
      <div class="uninstall-app-card">
        <div class="app-row-icon">
          <img
            v-if="appIconSrc"
            :src="appIconSrc"
            :alt="app.name"
            class="app-icon-img"
            @error="iconFailed = true"
          />
          <span v-else class="app-icon-fallback">
            <Icon name="package" :size="20" />
          </span>
        </div>
        <div class="uninstall-app-meta">
          <div class="app-row-title-line">
            <strong class="app-row-name truncate">{{ app.name }}</strong>
            <span v-if="app.version" class="app-row-version mono-num">v{{ app.version }}</span>
          </div>
          <div class="mono truncate uninstall-app-path" :title="app.installPath">
            {{ shortenPath(app.installPath, 60) }}
          </div>
        </div>
        <span class="mono-num uninstall-app-size">
          {{ app.isLowerBound ? `≥ ${formatBytes(app.sizeBytes)}` : formatBytes(app.sizeBytes) }}
        </span>
      </div>

      <div class="seg uninstall-mode-seg" role="tablist">
        <button
          type="button"
          role="tab"
          :aria-selected="modal.mode === 'full'"
          class="seg-btn"
          :class="{ 'active-danger': modal.mode === 'full' }"
          :disabled="fullDisabled || appsStore.uninstalling"
          @click="setMode('full')"
        >
          {{ t("apps.modeFull") }}
        </button>
        <button
          type="button"
          role="tab"
          :aria-selected="modal.mode === 'dataOnly'"
          class="seg-btn"
          :class="{ active: modal.mode === 'dataOnly' }"
          :disabled="appsStore.uninstalling"
          @click="setMode('dataOnly')"
        >
          {{ t("apps.modeDataOnly") }}
        </button>
      </div>

      <p class="uninstall-summary-text">
        {{
          modal.mode === "full"
            ? t("apps.modalBody", {
                name: app.name,
                count: summaryCount,
                size: formatBytes(summaryBytes),
              })
            : t("apps.modalDataOnlyBody", {
                name: app.name,
                count: summaryCount,
                size: formatBytes(summaryBytes),
              })
        }}
      </p>

      <div class="group-card">
        <div class="group-row">
          <div class="group-meta">
            <strong>{{ t("apps.keepPreferences") }}</strong>
          </div>
          <Toggle
            v-model="appsStore.uninstallModal.keepPreferences"
            :disabled="appsStore.uninstalling"
            :label="t('apps.keepPreferences')"
          />
        </div>
      </div>

      <div class="residuals-section">
        <div class="residuals-header">
          <span class="group-title" style="margin: 0">{{ t("apps.residualsTitle") }}</span>
          <span class="mono-num residuals-meta">
            {{ appsStore.selectedResiduals.length }} · {{ formatBytes(selectedResidualBytes) }}
          </span>
        </div>

        <div class="group-card residuals-card">
          <div v-if="appsStore.residualsLoading" class="residuals-empty">
            <Icon name="spinner" :size="15" />
            <span>{{ t("diskmap.calculating") }}</span>
          </div>

          <div v-else-if="modal.residuals.length === 0" class="residuals-empty">
            <span>{{ t("apps.noResiduals") }}</span>
          </div>

          <div v-else class="residuals-scroll">
            <label
              v-for="r in modal.residuals"
              :key="r.id"
              class="residual-row"
              :class="{ disabled: isResidualDisabled(r) }"
            >
              <input
                type="checkbox"
                class="check-box"
                :checked="isResidualChecked(r)"
                :disabled="isResidualDisabled(r)"
                @change="appsStore.toggleResidual(r.id)"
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
                  <span v-if="r.isPreference" class="badge badge-accent">
                    {{ t("apps.preferenceBadge") }}
                  </span>
                  <span
                    v-if="r.protectedReasonKey"
                    class="badge badge-caution"
                    :title="t(r.protectedReasonKey)"
                  >
                    <Icon name="shield" :size="10" />
                    <span>{{ t("apps.protectedBadge") }}</span>
                  </span>
                </div>
                <div class="mono truncate residual-path" :title="r.path">
                  {{ shortenPath(r.path, 54) }}
                </div>
              </div>
              <span class="mono-num residual-size">{{ formatBytes(r.sizeBytes) }}</span>
            </label>
          </div>
        </div>
      </div>
    </template>

    <template #footer>
      <button
        type="button"
        class="btn"
        :disabled="appsStore.uninstalling"
        @click="onClose"
      >
        {{ t("app.cancel") }}
      </button>
      <button
        type="button"
        class="btn"
        :class="modal.mode === 'full' ? 'btn-danger' : 'btn-primary'"
        :disabled="confirmDisabled"
        @click="appsStore.confirmUninstall()"
      >
        <Icon v-if="appsStore.uninstalling" name="spinner" :size="14" />
        <span>
          {{
            modal.mode === "full"
              ? t("apps.confirmUninstallBtn")
              : t("apps.confirmDataOnlyBtn")
          }}
        </span>
      </button>
    </template>
  </DialogSheet>
</template>
