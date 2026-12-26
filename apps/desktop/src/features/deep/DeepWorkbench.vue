<script setup lang="ts">
import { ref } from "vue";
import ModuleTabs from "./ModuleTabs.vue";
import ResultTable from "./ResultTable.vue";
import FilterRail from "./FilterRail.vue";
import ActionBar from "./ActionBar.vue";

const showDrawer = ref(false);
</script>

<template>
  <div class="deep-shell">
    <ModuleTabs />
    <section class="deep-stage">
      <ResultTable @open-filters="showDrawer = true" />
      <ActionBar />
      <Transition name="drawer-slide">
        <FilterRail v-if="showDrawer" @close="showDrawer = false" />
      </Transition>
    </section>
  </div>
</template>
