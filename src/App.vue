<script setup lang="ts">
import { ref, computed, onMounted } from "vue";
import { invoke } from "@tauri-apps/api/core";

interface AppEntry {
  id: string;
  name: string;
  tagline: string;
  description: string;
  category: string;
  latest_version: string;
  download_url: string;
  changelog: string;
  accent_color: string;
  status_tag: string;
}

interface AppCardView {
  entry: AppEntry;
  installed: boolean;
  installed_version: string | null;
  update_available: boolean;
  binary_path: string;
}

const apps = ref<AppCardView[]>([]);
const selectedId = ref<string>("fluxwire");
const activeView = ref<"library" | "add" | "settings">("library");
const manifestUrl = ref("");
const statusMsg = ref("Готов к работе");
const busyAppId = ref<string | null>(null);

// Поля для добавления новой программы в каталог лаунчера
const newId = ref("");
const newName = ref("");
const newTagline = ref("");
const newDesc = ref("");
const newVersion = ref("0.1.0");
const newUrl = ref("");
const newColor = ref("#22d3ee");

const selectedApp = computed(() =>
  apps.value.find((a) => a.entry.id === selectedId.value) || apps.value[0] || null
);

async function refreshCatalog() {
  statusMsg.value = "Проверка каталога и обновлений...";
  try {
    apps.value = await invoke<AppCardView[]>("fetch_apps_catalog");
    if (apps.value.length > 0 && !apps.value.some((a) => a.entry.id === selectedId.value)) {
      selectedId.value = apps.value[0].entry.id;
    }
    statusMsg.value = "Каталог обновлён";
  } catch (e) {
    statusMsg.value = `Ошибка: ${e}`;
  }
}

async function handleLaunch(app: AppCardView) {
  try {
    statusMsg.value = await invoke<string>("launch_app", { appId: app.entry.id });
  } catch (e) {
    statusMsg.value = `${e}`;
  }
}

async function handleInstallOrUpdate(app: AppCardView) {
  busyAppId.value = app.entry.id;
  statusMsg.value = `Загрузка ${app.entry.name} v${app.entry.latest_version}...`;
  try {
    statusMsg.value = await invoke<string>("install_or_update_app", { entry: app.entry });
    await refreshCatalog();
  } catch (e) {
    statusMsg.value = `${e}`;
  } finally {
    busyAppId.value = null;
  }
}

async function saveHubSettings() {
  await invoke("save_hub_config", { manifestUrl: manifestUrl.value });
  await refreshCatalog();
  statusMsg.value = "Источник обновлений сохранён";
}

async function addNewProgram() {
  try {
    await invoke("add_custom_catalog_app", {
      id: newId.value,
      name: newName.value,
      tagline: newTagline.value,
      description: newDesc.value,
      latestVersion: newVersion.value,
      downloadUrl: newUrl.value,
      accentColor: newColor.value,
    });
    newId.value = "";
    newName.value = "";
    newTagline.value = "";
    newDesc.value = "";
    newUrl.value = "";
    activeView.value = "library";
    await refreshCatalog();
    statusMsg.value = "Программа добавлена в лаунчер";
  } catch (e) {
    statusMsg.value = `${e}`;
  }
}

async function openStreamLink(url: string) {
  try {
    await invoke("open_external_url", { url });
  } catch (e) {
    statusMsg.value = `Ошибка открытия ссылки: ${e}`;
  }
}

onMounted(async () => {
  const cfg = await invoke<{ manifest_url: string }>("get_hub_config");
  manifestUrl.value = cfg.manifest_url || "";
  await refreshCatalog();
});

const hubBusyId = ref<string | null>(null);
const confirmUninstallId = ref<string | null>(null);
let confirmUninstallTimer: ReturnType<typeof setTimeout> | null = null;

