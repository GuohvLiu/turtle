<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { strings } from "@/i18n";

type BarState = "dot" | "bar" | "side";

type AppInfo = {
  product: string;
  version: string;
  platform: string;
  arch: string;
};

/// 窗口比胶囊多留的宽度：胶囊居中，左右各留一半，两边都不会被窗口边缘切到。
const SIDE_MARGIN = 16;

const text = strings;
const info = ref<AppInfo | null>(null);
const failure = ref("");
const state = ref<BarState>("bar");
const bar = ref<HTMLElement | null>(null);

let stopListening: UnlistenFn | null = null;
let collapseTimer: number | null = null;
let hovered = false;

/// 量出浮条的真实内容宽度。
///
/// 文案长度随语言变，中英文都靠这一步对齐窗口，不写死像素。
/// 逐个累加子元素宽度再补上间距与内边距，比让浏览器自己算稳。
function measured(): number {
  const box = bar.value;
  if (!box) return 0;

  const style = getComputedStyle(box);
  const gap = parseFloat(style.columnGap) || 0;
  const padding = (parseFloat(style.paddingLeft) || 0) + (parseFloat(style.paddingRight) || 0);
  const kids = Array.from(box.children) as HTMLElement[];

  const content =
    kids.reduce((sum, kid) => sum + Math.max(kid.getBoundingClientRect().width, kid.scrollWidth), 0) +
    gap * Math.max(kids.length - 1, 0);

  return Math.ceil(content + padding) + SIDE_MARGIN;
}

/// 等一帧，让刚改过的布局真正落到画面上。
function frame(): Promise<void> {
  return new Promise((done) => requestAnimationFrame(() => done()));
}

/// 把窗口尺寸收敛到内容上。
///
/// 换形态会改按钮数量，字数又随语言变，量一次不一定准；
/// 量、改、再量，差两像素以内就收手。
async function settle() {
  const want = measured();
  if (want <= 0) return;

  try {
    await invoke("set_bar_state", {
      state: state.value,
      content: want,
    });
  } catch (err) {
    failure.value = String(err);
    return;
  }

  await frame();

  const after = measured();
  if (after > 0 && Math.abs(after - want) > 2) {
    // 换形态后字号、按钮数变了，重量一次再摆。
    try {
      await invoke("set_bar_state", {
        state: state.value,
        content: after,
      });
    } catch (err) {
      failure.value = String(err);
    }
  }
}

async function goto(next: BarState) {
  if (state.value === next) return;

  state.value = next;
  await nextTick();
  await settle();
}

function enter() {
  hovered = true;
  hold();
}

function leave() {
  collapseLater();
  hovered = false;
}

function hold() {
  if (collapseTimer !== null) {
    window.clearTimeout(collapseTimer);
    collapseTimer = null;
  }
}

function collapseLater() {
  if (!hovered) return;

  hold();
  collapseTimer = window.setTimeout(() => {
    collapseTimer = null;
    if (!hovered) {
      void goto("dot");
    }
  }, 1200);
}

function onKey(event: KeyboardEvent) {
  if (event.key === "Escape") {
    hold();
    void getCurrentWindow().hide();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKey);

  try {
    info.value = await invoke<AppInfo>("app_info");
  } catch (err) {
    failure.value = String(err);
  }

  try {
    stopListening = await listen<string>("bar:state", (event) => {
      const next = event.payload as BarState;
      if (next === "dot" || next === "bar" || next === "side") {
        hovered = false;
        state.value = next;
        // 热键、托盘唤出时 Rust 先用记下的宽度摆好了，这里再校一次。
        if (next !== "dot") void settle();
      }
    });
  } catch (err) {
    failure.value = String(err);
  }

  // 首屏把窗口收敛一次，之后托盘、热键唤出都用记下的宽度。
  // 等字体落定再量，否则中文回退字体会让宽度差几个像素。
  await document.fonts.ready;
  await nextTick();
  await settle();
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKey);
  stopListening?.();
  hold();
});
</script>

<template>
  <div class="shell" :class="state">
    <button
      v-if="state === 'dot'"
      class="dot"
      type="button"
      :title="text.bar.expand"
      :aria-label="text.bar.expand"
      @mouseenter="goto('bar')"
      @click="goto('bar')"
    >
      <span class="seed" />
    </button>

    <div v-else ref="bar" class="bar" @mouseenter="enter" @mouseleave="leave">
      <span class="seed lit" />
      <span class="name">{{ text.app.name }}</span>
      <span v-if="info" class="meta">{{ info.version }} · {{ info.platform }} / {{ info.arch }}</span>
      <span v-else-if="failure" class="meta err" :title="failure">{{ text.bar.failed }}</span>
      <span v-else class="meta">{{ text.bar.connecting }}</span>

      <span class="tools">
        <button v-if="state === 'side'" class="tool" type="button" @click="goto('bar')">
          {{ text.bar.toBar }}
        </button>
        <template v-else>
          <button class="tool" type="button" @click="goto('side')">{{ text.bar.toSide }}</button>
          <button class="tool" type="button" @click="goto('dot')">{{ text.bar.collapse }}</button>
        </template>
      </span>
    </div>
  </div>
</template>

<style>
:root {
  --bg: #14171c;
  --fg: #e7ecf2;
  --muted: #8b95a4;
  --brand: #2fb27c;
}

html,
body,
#app {
  height: 100%;
  margin: 0;
  overflow: hidden;
}

body {
  background: transparent;
  font-family:
    system-ui,
    -apple-system,
    "Segoe UI",
    "Microsoft YaHei",
    sans-serif;
  -webkit-user-select: none;
  user-select: none;
  cursor: default;
}
</style>

<style scoped>
.shell {
  position: relative;
  display: flex;
  align-items: center;
  height: 100%;
  width: 100%;
}

.dot {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  cursor: pointer;
}

.seed {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  background: var(--brand);
  box-shadow: 0 0 10px var(--brand);
  transition: transform 120ms ease;
}

.dot:hover .seed {
  transform: scale(1.3);
}

.bar {
  position: absolute;
  left: 50%;
  top: 50%;
  width: max-content;
  transform: translate(-50%, -50%);
  display: flex;
  align-items: center;
  gap: 10px;
  height: 40px;
  padding: 0 8px 0 14px;
  border-radius: 20px;
  background: rgba(20, 23, 28, 0.92);
  box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.07);
  color: var(--fg);
  font-size: 13px;
  white-space: nowrap;
}

.seed.lit {
  flex: none;
  box-shadow: 0 0 8px var(--brand);
}

.name {
  flex: none;
  font-weight: 600;
  letter-spacing: 0.02em;
}

.meta {
  flex: none;
  color: var(--muted);
  font-size: 12px;
}

.err {
  color: #e06c6c;
}

.tools {
  flex: none;
  display: flex;
  gap: 2px;
  margin-left: auto;
}

.tool {
  padding: 4px 8px;
  border: 0;
  border-radius: 8px;
  background: transparent;
  color: var(--muted);
  font-size: 12px;
  cursor: pointer;
}

.tool:hover {
  background: rgba(47, 178, 124, 0.16);
  color: var(--fg);
}

/* 侧态：窗口 56 宽，高度跟着内容走，排好后整体转 90° */
.shell.side .bar {
  position: absolute;
  top: 50%;
  left: 50%;
  height: 40px;
  margin: 0;
  transform: translate(-50%, -50%) rotate(90deg);
}
</style>