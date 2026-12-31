<script setup lang="ts">
/** 设置页「运行时」段：按语言分组列出运行时，新增 / 编辑（名称、程序、前缀参数、设为默认）、
 *  测试、终端、删除、检测已安装的程序。程序路径保存时不检查是否存在，「测试」才真跑一次。
 *  每条运行时记着最近一次「测试」或真实运行的结果：进程没起来就标成不可用。
 *  被脚本绑定的运行时删不掉（后端拒绝并点名）；是默认的可以删，确认框说明后果。 */

import { storeToRefs } from "pinia";
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useRoute } from "vue-router";
import { open } from "@tauri-apps/plugin-dialog";

import AppButton from "@/components/common/AppButton.vue";
import AppConfirm from "@/components/common/AppConfirm.vue";
import AppField from "@/components/common/AppField.vue";
import AppInput from "@/components/common/AppInput.vue";
import AppSelect, { type AppSelectOption } from "@/components/common/AppSelect.vue";
import TerminalTabs from "@/components/terminal/TerminalTabs.vue";
import {
  createRuntime,
  deleteRuntime,
  detectRuntimes,
  probeRuntime,
  registerDetectedRuntimes,
  setDefaultRuntime,
  updateRuntime,
} from "@/api/scripts";
import type { DetectedProgram, RuntimeDto } from "@/api/types";
import { useMessageStore } from "@/composables/messageStore";
import { openChildWindow } from "@/platform/childWindow";
import { languageLabel } from "@/tools/scripts/languages";
import { joinArgs } from "@/tools/scripts/runtimeArgs";
import { useScriptsStore } from "@/tools/scripts/scriptsStore";
import { formatUtcShort } from "@/utils/dateTime";
import { formatAppError } from "@/utils/error";
import { vTip } from "@/components/common/tooltip";

const props = defineProps<{
  /** 表单里当前的默认 workspace（未保存的值也算）：运行时终端的 cwd */
  defaultWorkspace: string;
}>();

const { t } = useI18n();
const route = useRoute();
const { success, error, report } = useMessageStore();
const { languages, runtimes } = storeToRefs(useScriptsStore());
const { refreshRuntimes } = useScriptsStore();

/** 新增 / 编辑共用的表单形态；`id` 为空即新增 */
interface RuntimeForm {
  id: number | null;
  name: string;
  languageId: string;
  program: string;
  args: string;
  isDefault: boolean;
}

const busy = ref(false);
/** 编辑弹窗开着。和表单数据分开记：关闭动画期间数据还在，弹窗不会先塌一下再消失 */
const editing = ref(false);
/** 表单数据；关闭后留着，下次打开时替换 */
const form = ref<RuntimeForm | null>(null);
const probing = ref(false);
/** 正在跑行内「测试」的运行时；非空时所有行的「测试」都禁用，避免并发探测互相刷掉结果 */
const rowProbingId = ref<number | null>(null);
/** 「测试」的序号：要测的命令变了、弹窗关了或换了表单，还在路上的结果就作废 */
let probeSeq = 0;
/** 「测试」通过时的版本文字；失败的原因显示在弹窗按钮区上方 */
const probeVersion = ref("");
/** 保存或测试被拒时的提示：弹窗是模态的，顶部消息条会被它盖住 */
const formError = ref("");
const deleteId = ref<number | null>(null);

/** 没有任何运行时的语言也要露出来，否则没处给它加；每条带上健康状态，模板里不用反复算 */
const groups = computed(() =>
  languages.value.map((def) => ({
    def,
    items: runtimes.value
      .filter((rt) => rt.languageId === def.id)
      .map((rt) => ({ rt, health: healthOf(rt) })),
  })),
);

const languageOptions = computed<AppSelectOption[]>(() =>
  languages.value.map((def) => ({ value: def.id, label: languageLabel(def, t) })),
);

const canSave = computed(() => {
  const f = form.value;
  return (
    !!f && f.name.trim() !== "" && f.program.trim() !== "" && f.languageId !== "" && !busy.value
  );
});

const deleting = computed(() => runtimes.value.find((rt) => rt.id === deleteId.value));

function nameOfLanguage(id: string): string {
  const def = languages.value.find((item) => item.id === id);
  return def ? languageLabel(def, t) : id;
}