async function hubInstallAction(item: any) {
  if (!item?.id || hubBusyId.value) return;
  hubBusyId.value = item.id;
  confirmUninstallId.value = null;
  try {
    const url = item.download_url || item.download_url_linux || item.download_url_windows || "";
    await invoke<string>("hub_install_app", {
      appId: item.id,
      url,
      version: item.latest_version || "",
    });
    if ("installed" in item) item.installed = true;
    if ("installed_version" in item && item.latest_version) item.installed_version = item.latest_version;
  } catch (err) {
    console.error("Ошибка установки:", err);
  } finally {
    hubBusyId.value = null;
  }
}

async function hubUninstallAction(item: any) {
  if (!item?.id || hubBusyId.value) return;
  if (confirmUninstallId.value !== item.id) {
    confirmUninstallId.value = item.id;
    if (confirmUninstallTimer) clearTimeout(confirmUninstallTimer);
    confirmUninstallTimer = setTimeout(() => {
      if (confirmUninstallId.value === item.id) confirmUninstallId.value = null;
    }, 4000);
    return;
  }
  if (confirmUninstallTimer) clearTimeout(confirmUninstallTimer);
  confirmUninstallId.value = null;
  hubBusyId.value = item.id;
  try {
    await invoke<string>("uninstall_app", { appId: item.id });
    if ("installed" in item) item.installed = false;
    if ("installed_version" in item) item.installed_version = null;
  } catch (err) {
    console.error("Ошибка удаления:", err);
  } finally {
    hubBusyId.value = null;
  }
}
</script>

