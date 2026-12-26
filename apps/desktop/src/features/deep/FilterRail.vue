<script setup lang="ts">
import { computed } from "vue";
import Icon from "../../components/Icon.vue";
import { useSweepStore } from "../../stores/sweep";
import { useSettingsStore } from "../../stores/settings";
import * as api from "../../lib/api";
import { t } from "../../i18n";

const emit = defineEmits<{ (e: "close"): void }>();

const sweep = useSweepStore();
const settingsStore = useSettingsStore();

const activeRootsKey = computed<"devRoots" | "scanRoots" | null>(() => {
  if (sweep.activeModule === "dev") return "devRoots";
  if (["large", "duplicates", "hygiene"].includes(sweep.activeModule)) return "scanRoots";
  return null;
});

const activeRoots = computed(() => {
  if (!activeRootsKey.value) return [];
  return settingsStore.settings[activeRootsKey.value];
});

async function addRoot(): Promise<void> {
  if (!activeRootsKey.value) return;
  const dir = await api.pickDirectory();
  if (!dir) return;
  const next = [...activeRoots.value, dir];
  await settingsStore.update({ [activeRootsKey.value]: next });
}

async function removeRoot(dir: string): Promise<void> {
  if (!activeRootsKey.value) return;
  const next = activeRoots.value.filter((d) => d !== dir);
  await settingsStore.update({ [activeRootsKey.value]: next });
}
</script>

<template>
  <div class="drawer-overlay" @click.self="emit('close')">
    <aside class="filter-drawer" :aria-label="t('deep.rail.filterTitle')">
      <div class="rail-row">
        <div class="rail-label">{{ t("deep.rail.filterTitle") }}</div>
        <button
          type="button"
          class="btn btn-icon-plain"
          :aria-label="t('app.close')"
          @click="emit('close')"
        >
          <Icon name="close" :size="15" />
        </button>
      </div>

      <div class="rail-section">
        <div class="rail-row">
          <span style="font-size: 12px; color: var(--text-secondary)">
            {{ t("deep.rail.minSizeLabel") }}
          </span>
          <input
            v-model.number="sweep.filters.minSizeMb"
            type="number"
            min="0"
            class="num-input"
            style="width: 82px"
          />
        </div>

        <div class="rail-row">
          <span style="font-size: 12px; color: var(--text-secondary)">
            {{ t("deep.rail.minDaysLabel") }}
          </span>
          <input
            v-model.number="sweep.filters.minIdleDays"
            type="number"
            min="0"
            class="num-input"
            style="width: 82px"
          />
        </div>
      </div>

      <div v-if="activeRootsKey" class="rail-section">
        <div class="rail-row">
          <div class="rail-label">{{ t("deep.rail.rootsTitle") }}</div>
          <button type="button" class="link-btn" @click="addRoot">
            <Icon name="plus" :size="12" />
            <span>{{ t("deep.actions.addRoot") }}</span>
          </button>
        </div>
        <div v-if="!activeRoots.length" style="font-size: 12px; color: var(--text-muted)">
          {{ t("deep.rail.noCustomRoots") }}
        </div>
        <div v-for="dir in activeRoots" :key="dir" class="root-chip">
          <Icon name="folder" :size="12" style="color: var(--text-muted); flex-shrink: 0" />
          <span class="mono truncate" style="flex: 1" :title="dir">{{ dir }}</span>
          <button
            type="button"
            class="link-btn subtle"
            style="padding: 2px"
            :aria-label="t('app.delete')"
            @click="removeRoot(dir)"
          >
            <Icon name="x" :size="12" />
          </button>
        </div>
      </div>

      <div v-if="sweep.deleteStrategy === 'permanent'" class="callout callout-danger">
        <Icon name="warn" :size="14" style="flex-shrink: 0; margin-top: 1px" />
        <span>{{ t("deep.rail.permanentNotice") }}</span>
      </div>
    </aside>
  </div>
</template>