/** 列表里显示的完整启动命令：程序 + 前缀参数 */
function commandLine(rt: RuntimeDto): string {
  return [rt.program, ...rt.args].join(" ");
}

/** 运行时的健康状态：没测过、没跑过的不显示 */
function healthOf(rt: RuntimeDto): { ok: boolean; text: string } | null {
  if (rt.lastCheckOk == null || !rt.lastCheckAt) return null;
  const time = formatUtcShort(rt.lastCheckAt);
  if (rt.lastCheckOk) {
    return {
      ok: true,
      text: rt.lastCheckDetail
        ? t("scripts.runtimeHealthOkVersion", { time, version: rt.lastCheckDetail })
        : t("scripts.runtimeHealthOk", { time }),
    };
  }
  return {
    ok: false,
    text: t("scripts.runtimeHealthBad", { time, detail: rt.lastCheckDetail ?? "" }),
  };
}

/** 新建：语言选第一种，程序和前缀参数先填语言定义里的建议值 */
function startCreate() {
  const first = languages.value[0];
  openForm({
    id: null,
    name: "",
    languageId: first?.id ?? "",
    program: first?.defaultProgram ?? "",
    args: first?.defaultArgs ?? "",
    isDefault: false,
  });
}

function startEdit(rt: RuntimeDto) {
  openForm({
    id: rt.id,
    name: rt.name,
    languageId: rt.languageId,
    program: rt.program,
    args: joinArgs(rt.args),
    isDefault: rt.isDefault,
  });
}

/** 打开一份表单：上一份里还在路上的「测试」结果不再认 */
function openForm(next: RuntimeForm) {
  form.value = next;
  formError.value = "";
  invalidateProbe();
  editing.value = true;
}

/** 要测的那条命令变了（关窗、换表单、改程序或参数）：上一次「测试」的结论和在途的那次都不作数 */
function invalidateProbe() {
  probeSeq++;
  probing.value = false;
  probeVersion.value = "";
}

/** 程序、前缀参数一改就走这里 */
function setCommand(patch: Partial<RuntimeForm>) {
  if (!form.value) return;
  Object.assign(form.value, patch);
  invalidateProbe();
}

function closeForm() {
  // 保存进行中不关：结果要么落进已关的表单，要么提示没人看
  if (busy.value) return;
  // 测试不用等：弹窗一关，它的结果就作废
  invalidateProbe();
  editing.value = false;
}

/** 新建时换语言：程序和前缀参数跟着换成那种语言的默认值 */
function onLanguageChange(languageId: string) {
  const f = form.value;
  if (!f) return;
  const def = languages.value.find((item) => item.id === languageId);
  setCommand(
    f.id == null
      ? { languageId, program: def?.defaultProgram ?? "", args: def?.defaultArgs ?? "" }
      : { languageId },
  );
}

async function pickProgram() {
  const selected = await open({ multiple: false, directory: false });
  if (typeof selected === "string") setCommand({ program: selected });
}

async function onSave() {
  const f = form.value;
  // 关闭动画期间按钮已恢复可点、表单数据还在：editing 为假时的提交一律不认，否则会建出重复项
  if (!editing.value || !f || !canSave.value || probing.value) return;
  formError.value = "";
  const creating = f.id == null;
  busy.value = true;
  try {
    const payload = {
      name: f.name.trim(),
      languageId: f.languageId,
      program: f.program.trim(),
      args: f.args,
      isDefault: f.isDefault,
    };
    if (f.id == null) {
      const created = await createRuntime(payload);
      // 弹窗里测过且程序、参数此后没改过（一改测试结论就清了）：结果直接记到新行上，
      // 省一次手动测试。成没成都已记在运行时上，标签随刷新出现，这里不用报错
      if (probeVersion.value) {
        void probeRuntime(f.languageId, f.program.trim(), f.args, created.id)
          .catch(() => undefined)
          .finally(() => refreshRuntimes().catch(report));
      }
    } else {
      await updateRuntime(f.id, payload);
    }
  } catch (err) {
    // 失败时表单留着，改完直接重试
    formError.value = formatAppError(err, t);
    return;
  } finally {
    busy.value = false;
  }
  editing.value = false;
  await refreshRuntimes().catch(report);
  success(t(creating ? "scripts.runtimeCreated" : "scripts.runtimeSaved"));
}