<template>
  <div class="hub-layout">
    <aside class="hub-sidebar">
      <div class="hub-brand">
        <span class="hub-logo">◈</span>
        <div>
          <div class="hub-title">MarkerLink Hub</div>
          <div class="hub-sub">Лаунчер и обновления</div>
        </div>
      </div>

      <nav class="hub-nav">
        <button :class="{ active: activeView === 'library' }" @click="activeView = 'library'">
          📦 Мои программы
        </button>
        <button :class="{ active: activeView === 'add' }" @click="activeView = 'add'">
          ➕ Добавить проект
        </button>
        <button :class="{ active: activeView === 'settings' }" @click="activeView = 'settings'">
          ⚙ Источник обновлений
        </button>
      </nav>

      <div class="app-list-title">Каталог ({{ apps.length }})</div>
      <div class="app-list">
        <button
          v-for="item in apps"
          :key="item.entry.id"
          class="app-list-item"
          :class="{ selected: selectedApp?.entry.id === item.entry.id }"
          @click="selectedId = item.entry.id; activeView = 'library'"
        >
          <span class="dot" :style="{ background: item.entry.accent_color }"></span>
          <div class="app-item-info">
            <div class="app-item-name">{{ item.entry.name }}</div>
            <div class="app-item-ver">
              {{ item.installed ? `v${item.installed_version}` : "Не установлено" }}
              <span v-if="item.update_available" class="badge-upd">UPD</span>
            </div>
          </div>
        </button>
      </div>

      <div class="hub-footer">
        <button @click="refreshCatalog" class="btn-refresh">🔄 Проверить обновления</button>
        <div class="hub-status">{{ statusMsg }}</div>
      </div>
    </aside>

    <main class="hub-main">
      <!-- Библиотека программ -->
      <div v-if="activeView === 'library' && selectedApp" class="hero-card" :style="{ '--accent': selectedApp.entry.accent_color }">
        <div class="hero-header">
          <div>
            <span class="cat-badge">{{ selectedApp.entry.category }}</span>
            <h1>{{ selectedApp.entry.name }}</h1>
            <p class="tagline">{{ selectedApp.entry.tagline }}</p>
          </div>
          <div class="ver-box">
            <div>Установлено: <b>{{ selectedApp.installed_version || "—" }}</b></div>
            <div>Актуальная: <b>{{ selectedApp.entry.latest_version }}</b></div>
          </div>
        </div>

        <p class="description">{{ selectedApp.entry.description }}</p>

        <div class="action-bar">
          <button
            v-if="selectedApp.installed"
            @click="handleLaunch(selectedApp)"
            class="btn-play"
          >
            ▶ Запустить {{ selectedApp.entry.name }}
          </button>
          <button
            type="button"
            class="hub-btn-install"
            :disabled="hubBusyId === selectedApp.entry.id || busyAppId === selectedApp.entry.id"
            @click="hubInstallAction(selectedApp)"
          >
            {{ hubBusyId === selectedApp.entry.id ? "⏳..." : (selectedApp.installed ? "🔄 Переустановить" : "⬇ Установить") }}
          </button>
          <button
            type="button"
            v-if="selectedApp.installed"
            class="hub-btn-uninstall"
            @click="hubUninstallAction(selectedApp)"
          >
            {{ confirmUninstallId === selectedApp.entry.id ? "Точно удалить?" : "🗑 Удалить" }}
          </button>

          <button
            v-if="!selectedApp.installed && selectedApp.entry.download_url"
            @click="handleInstallOrUpdate(selectedApp)"
            :disabled="busyAppId === selectedApp.entry.id"
            class="btn-play"
          >
            ⬇ Установить v{{ selectedApp.entry.latest_version }}
          </button>

          <button
            v-if="selectedApp.update_available"
            @click="handleInstallOrUpdate(selectedApp)"
            :disabled="busyAppId === selectedApp.entry.id"
            class="btn-update"
          >
            ⬆ Обновить до v{{ selectedApp.entry.latest_version }}
          </button>

          <span v-if="!selectedApp.installed && !selectedApp.entry.download_url" class="soon-note">
            Скоро выйдет — следите за обновлениями в каталоге
          </span>
        </div>

        <div class="changelog-box">
          <div class="cl-title">Что нового в v{{ selectedApp.entry.latest_version }}</div>
          <pre class="cl-text">{{ selectedApp.entry.changelog }}</pre>
          <div v-if="selectedApp.installed" class="bin-path">Путь: {{ selectedApp.binary_path }}</div>
        </div>
      </div>

      <!-- Добавление новой программы в лаунчер -->
      <div v-else-if="activeView === 'add'" class="panel-card">
        <h2>Добавить программу в лаунчер</h2>
        <p class="hint">Когда вы создадите новую программу, добавьте её сюда или в удалённый <code>catalog.json</code>.</p>
        <div class="form-grid">
          <label><span>ID (латиницей, без пробелов)</span><input v-model="newId" placeholder="например: flux-overlay-pro" /></label>
          <label><span>Название программы</span><input v-model="newName" placeholder="Например: FluxAudio" /></label>
          <label><span>Краткий слоган</span><input v-model="newTagline" placeholder="Утилита для..." /></label>
          <label><span>Версия</span><input v-model="newVersion" placeholder="0.1.0" /></label>
          <label class="full"><span>Прямая ссылка на бинарник (Linux x86_64)</span><input v-model="newUrl" placeholder="https://github.com/.../releases/latest/download/app" /></label>
          <label class="full"><span>Описание</span><textarea v-model="newDesc" rows="3" placeholder="Что делает программа..."></textarea></label>
        </div>
        <button @click="addNewProgram" class="btn-play" style="margin-top: 12px">Сохранить в каталог</button>
      </div>

      <!-- Настройки удалённого репозитория обновлений -->
      <div v-else-if="activeView === 'settings'" class="panel-card">
        <h2>Сервер обновлений (catalog.json)</h2>
        <p class="hint">
          Укажите ссылку на <code>catalog.json</code> (например, из вашего репозитория GitHub). При каждом запуске лаунчер будет проверять новые версии всех ваших программ и предлагать обновление в один клик.
        </p>
        <label class="full" style="margin-top: 12px; display: flex; flex-direction: column; gap: 6px;">
          <span>URL манифеста каталога:</span>
          <input v-model="manifestUrl" placeholder="https://raw.githubusercontent.com/username/hub/main/catalog.json" />
        </label>
        <button @click="saveHubSettings" class="btn-play" style="margin-top: 12px">Сохранить и проверить</button>
      </div>

      <section class="thanks-card">
        <div class="thanks-head">
          <span class="thanks-icon">❤️</span>
          <div>
            <h3>Спасибо за использование MarkerLink Hub!</h3>
            <p>
              Ваша поддержка, обратная связь и активность помогают развивать FluxWire и создавать новые проекты.
              Заглядывайте на стримы:
            </p>
          </div>
        </div>
        <div class="stream-links">
          <button
            type="button"
            class="btn-stream btn-vk"
            @click="openStreamLink('https://live.vkvideo.ru/markerlink')"
          >
            📺 VK Video Live — markerlink
          </button>
          <button
            type="button"
            class="btn-stream btn-twitch"
            @click="openStreamLink('https://www.twitch.tv/marker1ink')"
          >
            🎮 Twitch — marker1ink
          </button>
        </div>
      </section>
    </main>
  </div>
