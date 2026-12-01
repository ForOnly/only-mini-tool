<script setup lang="ts">
defineOptions({ name: "ScriptsStage" });
</script>

<template>
  <div class="scripts-stage">
    <RouterView />
  </div>
</template>

<style scoped>
.scripts-stage {
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
</style>