/** 表单还没保存也能测：后端用语言的探测脚本真启动一次 */
async function onProbe() {
  const f = form.value;
  // 测试钮在关闭动画里同样恢复可点：editing 为假时不跑
  if (!editing.value || !f || probing.value) return;
  formError.value = "";
  probing.value = true;
  probeVersion.value = "";
  const seq = ++probeSeq;
  try {
    const version = await probeRuntime(f.languageId, f.program.trim(), f.args);
    if (seq === probeSeq) probeVersion.value = version;
  } catch (err) {
    if (seq === probeSeq) formError.value = formatAppError(err, t);
  } finally {
    if (seq === probeSeq) probing.value = false;
  }
}

async function onSetDefault(rt: RuntimeDto) {
  try {
    await setDefaultRuntime(rt.id);
    await refreshRuntimes();
    success(t("scripts.runtimeDefaultSet", { name: rt.name }));
  } catch (err) {
    report(err);
  }
}

async function confirmDelete() {
  const id = deleteId.value;
  const wasDefault = deleting.value?.isDefault ?? false;
  deleteId.value = null;
  if (id == null) return;
  try {
    await deleteRuntime(id);
    await refreshRuntimes();
    success(t(wasDefault ? "scripts.runtimeDefaultDeleted" : "scripts.runtimeDeleted"));
  } catch (err) {
    report(err);
  }
}

/** 行内「测试」：跑这条运行时保存着的程序，结果记在这条运行时上（成没成都刷新列表） */
async function onProbeRow(rt: RuntimeDto) {
  rowProbingId.value = rt.id;
  try {
    const version = await probeRuntime(rt.languageId, rt.program, joinArgs(rt.args), rt.id);
    success(t("scripts.runtimeUsable", { name: rt.name, version }));
  } catch (err) {
    report(err);
  } finally {
    await refreshRuntimes().catch(report);
    rowProbingId.value = null;
  }
}

/** 检测已安装的程序：找一遍、各跑一次探测脚本；勾选后登记成运行时 */
const detecting = ref(false);
/** 检测结果；null = 没检测过或已收起 */
const detected = ref<DetectedProgram[] | null>(null);
const selected = ref(new Set<string>());
const registering = ref(false);

const detectedKey = (item: DetectedProgram) => `${item.languageId}\n${item.program}`;

/** 探测没通过的不能登记：登记了也用不了 */
const canRegister = (item: DetectedProgram) => item.runtimeId == null && !item.error;

/** 这种语言一条能用的运行时都没有：只有这些默认勾上，已经有解释器的语言由用户自己挑 */
const lacksRuntime = (languageId: string) =>
  !runtimes.value.some((rt) => rt.languageId === languageId && rt.lastCheckOk !== false);

async function onDetect() {
  if (detecting.value) return;
  detecting.value = true;
  try {
    const found = await detectRuntimes();
    detected.value = found;
    selected.value = new Set(
      found.filter((item) => canRegister(item) && lacksRuntime(item.languageId)).map(detectedKey),
    );
  } catch (err) {
    report(err);
  } finally {
    detecting.value = false;
  }
}

function toggleDetected(item: DetectedProgram, checked: boolean) {
  const next = new Set(selected.value);
  if (checked) next.add(detectedKey(item));
  else next.delete(detectedKey(item));
  selected.value = next;
}

async function onRegister() {
  const items = (detected.value ?? [])
    .filter((item) => canRegister(item) && selected.value.has(detectedKey(item)))
    .map(({ languageId, program, version }) => ({ languageId, program, version }));
  registering.value = true;
  try {
    const created = await registerDetectedRuntimes(items);
    detected.value = null;
    await refreshRuntimes();
    success(t("scripts.runtimeRegistered", { count: created.length }));
  } catch (err) {
    report(err);
  } finally {
    registering.value = false;
  }
}

/** 打开某运行时的终端标签（同运行时幂等激活；收起/重开不销毁会话） */
async function openTerminal(rt: RuntimeDto) {
  terminalExpanded.value = true;
  await nextTick();
  const ws = props.defaultWorkspace.trim();
  void terminalTabs.value?.addSession(
    `runtime:${rt.id}`,
    { runtimeId: rt.id, cwd: ws || undefined, title: rt.name },
    rt.name,
  );
}

/** 运行时终端展开区（v-show 保挂载——收起不销毁会话，重展开回放） */
const terminalExpanded = ref(false);
const terminalTabs = ref<InstanceType<typeof TerminalTabs> | null>(null);