</template>

<style>
:root { color-scheme: dark; }
* { box-sizing: border-box; margin: 0; padding: 0; }
body { background: #090b10; color: #e2e8f0; font-family: 'Inter', 'Segoe UI', sans-serif; overflow: hidden; }

.hub-layout { display: flex; height: 100vh; width: 100vw; }
.hub-sidebar {
  width: 280px; background: #10131c; border-right: 1px solid #1e2433;
  display: flex; flex-direction: column; padding: 16px; gap: 14px;
}
.hub-brand { display: flex; align-items: center; gap: 10px; }
.hub-logo { font-size: 1.7rem; color: #38bdf8; }
.hub-title { font-weight: 800; font-size: 1.05rem; color: #f8fafc; }
.hub-sub { font-size: 0.72rem; color: #64748b; }

.hub-nav { display: flex; flex-direction: column; gap: 4px; }
.hub-nav button {
  background: transparent; color: #94a3b8; border: none; text-align: left;
  padding: 8px 10px; border-radius: 7px; font-size: 0.84rem; font-weight: 600; cursor: pointer;
}
.hub-nav button:hover { background: #171c28; color: #e2e8f0; }
.hub-nav button.active { background: #1e293b; color: #38bdf8; }

.app-list-title { font-size: 0.7rem; text-transform: uppercase; color: #64748b; font-weight: 700; }
.app-list { flex: 1; overflow-y: auto; display: flex; flex-direction: column; gap: 6px; }
.app-list-item {
  display: flex; align-items: center; gap: 10px; background: #141824;
  border: 1px solid #1f2636; padding: 9px 11px; border-radius: 8px;
  cursor: pointer; text-align: left; color: #e2e8f0;
}
.app-list-item.selected { border-color: #38bdf8; background: #182032; }
.dot { width: 10px; height: 10px; border-radius: 50%; flex-shrink: 0; }
.app-item-name { font-weight: 700; font-size: 0.88rem; }
.app-item-ver { font-size: 0.74rem; color: #94a3b8; display: flex; align-items: center; gap: 6px; }
.badge-upd { background: #10b981; color: #052e16; font-weight: 800; font-size: 0.65rem; padding: 1px 5px; border-radius: 4px; }

.hub-footer { display: flex; flex-direction: column; gap: 6px; }
.btn-refresh {
  background: #1e293b; color: #e2e8f0; border: 1px solid #334155;
  padding: 8px; border-radius: 7px; font-size: 0.8rem; font-weight: 600; cursor: pointer;
}
.btn-refresh:hover { background: #334155; }
.hub-status { font-size: 0.72rem; color: #38bdf8; line-height: 1.3; }

.hub-main { flex: 1; padding: 28px; overflow-y: auto; background: radial-gradient(circle at top right, #131b2e, #090b10 65%); }
.hero-card, .panel-card {
  background: #10131c; border: 1px solid #1e2433; border-radius: 14px;
  padding: 26px; max-width: 720px; display: flex; flex-direction: column; gap: 18px;
}
.hero-header { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
.cat-badge {
  display: inline-block; font-size: 0.72rem; font-weight: 700; text-transform: uppercase;
  color: var(--accent, #38bdf8); background: rgba(56, 189, 248, 0.12);
  padding: 3px 8px; border-radius: 5px; margin-bottom: 6px;
}
h1 { font-size: 1.9rem; font-weight: 800; color: #f8fafc; }
.tagline { color: #94a3b8; font-size: 0.95rem; margin-top: 4px; }
.ver-box {
  background: #090b10; border: 1px solid #1e2433; padding: 10px 14px;
  border-radius: 8px; font-size: 0.8rem; color: #94a3b8; display: flex; flex-direction: column; gap: 4px;
}
.ver-box b { color: #f8fafc; }
.description { color: #cbd5e1; line-height: 1.6; font-size: 0.92rem; }

.action-bar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
.btn-play {
  background: var(--accent, #38bdf8); color: #060911; border: none;
  padding: 11px 22px; border-radius: 8px; font-weight: 800; font-size: 0.92rem; cursor: pointer;
}
.btn-play:hover { filter: brightness(1.08); }
.btn-update {
  background: #10b981; color: #052e16; border: none;
  padding: 11px 20px; border-radius: 8px; font-weight: 800; font-size: 0.92rem; cursor: pointer;
}
.soon-note { color: #94a3b8; font-size: 0.85rem; font-style: italic; }

.changelog-box { background: #090b10; border: 1px solid #1e2433; border-radius: 10px; padding: 14px; }
.cl-title { font-size: 0.78rem; text-transform: uppercase; color: #64748b; font-weight: 700; margin-bottom: 8px; }
.cl-text { font-family: inherit; font-size: 0.86rem; color: #cbd5e1; white-space: pre-wrap; line-height: 1.5; }
.bin-path { margin-top: 10px; font-size: 0.72rem; color: #475569; }

.hint { color: #94a3b8; font-size: 0.85rem; line-height: 1.4; }
.form-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
.form-grid label { display: flex; flex-direction: column; gap: 4px; font-size: 0.78rem; color: #cbd5e1; }
.form-grid label.full { grid-column: 1 / -1; }
input, textarea {
  background: #090b10; border: 1px solid #262e40; color: #f8fafc;
  padding: 8px 10px; border-radius: 7px; font-size: 0.85rem; outline: none;
}

.thanks-card {
  margin-top: 18px;
  max-width: 720px;
  background: linear-gradient(135deg, rgba(16, 19, 28, 0.96), rgba(18, 28, 48, 0.92));
  border: 1px solid #24324d;
  border-radius: 14px;
  padding: 18px 22px;
  display: flex;
  flex-direction: column;
  gap: 14px;
}
.thanks-head {
  display: flex;
  align-items: flex-start;
  gap: 12px;
}
.thanks-icon {
  font-size: 1.4rem;
  line-height: 1.2;
}
.thanks-head h3 {
  font-size: 1rem;
  font-weight: 800;
  color: #f8fafc;
  margin-bottom: 4px;
}
.thanks-head p {
  font-size: 0.84rem;
  color: #94a3b8;
  line-height: 1.45;
}
.stream-links {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}
.btn-stream {
  border: none;
  padding: 9px 15px;
  border-radius: 8px;
  font-size: 0.84rem;
  font-weight: 700;
  color: #ffffff;
  cursor: pointer;
  transition: filter 0.15s ease, transform 0.12s ease;
}
.btn-stream:hover {
  filter: brightness(1.12);
  transform: translateY(-1px);
}
.btn-vk {
  background: #0077ff;
}
.btn-twitch {
  background: #9146ff;
}
</style>
