<script setup lang="ts">
import Icon from "./Icon.vue";
import { useShellStore } from "../stores/shell";
import { t } from "../i18n";

const shell = useShellStore();
</script>

<template>
  <Transition name="fade-slide">
    <aside v-if="shell.showFdaBanner" class="fda-banner" role="region" :aria-label="t('fda.banner')">
      <div class="fda-banner-content">
        <span class="fda-banner-icon">
          <Icon name="shield" :size="15" />
        </span>
        <span class="fda-banner-text">{{ t("fda.banner") }}</span>
      </div>
      <div class="fda-banner-actions">
        <button
          type="button"
          class="btn btn-sm btn-ghost"
          @click="shell.dismissFda()"
        >
          {{ t("fda.dismiss") }}
        </button>
        <button
          type="button"
          class="btn btn-sm btn-secondary-glass"
          @click="shell.openSettingsPane('fullDiskAccess')"
        >
          <Icon name="externalLink" :size="12" />
          {{ t("fda.openSettings") }}
        </button>
      </div>
    </aside>
  </Transition>
</template>