/** 整组拖出为独立终端窗口：所有权移交子窗（非 main attach 即归属，关窗销毁），
 *  本地清标签并折叠（防本页离开时误杀已移交会话）。未就绪标签给出提示。 */
async function popOutTerminals() {
  const payload = terminalTabs.value?.sessionsPayload();
  if (!payload || payload.ids.length === 0) {
    error(t("terminal.popOutNotReady"));
    return;
  }
  const label = `terminal-${payload.ids[0].slice(0, 8)}-${payload.ids.length}`;
  try {
    await openChildWindow({
      kind: "terminal",
      label,
      title: t("terminal.tabTitle"),
      params: {
        sessionIds: payload.ids,
        titles: payload.titles,
      },
    });
    terminalTabs.value?.releaseAllTabs();
    terminalExpanded.value = false;
  } catch (err) {
    report(err);
  }
}

/** 编辑页「去处理」带着运行时 id 过来，直接落到那一行 */
async function scrollToRuntime() {
  const id = typeof route.query.runtime === "string" ? route.query.runtime : "";
  if (!id) return;
  await nextTick();
  document.getElementById(`runtime-${id}`)?.scrollIntoView({ block: "center" });
}

onMounted(async () => {
  await refreshRuntimes().catch(report);
  // 行要等运行时列表到位才画出来，落点放在加载之后
  await scrollToRuntime();
});

watch(
  () => route.query.runtime,
  () => void scrollToRuntime(),
);

/** 会话随页面走：离开设置页销毁全部标签会话（收起是 v-show 不触发本钩子） */
onBeforeUnmount(() => {
  void terminalTabs.value?.disposeAllTabs();
});
</script>

