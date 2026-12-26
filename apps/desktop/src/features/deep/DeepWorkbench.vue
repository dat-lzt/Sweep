<script setup lang="ts">
import ModuleTabs from "./ModuleTabs.vue";
import ResultTable from "./ResultTable.vue";
import FilterRail from "./FilterRail.vue";
import ActionBar from "./ActionBar.vue";
</script>

<template>
  <div class="deep-shell">
    <div class="deep-workspace">
      <section class="deep-main">
        <ModuleTabs />
        <ResultTable />
      </section>
      <FilterRail />
    </div>
    <ActionBar />
  </div>
</template>
