<script setup lang="ts">
/** 左栏「参数」段：参数卡列表 + 添加。
 *  展开态按索引记在本组件：离开编辑页即复位，回来时全部折叠（只看值）。
 *  editable=false（运行模式）时只能填值：没有「添加参数」，卡片也不能展开。 */

import { ref } from "vue";
import { useI18n } from "vue-i18n";

import AppButton from "@/components/common/AppButton.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import type { ScriptParamDef } from "@/api/types";
import ScriptParamCard from "@/tools/scripts/ScriptParamCard.vue";

const props = withDefaults(
  defineProps<{
    schema: ScriptParamDef[];
    values: Record<string, string>;
    /** 点运行时没过校验的参数（必填没填、数值越界）：key → 就地提示 */
    issues: Map<string, string>;
    /** 能不能改定义；运行模式只填值 */
    editable?: boolean;
    /** key 的即时校验问题，与 schema 同序（paramValues.keyIssues） */
    keyIssues?: (string | null)[];
    /** 语言的参数模块能给出取值写法：卡片上显示「插入到正文」 */
    insertable?: boolean;
  }>(),
  { editable: true, keyIssues: undefined, insertable: false },
);

const emit = defineEmits<{
  "update:schema": [schema: ScriptParamDef[]];
  change: [key: string, value: string];
  insert: [def: ScriptParamDef];
}>();

const { t } = useI18n();

const expanded = ref<Set<number>>(new Set());

function toggleParam(index: number) {
  const next = new Set(expanded.value);
  if (next.has(index)) {
    next.delete(index);
  } else {
    next.add(index);
  }
  expanded.value = next;
}

function addParam() {
  const schema = [...props.schema];
  // 删过参数后 length+1 可能与现存 key 撞名：取第一个空位
  let n = schema.length + 1;
  while (schema.some((p) => p.key === `param${n}`)) n++;
  const key = `param${n}`;
  schema.push({ key, label: key, type: "string", required: false, options: [], passAs: "env" });
  emit("update:schema", schema);
  // 新卡默认展开（正在编辑）；存量参数默认折叠
  expanded.value = new Set([...expanded.value, schema.length - 1]);
}

function removeParam(index: number) {
  emit(
    "update:schema",
    props.schema.filter((_, i) => i !== index),
  );
  // 删除后其后的卡片索引前移，展开态跟着挪
  expanded.value = new Set(
    [...expanded.value].filter((i) => i !== index).map((i) => (i > index ? i - 1 : i)),
  );
}
</script>

<template>
  <div class="params">
    <div class="head">
      <h3>{{ t("scripts.paramsTitle") }}</h3>
      <AppButton v-if="editable" variant="ghost" class="add" @click="addParam">
        <AppIcon name="plus" :size="14" />
        {{ t("scripts.addParam") }}
      </AppButton>
    </div>
    <p v-if="!schema.length" class="hint">{{ t("scripts.noParams") }}</p>
    <ScriptParamCard
      v-for="(def, index) in schema"
      :key="index"
      :def="def"
      :expanded="expanded.has(index)"
      :editable="editable"
      :value="values[def.key]"
      :invalid="issues.has(def.key)"
      :issue="issues.get(def.key)"
      :key-issue="keyIssues?.[index] ?? null"
      :insertable="insertable"
      @toggle="toggleParam(index)"
      @remove="removeParam(index)"
      @insert="emit('insert', def)"
      @update:def="
        (partial) =>
          emit(
            'update:schema',
            schema.map((p, i) => (i === index ? { ...p, ...partial } : p)),
          )
      "
      @update:value="(value) => emit('change', def.key, value)"
    />
  </div>
</template>

<style scoped>
.params {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
}

.head h3 {
  margin: 0;
  font-size: var(--text-md);
}

.add {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

.hint {
  margin: 0;
  color: var(--text-muted);
  font-size: var(--text-sm);
}
</style>