<template>
  <section class="section glass">
    <div class="head">
      <h2>{{ t("scripts.runtimeSection") }}</h2>
      <div class="actions">
        <AppButton variant="ghost" type="button" :disabled="detecting" @click="onDetect">
          {{ detecting ? t("scripts.runtimeDetecting") : t("scripts.runtimeDetect") }}
        </AppButton>
        <AppButton variant="ghost" type="button" @click="startCreate">
          {{ t("scripts.runtimeAdd") }}
        </AppButton>
      </div>
    </div>
    <p class="hint">{{ t("scripts.runtimeHint") }}</p>

    <div v-for="group in groups" :key="group.def.id" class="group">
      <h3>{{ nameOfLanguage(group.def.id) }}</h3>
      <p v-if="!group.items.length" class="empty">{{ t("scripts.runtimeNone") }}</p>
      <div v-for="{ rt, health } in group.items" :id="`runtime-${rt.id}`" :key="rt.id" class="item">
        <div class="item-main">
          <span class="item-name">
            {{ rt.name }}
            <span v-if="rt.isDefault" class="tag">{{ t("scripts.runtimeDefaultTag") }}</span>
            <span
              v-if="health"
              class="health"
              :class="health.ok ? 'ok' : 'bad'"
              v-tip="health.text"
            >
              {{ health.text }}
            </span>
          </span>
          <span class="item-meta" v-tip="commandLine(rt)">{{ commandLine(rt) }}</span>
        </div>
        <div class="actions">
          <AppButton v-if="!rt.isDefault" variant="ghost" type="button" @click="onSetDefault(rt)">
            {{ t("scripts.runtimeSetDefault") }}
          </AppButton>
          <AppButton
            variant="ghost"
            type="button"
            :disabled="rowProbingId !== null"
            @click="onProbeRow(rt)"
          >
            {{ t("scripts.runtimeTest") }}
          </AppButton>
          <AppButton variant="ghost" type="button" @click="openTerminal(rt)">
            {{ t("terminal.open") }}
          </AppButton>
          <AppButton variant="ghost" type="button" @click="startEdit(rt)">
            {{ t("scripts.runtimeEdit") }}
          </AppButton>
          <AppButton variant="ghost" type="button" @click="deleteId = rt.id">
            {{ t("scripts.runtimeDelete") }}
          </AppButton>
        </div>
      </div>
    </div>

    <div v-if="detected" class="detect">
      <h3>{{ t("scripts.runtimeDetectedTitle") }}</h3>
      <p v-if="!detected.length" class="empty">{{ t("scripts.runtimeDetectNone") }}</p>
      <template v-else>
        <ul class="detect-list">
          <li v-for="item in detected" :key="detectedKey(item)">
            <label class="check detect-row">
              <input
                type="checkbox"
                :disabled="!canRegister(item)"
                :checked="selected.has(detectedKey(item))"
                @change="toggleDetected(item, ($event.target as HTMLInputElement).checked)"
              />
              <span class="detect-main">
                <span class="detect-name">
                  {{ nameOfLanguage(item.languageId) }}
                  <template v-if="item.version">· {{ item.version }}</template>
                </span>
                <span class="detect-path" v-tip="item.program">{{ item.program }}</span>
              </span>
              <span v-if="item.runtimeId != null" class="tag">
                {{ t("scripts.runtimeDetectedRegistered") }}
              </span>
              <span v-else-if="item.error" class="health bad" v-tip="item.error">
                {{ t("scripts.runtimeDetectedFailed") }}
              </span>
            </label>
          </li>
        </ul>
        <div class="actions">
          <AppButton
            variant="primary"
            type="button"
            :disabled="!selected.size || registering"
            @click="onRegister"
          >
            {{ t("scripts.runtimeDetectedRegister") }}
          </AppButton>
          <AppButton variant="ghost" type="button" :disabled="registering" @click="detected = null">
            {{ t("common.close") }}
          </AppButton>
        </div>
      </template>
    </div>

    <AppConfirm
      :open="editing"
      :title="form?.id == null ? t('scripts.runtimeAdd') : t('scripts.runtimeEdit')"
      wide
      @cancel="closeForm"
    >
      <!-- 测试进行中语言、程序、参数只读：改了的话，「可用」说的就是另一个程序 -->
      <form v-if="form" id="runtime-form" class="form-body" @submit.prevent="onSave">
        <div class="grid">
          <AppField compact :label="t('scripts.runtimeLanguage')">
            <AppSelect
              :model-value="form.languageId"
              :options="languageOptions"
              :disabled="busy || probing || form.id != null"
              @update:model-value="onLanguageChange"
            />
          </AppField>
          <AppField compact :label="t('scripts.runtimeName')">
            <AppInput
              :model-value="form.name"
              :disabled="busy"
              @update:model-value="form.name = $event"
            />
          </AppField>
        </div>
        <AppField
          compact
          :label="t('scripts.runtimeProgram')"
          :hint="t('scripts.runtimeProgramHint')"
        >
          <div class="row">
            <AppInput
              :model-value="form.program"
              :disabled="busy || probing"
              spellcheck="false"
              @update:model-value="setCommand({ program: $event })"
            />
            <AppButton
              variant="ghost"
              class="shrink"
              :disabled="busy || probing"
              @click="pickProgram"
            >
              {{ t("scripts.browse") }}
            </AppButton>
          </div>
        </AppField>
        <AppField compact :label="t('scripts.runtimeArgs')" :tip="t('scripts.runtimeArgsHint')">
          <AppInput
            :model-value="form.args"
            :disabled="busy || probing"
            spellcheck="false"
            @update:model-value="setCommand({ args: $event })"
          />
        </AppField>
        <label class="check">
          <input v-model="form.isDefault" type="checkbox" :disabled="busy" />
          {{ t("scripts.runtimeIsDefault") }}
        </label>

        <p v-if="probeVersion" class="ok" role="status">
          {{ t("scripts.runtimeProbeOk", { version: probeVersion }) }}
        </p>
      </form>

      <template #actions>
        <div class="form-footer">
          <p v-if="formError" class="field-error" role="alert">{{ formError }}</p>
          <div class="form-buttons">
            <AppButton variant="ghost" type="button" :disabled="busy || probing" @click="onProbe">
              {{ probing ? t("scripts.runtimeTesting") : t("scripts.runtimeTest") }}
            </AppButton>
            <AppButton variant="ghost" type="button" :disabled="busy" @click="closeForm">
              {{ t("common.cancel") }}
            </AppButton>
            <AppButton type="submit" form="runtime-form" :disabled="!canSave || probing">
              {{ t("scripts.save") }}
            </AppButton>
          </div>
        </div>
      </template>
    </AppConfirm>

    <div v-show="terminalExpanded" class="terminal-area">
      <div class="terminal-area-head">
        <h4>{{ t("terminal.tabTitle") }}</h4>
        <div class="actions">
          <AppButton variant="ghost" type="button" @click="popOutTerminals">
            {{ t("terminal.popOut") }}
          </AppButton>
          <AppButton variant="ghost" type="button" @click="terminalExpanded = false">
            {{ t("terminal.collapse") }}
          </AppButton>
        </div>
      </div>
      <div class="terminal-area-body">
        <TerminalTabs ref="terminalTabs" />
      </div>
    </div>

    <AppConfirm
      :open="deleteId != null"
      :title="t('scripts.runtimeDeleteTitle')"
      :message="
        deleting?.isDefault
          ? t('scripts.runtimeDeleteDefaultMessage', { name: deleting.name })
          : t('scripts.runtimeDeleteMessage', { name: deleting?.name ?? '' })
      "
      :confirm-label="t('scripts.runtimeDelete')"
      :cancel-label="t('common.cancel')"
      danger
      @confirm="confirmDelete"
      @cancel="deleteId = null"
    />
  </section>
</template>

<style scoped>
.section {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-4);
  border-radius: var(--radius);
  box-shadow: var(--glass-edge-shadow), var(--shadow-panel);
}

.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
}

.section h2,
.group h3 {
  margin: 0;
  color: var(--text);
  font-weight: var(--font-weight-title);
}

.section h2 {
  font-size: var(--text-base);
  font-weight: var(--font-weight-title);
}

.group h3 {
  font-size: var(--text-md);
}

.group {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
}

.hint,
.empty {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text-muted);
}

.item {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  flex-wrap: wrap;
  padding: var(--space-2);
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
}

.item-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.item-name {
  font-size: var(--text-sm);
  font-weight: 600;
}

.item-meta {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.tag {
  margin-left: var(--space-1);
  padding: 0 5px;
  border-radius: var(--radius);
  color: var(--accent-text);
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  font-size: var(--text-xs, 12px);
  font-weight: 500;
}

.health {
  margin-left: var(--space-1);
  font-size: var(--text-xs, 12px);
  font-weight: 500;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  max-width: 60%;
}

.health.ok {
  color: var(--success);
}

.health.bad {
  color: var(--danger);
}

.detect {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  padding: var(--space-3);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  background: color-mix(in srgb, var(--paper) 42%, transparent);
}

.detect h3 {
  margin: 0;
  font-size: var(--text-md);
  color: var(--text);
}

.detect-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
}

.detect-row {
  align-items: flex-start;
}

.detect-main {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  flex: 1;
}

.detect-name {
  font-size: var(--text-sm);
  font-weight: 600;
}

.detect-path {
  font-size: var(--text-xs, 12px);
  color: var(--text-muted);
  font-family: var(--font-mono);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.detect .tag,
.detect .health {
  flex-shrink: 0;
  margin-left: 0;
}

.form-body {
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
}

/* 弹窗按钮区：提示在上，按钮靠右 */
.form-footer {
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  width: 100%;
}

.form-buttons {
  display: flex;
  justify-content: flex-end;
  gap: var(--space-2);
}

.field-error {
  margin: 0;
  /* 出错原文可能很长：限高滚动，别把表单挤没 */
  max-height: 6em;
  overflow: auto;
  font-size: var(--text-sm);
  color: var(--danger);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
  gap: var(--space-3);
}

.row {
  display: flex;
  gap: var(--space-2);
  align-items: center;
}

.row > :deep(.app-input) {
  flex: 1;
  min-width: 0;
}

.shrink {
  flex-shrink: 0;
}

.check {
  display: inline-flex;
  align-items: center;
  gap: var(--space-2);
  font-size: var(--text-sm);
  color: var(--text);
}

.ok {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--success);
}

.actions {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  flex-wrap: wrap;
}

/* 运行时终端展开区：v-show 保挂载（收起不销毁会话） */
.terminal-area {
  display: flex;
  flex-direction: column;
  background: color-mix(in srgb, var(--paper) 42%, transparent);
  border: 1px solid var(--glass-control-border);
  border-radius: var(--radius);
  overflow: hidden;
}

.terminal-area-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  padding: var(--space-1) var(--space-2);
  border-bottom: 1px solid var(--glass-control-border);
}

.terminal-area-head h4 {
  margin: 0;
  font-size: var(--text-sm);
  color: var(--text);
}

.terminal-area-body {
  height: 320px;
  min-height: 0;
}
</style>
