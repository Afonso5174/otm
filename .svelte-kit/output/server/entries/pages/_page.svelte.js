import { d as get_store_value, c as create_ssr_component, e as escape, b as add_attribute, v as validate_component, s as subscribe, f as each } from "../../chunks/ssr.js";
import { invoke } from "@tauri-apps/api/core";
import { d as derived, w as writable } from "../../chunks/index.js";
import { s as session } from "../../chunks/licenseStore.js";
const systemStatus = writable({
  cpu_usage: 0,
  memory_usage: 0,
  memory_total: 0,
  disk_usage: "0.0 / 0.0 GB",
  uptime: "0d 0h 0m"
});
const boosterState = writable({
  is_boosting: false,
  auto_boost: true,
  auto_boost_game: null,
  auto_paused_for: null,
  freed_memory_mb: 0,
  auto_purge: true,
  purge_threshold_mb: 2048,
  disabled_services: [],
  suspended_processes: []
});
const gameProfiles = writable([]);
const detectedGames = writable([]);
const serviceStatus = writable([]);
const optimizations = writable([]);
derived(optimizations, ($items) => ({
  total: $items.length,
  applied: $items.filter((item) => item.applied).length
}));
const registryStatus = writable({
  TcpNoDelay: false,
  TcpAckFrequency: false,
  Win32PrioritySeparation: false
});
derived(systemStatus, ($s) => {
  if ($s.memory_total === 0) return 0;
  return $s.memory_usage / $s.memory_total * 100;
});
derived(boosterState, ($b) => $b.is_boosting);
derived(boosterState, ($b) => $b.disabled_services.length);
const actionHistory = [];
function log(action, msg) {
  actionHistory.push(`[${(/* @__PURE__ */ new Date()).toLocaleTimeString()}] ${action}: ${String(msg)}`);
}
async function refreshRegistry() {
  const status = await invoke("get_registry_status");
  registryStatus.set({
    TcpNoDelay: !!status.TcpNoDelay,
    TcpAckFrequency: !!status.TcpAckFrequency,
    Win32PrioritySeparation: !!status.Win32PrioritySeparation
  });
}
async function refreshServices() {
  const s = await invoke("get_services_status");
  serviceStatus.set(s);
  return s;
}
const actions = {
  async fetchSystemStatus() {
    try {
      const status = await invoke("get_system_status");
      systemStatus.set(status);
    } catch (e) {
      console.error("Failed to fetch system status:", e);
    }
  },
  async refreshBoosterStatus() {
    try {
      const state = await invoke("get_booster_status");
      boosterState.set(state);
    } catch (e) {
      console.error("Failed to fetch booster status:", e);
    }
  },
  async startBooster() {
    const result = await invoke("start_game_booster");
    await actions.refreshBoosterStatus();
    log("START_BOOSTER", result);
    return result;
  },
  async stopBooster() {
    const result = await invoke("stop_game_booster");
    await actions.refreshBoosterStatus();
    log("STOP_BOOSTER", result);
    return result;
  },
  async setAutoBoost(enabled) {
    try {
      const result = await invoke("set_auto_boost", { enabled });
      await actions.refreshBoosterStatus();
      log("AUTO_BOOST", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async freeMemoryNow() {
    try {
      const result = await invoke("free_memory_now");
      await actions.refreshBoosterStatus();
      log("FREE_MEMORY", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async setAutoPurge(enabled, thresholdMb) {
    try {
      const result = await invoke("set_auto_purge", { enabled, thresholdMb });
      await actions.refreshBoosterStatus();
      log("AUTO_PURGE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async createRestorePoint() {
    try {
      const result = await invoke("create_restore_point");
      log("RESTORE_POINT", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async exportProfile() {
    try {
      const result = await invoke("export_profile");
      log("EXPORT_PROFILE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async importProfile(json) {
    try {
      const result = await invoke("import_profile", { json });
      await actions.loadOptimizations();
      await actions.refreshBoosterStatus();
      log("IMPORT_PROFILE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async loadCustomWhitelist() {
    try {
      return await invoke("get_custom_whitelist");
    } catch (e) {
      console.error("Failed to load whitelist:", e);
      return [];
    }
  },
  async addCustomWhitelist(entry) {
    const list = await invoke("add_custom_whitelist", { entry });
    log("WHITELIST_ADD", entry);
    return list;
  },
  async removeCustomWhitelist(entry) {
    const list = await invoke("remove_custom_whitelist", { entry });
    log("WHITELIST_REMOVE", entry);
    return list;
  },
  async getCpuTopology() {
    try {
      return await invoke("get_cpu_topology");
    } catch (e) {
      console.error("Failed to load CPU topology:", e);
      return null;
    }
  },
  async getPowerStatus() {
    try {
      return await invoke("get_power_status");
    } catch (e) {
      console.error("Failed to load power status:", e);
      return null;
    }
  },
  async applyUltimatePerformance() {
    try {
      const result = await invoke("apply_ultimate_performance_plan");
      log("POWER_PLAN", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async disableUsbSuspend() {
    try {
      const result = await invoke("disable_usb_selective_suspend");
      log("USB_SUSPEND", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async restorePowerDefaults() {
    try {
      const result = await invoke("restore_power_defaults");
      log("POWER_RESTORE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async testNetworkLatency() {
    return await invoke("test_network_latency");
  },
  async setDnsProvider(provider) {
    try {
      const result = await invoke("set_dns_provider", { provider });
      log("DNS_SWITCH", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async toggleBooster() {
    const current = get_store_value(boosterState);
    return current.is_boosting ? actions.stopBooster() : actions.startBooster();
  },
  async loadGameProfiles() {
    try {
      const profiles = await invoke("get_game_profiles");
      gameProfiles.set(profiles);
    } catch (e) {
      console.error("Failed to load game profiles:", e);
    }
  },
  async detectGames() {
    const result = await invoke("detect_running_games");
    detectedGames.set(result.games);
    log("DETECT_GAMES", result.games.join(", "));
    return result.games.length > 0 ? `Detetados: ${result.games.join(", ")}` : "Nenhum jogo detetado em execução.";
  },
  async loadRegistryStatus() {
    try {
      await refreshRegistry();
    } catch (e) {
      console.error(e);
    }
  },
  async loadServicesStatus() {
    try {
      await refreshServices();
    } catch (e) {
      console.error(e);
    }
  },
  async loadOptimizations() {
    try {
      const items = await invoke("get_optimizations");
      optimizations.set(items);
    } catch (e) {
      console.error("Failed to load optimizations:", e);
    }
  },
  async applyOptimization(id) {
    let result;
    try {
      result = await invoke("apply_optimization", { id });
    } catch (e) {
      result = `Falhou: ${e}`;
    }
    await actions.loadOptimizations();
    log("APPLY_OPTIMIZATION", result);
    return result;
  },
  async revertOptimization(id) {
    let result;
    try {
      result = await invoke("revert_optimization", { id });
    } catch (e) {
      result = `Falhou: ${e}`;
    }
    await actions.loadOptimizations();
    log("REVERT_OPTIMIZATION", result);
    return result;
  },
  async applyOptimizationGroup(category) {
    let result;
    try {
      result = await invoke("apply_optimization_group", { category });
    } catch (e) {
      result = `Falhou: ${e}`;
    }
    await actions.loadOptimizations();
    log("APPLY_GROUP", result);
    return result;
  },
  async revertOptimizationGroup(category) {
    let result;
    try {
      result = await invoke("revert_optimization_group", { category });
    } catch (e) {
      result = `Falhou: ${e}`;
    }
    await actions.loadOptimizations();
    log("REVERT_GROUP", result);
    return result;
  },
  async applyRegistryOptimizations() {
    try {
      const result = await invoke("apply_registry_optimizations");
      await refreshRegistry();
      log("REGISTRY_OPTIMIZE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async resetRegistryOptimizations() {
    try {
      const result = await invoke("reset_registry_optimizations");
      await refreshRegistry();
      log("REGISTRY_RESET", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async cleanCache() {
    try {
      const result = await invoke("clean_cache");
      log("CLEAN_CACHE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async toggleServices(disabled) {
    try {
      const names = await invoke("toggle_services", { disable: disabled });
      await refreshServices();
      const msg = disabled ? `Desativados: ${names.join(", ")}` : `Reativados: ${names.join(", ")}`;
      log("TOGGLE_SERVICES", msg);
      return msg;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async toggleService(name, disable) {
    try {
      await invoke("toggle_service", { name, disable });
      await refreshServices();
      const msg = disable ? `Desativado: ${name}` : `Reativado: ${name}`;
      log("TOGGLE_SERVICE", msg);
      return msg;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async applyGameProfile(profile, affinityMode, affinityCores) {
    try {
      const result = await invoke("apply_game_profile", {
        profileName: profile.name,
        affinityMode: affinityMode ?? profile.affinity_mode ?? "all",
        affinityCores: affinityCores ?? profile.affinity_cores ?? []
      });
      log("GAME_PROFILE", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  },
  async revertGameProfile(profile) {
    try {
      const result = await invoke("revert_game_profile", { profileName: profile.name });
      log("GAME_REVERT", result);
      return result;
    } catch (e) {
      return `Falhou: ${e}`;
    }
  }
};
const Sparkline = create_ssr_component(($$result, $$props, $$bindings, slots) => {
  let data;
  let peak;
  let top;
  let points;
  let line;
  let area;
  let last;
  let { values = [] } = $$props;
  let { capacity = 60 } = $$props;
  let { height = 44 } = $$props;
  let { width = 300 } = $$props;
  let { color = "#22d3ee" } = $$props;
  let { max = 100 } = $$props;
  let { autoScale = true } = $$props;
  if ($$props.values === void 0 && $$bindings.values && values !== void 0) $$bindings.values(values);
  if ($$props.capacity === void 0 && $$bindings.capacity && capacity !== void 0) $$bindings.capacity(capacity);
  if ($$props.height === void 0 && $$bindings.height && height !== void 0) $$bindings.height(height);
  if ($$props.width === void 0 && $$bindings.width && width !== void 0) $$bindings.width(width);
  if ($$props.color === void 0 && $$bindings.color && color !== void 0) $$bindings.color(color);
  if ($$props.max === void 0 && $$bindings.max && max !== void 0) $$bindings.max(max);
  if ($$props.autoScale === void 0 && $$bindings.autoScale && autoScale !== void 0) $$bindings.autoScale(autoScale);
  data = values.slice(-capacity);
  peak = data.length ? Math.max(...data) : 0;
  top = autoScale ? Math.max(10, Math.ceil(peak / 10) * 10) : max;
  points = data.map((value, index) => {
    const x = capacity > 1 ? index / (capacity - 1) * width : 0;
    const ratio = Math.max(0, Math.min(top, value)) / top;
    const y = height - ratio * (height - 2) - 1;
    return [x, y];
  });
  line = points.map(([x, y], index) => `${index === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`).join(" ");
  area = points.length > 1 && points[points.length - 1] ? `${line} L${points[points.length - 1][0].toFixed(1)},${height} L0,${height} Z` : "";
  last = points.length ? points[points.length - 1] : null;
  return `<svg viewBox="${"0 0 " + escape(width, true) + " " + escape(height, true)}" preserveAspectRatio="none" class="w-full block" style="${"height: " + escape(height, true) + "px"}" role="img" aria-label="${"Histórico dos últimos " + escape(capacity, true) + " segundos"}"><line x1="0"${add_attribute("y1", height - 0.5, 0)}${add_attribute("x2", width, 0)}${add_attribute("y2", height - 0.5, 0)} stroke="currentColor" stroke-opacity="0.12"></line>${area ? `<path${add_attribute("d", area, 0)}${add_attribute("fill", color, 0)} fill-opacity="0.12"></path>` : ``}${line ? `<path${add_attribute("d", line, 0)} fill="none"${add_attribute("stroke", color, 0)} stroke-width="1.6" stroke-linejoin="round" stroke-linecap="round" vector-effect="non-scaling-stroke"></path>` : ``}${last ? `<circle${add_attribute("cx", last[0], 0)}${add_attribute("cy", last[1], 0)} r="2.5"${add_attribute("fill", color, 0)}></circle>` : ``}</svg>`;
});
const StatusCard = create_ssr_component(($$result, $$props, $$bindings, slots) => {
  let safeProgress;
  let { label } = $$props;
  let { value } = $$props;
  let { icon = "📊" } = $$props;
  let { color = "blue" } = $$props;
  let { progress = void 0 } = $$props;
  let { history = void 0 } = $$props;
  let { historyMax = 100 } = $$props;
  let { historyCapacity = 60 } = $$props;
  let { hint = "" } = $$props;
  const colorClasses = {
    green: "from-emerald-400 to-emerald-600",
    yellow: "from-amber-400 to-amber-600",
    red: "from-rose-400 to-rose-600",
    blue: "from-cyan-400 to-cyan-600"
  };
  const colorHex = {
    green: "#34d399",
    yellow: "#fbbf24",
    red: "#fb7185",
    blue: "#22d3ee"
  };
  if ($$props.label === void 0 && $$bindings.label && label !== void 0) $$bindings.label(label);
  if ($$props.value === void 0 && $$bindings.value && value !== void 0) $$bindings.value(value);
  if ($$props.icon === void 0 && $$bindings.icon && icon !== void 0) $$bindings.icon(icon);
  if ($$props.color === void 0 && $$bindings.color && color !== void 0) $$bindings.color(color);
  if ($$props.progress === void 0 && $$bindings.progress && progress !== void 0) $$bindings.progress(progress);
  if ($$props.history === void 0 && $$bindings.history && history !== void 0) $$bindings.history(history);
  if ($$props.historyMax === void 0 && $$bindings.historyMax && historyMax !== void 0) $$bindings.historyMax(historyMax);
  if ($$props.historyCapacity === void 0 && $$bindings.historyCapacity && historyCapacity !== void 0) $$bindings.historyCapacity(historyCapacity);
  if ($$props.hint === void 0 && $$bindings.hint && hint !== void 0) $$bindings.hint(hint);
  safeProgress = Math.max(0, Math.min(100, progress ?? 0));
  return `<div class="bg-slate-800/60 rounded-xl p-4 border border-slate-700/50"><div class="flex items-center justify-between mb-3"><div class="text-slate-400 text-sm flex items-center gap-2"><span>${escape(icon)}</span> <span>${escape(label)}</span></div> <div class="text-right"><div class="text-2xl font-bold text-white">${escape(value)}</div> ${hint ? `<div class="text-[10px] text-slate-500 font-medium">${escape(hint)}</div>` : ``}</div></div> ${history && history.length > 1 ? `<div class="mb-3">${validate_component(Sparkline, "Sparkline").$$render(
    $$result,
    {
      values: history,
      capacity: historyCapacity,
      max: historyMax,
      color: colorHex[color]
    },
    {},
    {}
  )} <div class="flex items-center justify-between text-[9px] text-slate-600 mt-1"><span>last ${escape(historyCapacity)}s</span> <span>peak ${escape(Math.round(Math.max(...history)))}%</span></div></div>` : ``} ${progress !== void 0 ? `<div class="h-2 bg-slate-700 rounded-full overflow-hidden"><div class="${"h-full bg-gradient-to-r transition-all duration-500 ease-out rounded-full " + escape(colorClasses[color], true)}" style="${"width: " + escape(safeProgress, true) + "%"}"></div></div>` : ``}</div>`;
});
const css$1 = {
  code: ".compact.svelte-i5zndo{min-width:280px}",
  map: `{"version":3,"file":"SectionCard.svelte","sources":["SectionCard.svelte"],"sourcesContent":["<script lang=\\"ts\\">export let title;\\nexport let icon = \\"\\\\u{1F527}\\";\\nexport let active = false;\\nexport let compact = false;\\nexport let collapsible = false;\\nlet isCollapsed = false;\\n<\/script>\\n\\n<div class=\\"relative {compact ? 'compact' : ''} rounded-xl bg-slate-800/60 backdrop-blur-sm border border-slate-700/50 overflow-hidden\\">\\n\\t<div class=\\"absolute top-0 left-0 right-0 h-1 bg-gradient-to-r from-cyan-500 to-purple-500 opacity-0 transition-opacity duration-300 {active ? 'opacity-100' : 'opacity-0'}\\"></div>\\n\\n\\t<div class=\\"p-4 {compact ? 'p-3' : 'p-5'}\\">\\n\\t\\t{#if collapsible}\\n\\t\\t\\t<button\\n\\t\\t\\t\\ton:click={() => isCollapsed = !isCollapsed}\\n\\t\\t\\t\\tclass=\\"flex items-center gap-2 mb-3 hover:text-cyan-400 transition-colors\\"\\n\\t\\t\\t>\\n\\t\\t\\t\\t<span class=\\"text-2xl {compact ? 'text-lg' : ''}\\">{icon}</span>\\n\\t\\t\\t\\t<h3 class=\\"text-lg font-semibold text-white {compact ? 'text-sm' : ''}\\">{title}</h3>\\n\\t\\t\\t\\t<span class=\\"text-xs text-slate-400\\">{isCollapsed ? '▼' : '▶'}</span>\\n\\t\\t\\t</button>\\n\\t\\t\\t{#if !isCollapsed}\\n\\t\\t\\t\\t<slot />\\n\\t\\t\\t{/if}\\n\\t\\t{:else}\\n\\t\\t\\t<div class=\\"flex items-center gap-3 mb-3\\">\\n\\t\\t\\t\\t<span class=\\"text-2xl {compact ? 'text-lg' : ''}\\">{icon}</span>\\n\\t\\t\\t\\t<h3 class=\\"text-lg font-semibold text-white {compact ? 'text-sm' : ''}\\">{title}</h3>\\n\\t\\t\\t</div>\\n\\t\\t\\t<slot />\\n\\t\\t{/if}\\n\\t</div>\\n</div>\\n\\n<style>\\n\\t.compact {\\n\\t\\tmin-width: 280px;\\n\\t}\\n</style>"],"names":[],"mappings":"AAmCC,sBAAS,CACR,SAAS,CAAE,KACZ"}`
};
const SectionCard = create_ssr_component(($$result, $$props, $$bindings, slots) => {
  let { title } = $$props;
  let { icon = "🔧" } = $$props;
  let { active = false } = $$props;
  let { compact = false } = $$props;
  let { collapsible = false } = $$props;
  if ($$props.title === void 0 && $$bindings.title && title !== void 0) $$bindings.title(title);
  if ($$props.icon === void 0 && $$bindings.icon && icon !== void 0) $$bindings.icon(icon);
  if ($$props.active === void 0 && $$bindings.active && active !== void 0) $$bindings.active(active);
  if ($$props.compact === void 0 && $$bindings.compact && compact !== void 0) $$bindings.compact(compact);
  if ($$props.collapsible === void 0 && $$bindings.collapsible && collapsible !== void 0) $$bindings.collapsible(collapsible);
  $$result.css.add(css$1);
  return `<div class="${"relative " + escape(compact ? "compact" : "", true) + " rounded-xl bg-slate-800/60 backdrop-blur-sm border border-slate-700/50 overflow-hidden svelte-i5zndo"}"><div class="${"absolute top-0 left-0 right-0 h-1 bg-gradient-to-r from-cyan-500 to-purple-500 opacity-0 transition-opacity duration-300 " + escape(active ? "opacity-100" : "opacity-0", true)}"></div> <div class="${"p-4 " + escape(compact ? "p-3" : "p-5", true)}">${collapsible ? `<button class="flex items-center gap-2 mb-3 hover:text-cyan-400 transition-colors"><span class="${"text-2xl " + escape(compact ? "text-lg" : "", true)}">${escape(icon)}</span> <h3 class="${"text-lg font-semibold text-white " + escape(compact ? "text-sm" : "", true)}">${escape(title)}</h3> <span class="text-xs text-slate-400">${escape("▶")}</span></button> ${`${slots.default ? slots.default({}) : ``}`}` : `<div class="flex items-center gap-3 mb-3"><span class="${"text-2xl " + escape(compact ? "text-lg" : "", true)}">${escape(icon)}</span> <h3 class="${"text-lg font-semibold text-white " + escape(compact ? "text-sm" : "", true)}">${escape(title)}</h3></div> ${slots.default ? slots.default({}) : ``}`}</div> </div>`;
});
const ToggleSwitch = create_ssr_component(($$result, $$props, $$bindings, slots) => {
  let { checked = false } = $$props;
  let { disabled = false } = $$props;
  let { labelOn = "On" } = $$props;
  let { labelOff = "Off" } = $$props;
  let { onEvent = () => {
  } } = $$props;
  if ($$props.checked === void 0 && $$bindings.checked && checked !== void 0) $$bindings.checked(checked);
  if ($$props.disabled === void 0 && $$bindings.disabled && disabled !== void 0) $$bindings.disabled(disabled);
  if ($$props.labelOn === void 0 && $$bindings.labelOn && labelOn !== void 0) $$bindings.labelOn(labelOn);
  if ($$props.labelOff === void 0 && $$bindings.labelOff && labelOff !== void 0) $$bindings.labelOff(labelOff);
  if ($$props.onEvent === void 0 && $$bindings.onEvent && onEvent !== void 0) $$bindings.onEvent(onEvent);
  return `<button type="button" role="switch"${add_attribute("aria-checked", checked, 0)} ${disabled ? "disabled" : ""} class="inline-flex items-center gap-3 cursor-pointer select-none disabled:opacity-50 disabled:cursor-not-allowed"><span class="text-sm text-slate-400">${escape(checked ? labelOn : labelOff)}</span> <span class="${"relative inline-flex h-7 w-14 items-center rounded-full transition-colors duration-300 " + escape(checked ? "bg-cyan-600" : "bg-slate-600/70", true)}"><span class="${"inline-block h-6 w-6 transform rounded-full bg-white shadow transition-transform duration-300 " + escape(checked ? "translate-x-6" : "translate-x-1", true)}"></span></span></button>`;
});
const css = {
  code: "body{background:#020617;-webkit-user-select:none;-moz-user-select:none;user-select:none}.svelte-rrobva::-webkit-scrollbar{width:6px}.svelte-rrobva::-webkit-scrollbar-track{background:transparent}.svelte-rrobva::-webkit-scrollbar-thumb{background:rgba(51, 65, 85, 0.4);border-radius:10px}.svelte-rrobva::-webkit-scrollbar-thumb:hover{background:rgba(148, 163, 184, 0.4)}",
  map: `{"version":3,"file":"+page.svelte","sources":["+page.svelte"],"sourcesContent":["<script lang=\\"ts\\">import { onMount } from \\"svelte\\";\\nimport { invoke } from \\"@tauri-apps/api/core\\";\\nimport { systemStatus, boosterState, gameProfiles, detectedGames, optimizations, actions } from \\"../lib/stores/appStore\\";\\nimport { session, authActions } from \\"../lib/stores/licenseStore\\";\\nimport StatusCard from \\"../lib/components/StatusCard.svelte\\";\\nimport SectionCard from \\"../lib/components/SectionCard.svelte\\";\\nimport ToggleSwitch from \\"../lib/components/ToggleSwitch.svelte\\";\\nlet status;\\nlet booster;\\nlet profiles;\\nlet busy = \\"\\";\\nlet message = \\"\\";\\nlet activeTab = \\"dashboard\\";\\nlet purgeThreshold = 2048;\\nlet customWhitelist = [];\\nlet whitelistInput = \\"\\";\\nlet whitelistBusy = false;\\nlet powerStatus = null;\\nlet powerBusy = \\"\\";\\nlet cpuTopology = null;\\nlet affinityByProcess = {};\\nlet affinityInitialized = false;\\nconst affinityModes = [\\n  { id: \\"all\\", label: \\"All\\" },\\n  { id: \\"physical\\", label: \\"Physical\\" },\\n  { id: \\"custom\\", label: \\"Custom\\" }\\n];\\nlet networkResults = [];\\nlet networkBusy = false;\\nlet dnsBusy = false;\\nlet dnsProvider = \\"dhcp\\";\\nconst dnsOptions = [\\n  { id: \\"cloudflare\\", label: \\"Cloudflare\\", ips: \\"1.1.1.1 \\\\xB7 1.0.0.1\\" },\\n  { id: \\"google\\", label: \\"Google\\", ips: \\"8.8.8.8 \\\\xB7 8.8.4.4\\" },\\n  { id: \\"quad9\\", label: \\"Quad9\\", ips: \\"9.9.9.9 \\\\xB7 149.112.112.112\\" },\\n  { id: \\"dhcp\\", label: \\"Automatic\\", ips: \\"DHCP\\" }\\n];\\nlet importInput = null;\\nconst HISTORY_LENGTH = 60;\\nlet cpuHistory = [];\\nlet ramHistory = [];\\nlet selectedCategory = \\"all\\";\\nlet query = \\"\\";\\nconst optimizationCategories = [\\n  { id: \\"cpu\\", label: \\"CPU\\", icon: \\"\\\\u{1F9E0}\\", blurb: \\"Scheduling, power and boost behaviour\\" },\\n  { id: \\"gpu\\", label: \\"GPU\\", icon: \\"\\\\u{1F3AE}\\", blurb: \\"Frame pacing, overlays and scheduling\\" },\\n  { id: \\"windows\\", label: \\"Windows\\", icon: \\"\\\\u{1FA9F}\\", blurb: \\"Visual effects, telemetry and input\\" },\\n  { id: \\"network\\", label: \\"Network\\", icon: \\"\\\\u{1F310}\\", blurb: \\"TCP stack, throttling and latency\\" },\\n  { id: \\"services\\", label: \\"Services\\", icon: \\"\\\\u{1F9E9}\\", blurb: \\"Background Windows services\\" }\\n];\\nconst riskMeta = {\\n  safe: { label: \\"Safe\\", className: \\"bg-emerald-500/10 text-emerald-400 border-emerald-500/20\\" },\\n  moderate: { label: \\"Moderate\\", className: \\"bg-amber-500/10 text-amber-400 border-amber-500/20\\" },\\n  advanced: { label: \\"Advanced\\", className: \\"bg-rose-500/10 text-rose-400 border-rose-500/20\\" }\\n};\\n$: filteredOptimizations = $optimizations.filter((opt) => {\\n  const matchesCategory = selectedCategory === \\"all\\" || opt.category === selectedCategory;\\n  const q = query.trim().toLowerCase();\\n  const matchesQuery = !q || opt.name.toLowerCase().includes(q) || opt.description.toLowerCase().includes(q);\\n  return matchesCategory && matchesQuery;\\n});\\n$: optimizationGroups = optimizationCategories.map((category) => ({\\n  ...category,\\n  items: filteredOptimizations.filter((opt) => opt.category === category.id)\\n})).filter((group) => group.items.length > 0);\\n$: appliedCount = $optimizations.filter((opt) => opt.supported && opt.applied).length;\\n$: totalCount = $optimizations.filter((opt) => opt.supported).length;\\n$: selectedLabel = selectedCategory === \\"all\\" ? \\"all categories\\" : optimizationCategories.find((c) => c.id === selectedCategory)?.label ?? \\"\\";\\n$: categoryCounts = optimizationCategories.reduce((acc, category) => {\\n  const items = $optimizations.filter((opt) => opt.category === category.id && opt.supported);\\n  acc[category.id] = \`\${items.filter((opt) => opt.applied).length}/\${items.length}\`;\\n  return acc;\\n}, {});\\nfunction toggleOptimization(opt, enabled) {\\n  run(opt.id, () => enabled ? actions.applyOptimization(opt.id) : actions.revertOptimization(opt.id));\\n}\\nfunction runGroup(enable) {\\n  const label = \`group-\${selectedCategory}\`;\\n  run(label, () => enable ? actions.applyOptimizationGroup(selectedCategory) : actions.revertOptimizationGroup(selectedCategory));\\n}\\nconst socdPresets = [\\n  { id: \\"wasd\\", label: \\"WASD\\" },\\n  { id: \\"arrows\\", label: \\"Arrows\\" },\\n  { id: \\"custom\\", label: \\"Custom\\" }\\n];\\nlet socdEnabled = false;\\nlet socdPreset = \\"wasd\\";\\nlet socdCustomBinds = [65, 68, 87, 83];\\nlet socdDisableBind = 69;\\nlet socdEscBind = 0;\\nlet listeningTarget = null;\\nconst dirLabels = [\\"Left\\", \\"Right\\", \\"Up\\", \\"Down\\"];\\nfunction selectSocdPreset(preset) {\\n  socdPreset = preset;\\n  if (socdEnabled) {\\n    syncSocd(true);\\n  } else {\\n    saveSocdPrefs();\\n  }\\n}\\nfunction saveSocdPrefs() {\\n  localStorage.setItem(\\n    \\"otm_socd_prefs\\",\\n    JSON.stringify({\\n      preset: socdPreset,\\n      custom_binds: socdCustomBinds,\\n      disable_bind: socdDisableBind,\\n      esc_bind: socdEscBind\\n    })\\n  );\\n}\\nfunction vkToLabel(vk) {\\n  if (!vk) return \\"None\\";\\n  const map = {\\n    8: \\"Backspace\\",\\n    9: \\"Tab\\",\\n    13: \\"Enter\\",\\n    16: \\"Shift\\",\\n    17: \\"Ctrl\\",\\n    18: \\"Alt\\",\\n    20: \\"CapsLock\\",\\n    32: \\"Space\\",\\n    37: \\"\\\\u2190 Left\\",\\n    38: \\"\\\\u2191 Up\\",\\n    39: \\"\\\\u2192 Right\\",\\n    40: \\"\\\\u2193 Down\\",\\n    160: \\"L-Shift\\",\\n    161: \\"R-Shift\\",\\n    162: \\"L-Ctrl\\",\\n    163: \\"R-Ctrl\\",\\n    164: \\"L-Alt\\",\\n    165: \\"R-Alt\\"\\n  };\\n  if (map[vk]) return map[vk];\\n  if (vk >= 48 && vk <= 57 || vk >= 65 && vk <= 90) {\\n    return String.fromCharCode(vk);\\n  }\\n  if (vk >= 112 && vk <= 123) return \`F\${vk - 111}\`;\\n  return \`0x\${vk.toString(16).toUpperCase()}\`;\\n}\\nasync function syncSocd(nextEnabled = socdEnabled) {\\n  busy = \\"socd\\";\\n  try {\\n    const active = await invoke(\\"set_socd_state\\", {\\n      config: {\\n        enabled: nextEnabled,\\n        preset: socdPreset,\\n        custom_binds: socdCustomBinds,\\n        disable_bind: socdDisableBind,\\n        esc_bind: socdEscBind\\n      }\\n    });\\n    socdEnabled = active;\\n    saveSocdPrefs();\\n    message = socdEnabled ? \\"SOCD Cleaner (Last Wins) ativado.\\" : \\"SOCD Cleaner desativado.\\";\\n  } catch (e) {\\n    message = String(e);\\n    socdEnabled = false;\\n  } finally {\\n    busy = \\"\\";\\n  }\\n}\\nfunction handleKeyCapture(e) {\\n  if (!listeningTarget) return;\\n  e.preventDefault();\\n  e.stopPropagation();\\n  if (e.key === \\"Escape\\") {\\n    listeningTarget = null;\\n    return;\\n  }\\n  const vk = e.keyCode;\\n  if (listeningTarget.startsWith(\\"dir-\\")) {\\n    const idx = Number(listeningTarget.split(\\"-\\")[1]);\\n    socdCustomBinds[idx] = vk;\\n    socdCustomBinds = [...socdCustomBinds];\\n    socdPreset = \\"custom\\";\\n  } else if (listeningTarget === \\"disable\\") {\\n    socdDisableBind = vk;\\n  } else if (listeningTarget === \\"esc\\") {\\n    socdEscBind = vk;\\n  }\\n  listeningTarget = null;\\n  if (socdEnabled) {\\n    syncSocd(true);\\n  } else {\\n    saveSocdPrefs();\\n  }\\n}\\nasync function loadCustomWhitelist() {\\n  try {\\n    customWhitelist = await actions.loadCustomWhitelist();\\n  } catch {\\n    customWhitelist = [];\\n  }\\n}\\nasync function addWhitelistEntry() {\\n  const entry = whitelistInput.trim();\\n  if (!entry || whitelistBusy) return;\\n  whitelistBusy = true;\\n  try {\\n    customWhitelist = await actions.addCustomWhitelist(entry);\\n    whitelistInput = \\"\\";\\n    message = \`\${entry} added to the custom whitelist.\`;\\n  } catch (e) {\\n    message = \`Falhou: \${e}\`;\\n  } finally {\\n    whitelistBusy = false;\\n  }\\n}\\nasync function removeWhitelistEntry(entry) {\\n  if (whitelistBusy) return;\\n  whitelistBusy = true;\\n  try {\\n    customWhitelist = await actions.removeCustomWhitelist(entry);\\n    message = \`\${entry} removed from the custom whitelist.\`;\\n  } catch (e) {\\n    message = \`Falhou: \${e}\`;\\n  } finally {\\n    whitelistBusy = false;\\n  }\\n}\\nasync function loadPowerStatus() {\\n  powerStatus = await actions.getPowerStatus();\\n}\\nasync function runPower(label, fn) {\\n  if (powerBusy) return;\\n  powerBusy = label;\\n  try {\\n    message = await fn();\\n    await loadPowerStatus();\\n  } finally {\\n    powerBusy = \\"\\";\\n  }\\n}\\nfunction affinityFor(processName) {\\n  return affinityByProcess[processName] ?? { mode: \\"all\\", cores: [] };\\n}\\nfunction setAffinityMode(processName, mode) {\\n  const current = affinityFor(processName);\\n  affinityByProcess = {\\n    ...affinityByProcess,\\n    [processName]: { mode, cores: current.cores }\\n  };\\n}\\nfunction toggleAffinityCore(processName, core) {\\n  const current = affinityFor(processName);\\n  const cores = current.cores.includes(core) ? current.cores.filter((value) => value !== core) : [...current.cores, core].sort((a, b) => a - b);\\n  affinityByProcess = {\\n    ...affinityByProcess,\\n    [processName]: { mode: \\"custom\\", cores }\\n  };\\n}\\nasync function refreshNetwork() {\\n  if (networkBusy) return;\\n  networkBusy = true;\\n  try {\\n    networkResults = await actions.testNetworkLatency();\\n  } catch (e) {\\n    message = \`Falhou: \${e}\`;\\n  } finally {\\n    networkBusy = false;\\n  }\\n}\\nasync function switchDns(provider) {\\n  if (dnsBusy) return;\\n  dnsBusy = true;\\n  try {\\n    const result = await actions.setDnsProvider(provider);\\n    message = result;\\n    if (!result.startsWith(\\"Falhou\\")) dnsProvider = provider;\\n  } finally {\\n    dnsBusy = false;\\n  }\\n}\\nfunction openImportDialog() {\\n  importInput?.click();\\n}\\nasync function handleImportFile(event) {\\n  const input = event.target;\\n  const file = input.files?.[0];\\n  input.value = \\"\\";\\n  if (!file || busy) return;\\n  busy = \\"import\\";\\n  message = \\"\\";\\n  try {\\n    const text = await file.text();\\n    message = await actions.importProfile(text);\\n    customWhitelist = await actions.loadCustomWhitelist();\\n  } catch (e) {\\n    message = \`Falhou: \${e}\`;\\n  } finally {\\n    busy = \\"\\";\\n  }\\n}\\nfunction selectTab(id) {\\n  activeTab = id;\\n  if (id === \\"network\\") void refreshNetwork();\\n  if (id === \\"profiles\\" && !powerStatus) void loadPowerStatus();\\n  if (id === \\"booster\\" && customWhitelist.length === 0) void loadCustomWhitelist();\\n}\\nconst tabs = [\\n  { id: \\"dashboard\\", label: \\"Dashboard\\", icon: \\"\\\\u{1F3E0}\\" },\\n  { id: \\"booster\\", label: \\"Game Boost\\", icon: \\"\\\\u{1F680}\\" },\\n  { id: \\"optimizer\\", label: \\"Optimizer\\", icon: \\"\\\\u2699\\\\uFE0F\\" },\\n  { id: \\"profiles\\", label: \\"Profiles\\", icon: \\"\\\\u{1F3AF}\\" },\\n  { id: \\"network\\", label: \\"Network\\", icon: \\"\\\\u{1F310}\\" },\\n  { id: \\"socd\\", label: \\"SOCD Cleaner\\", icon: \\"\\\\u2328\\\\uFE0F\\" },\\n  { id: \\"cleaner\\", label: \\"Cleaner\\", icon: \\"\\\\u{1F9F9}\\" }\\n];\\nconst colorForValue = (value, thresholds) => {\\n  const warning = thresholds[0] ?? 50;\\n  const critical = thresholds[1] ?? 80;\\n  if (value > critical) return \\"red\\";\\n  if (value > warning) return \\"yellow\\";\\n  return \\"green\\";\\n};\\nasync function run(label, fn) {\\n  busy = label;\\n  message = \\"\\";\\n  try {\\n    message = await fn();\\n  } finally {\\n    busy = \\"\\";\\n  }\\n}\\nonMount(() => {\\n  try {\\n    const saved = localStorage.getItem(\\"otm_socd_prefs\\");\\n    if (saved) {\\n      const parsed = JSON.parse(saved);\\n      if (parsed.preset) socdPreset = parsed.preset;\\n      if (Array.isArray(parsed.custom_binds) && parsed.custom_binds.length === 4) {\\n        socdCustomBinds = parsed.custom_binds;\\n      }\\n      if (typeof parsed.disable_bind === \\"number\\") socdDisableBind = parsed.disable_bind;\\n      if (typeof parsed.esc_bind === \\"number\\") socdEscBind = parsed.esc_bind;\\n    }\\n  } catch {\\n  }\\n  invoke(\\"get_socd_state\\").then((active) => socdEnabled = active).catch(() => {\\n  });\\n  let ticks = 0;\\n  const tick = () => {\\n    if (document.hidden) return;\\n    actions.fetchSystemStatus();\\n    if (ticks++ % 3 === 0) actions.refreshBoosterStatus();\\n    if (ticks % 10 === 0 && activeTab === \\"network\\") void refreshNetwork();\\n  };\\n  const interval = setInterval(tick, 1e3);\\n  const onVisibilityChange = () => {\\n    if (!document.hidden) {\\n      actions.fetchSystemStatus();\\n      actions.refreshBoosterStatus();\\n    }\\n  };\\n  document.addEventListener(\\"visibilitychange\\", onVisibilityChange);\\n  actions.fetchSystemStatus();\\n  actions.refreshBoosterStatus();\\n  actions.loadGameProfiles();\\n  actions.loadOptimizations();\\n  void loadCustomWhitelist();\\n  void loadPowerStatus();\\n  void actions.getCpuTopology().then((topology) => cpuTopology = topology);\\n  const unsubscribe = systemStatus.subscribe((current) => {\\n    if (!current || current.memory_total === 0) return;\\n    const cpu = Math.max(0, Math.min(100, current.cpu_usage));\\n    const ramUsed = Math.max(\\n      0,\\n      Math.min(100, current.memory_usage / current.memory_total * 100)\\n    );\\n    cpuHistory = [...cpuHistory, cpu].slice(-HISTORY_LENGTH);\\n    ramHistory = [...ramHistory, ramUsed].slice(-HISTORY_LENGTH);\\n  });\\n  return () => {\\n    clearInterval(interval);\\n    document.removeEventListener(\\"visibilitychange\\", onVisibilityChange);\\n    unsubscribe();\\n  };\\n});\\n$: status = $systemStatus;\\n$: booster = $boosterState;\\n$: profiles = $gameProfiles;\\n$: accountEmail = $session.status === \\"ready\\" ? $session.email : \\"\\";\\n$: accountOffline = $session.status === \\"ready\\" ? $session.offline : false;\\n$: ramUsedPercent = status && status.memory_total > 0 ? status.memory_usage / status.memory_total * 100 : 0;\\n$: liveGames = booster.auto_boost_game ? [booster.auto_boost_game] : $detectedGames;\\n$: purgeThreshold = booster.purge_threshold_mb || 2048;\\n$: if (!affinityInitialized && profiles.length > 0) {\\n  const next = {};\\n  for (const profile of profiles) {\\n    next[profile.process_name] = {\\n      mode: profile.affinity_mode ?? \\"all\\",\\n      cores: profile.affinity_cores ?? []\\n    };\\n  }\\n  affinityByProcess = next;\\n  affinityInitialized = true;\\n}\\n<\/script>\\n\\n<svelte:window on:keydown={handleKeyCapture} />\\n\\n<div class=\\"flex h-screen bg-slate-950 text-slate-100 overflow-hidden\\">\\n\\t<aside class=\\"w-64 bg-slate-900/50 border-r border-slate-800 flex flex-col z-20\\">\\n\\t\\t<div class=\\"p-6 flex items-center gap-3\\">\\n\\t\\t\\t<div class=\\"w-10 h-10 rounded-xl overflow-hidden shadow-lg shadow-cyan-500/20 ring-1 ring-white/10\\">\\n\\t\\t\\t\\t<img src=\\"/icon.png\\" alt=\\"OTM\\" class=\\"w-full h-full object-cover\\" />\\n\\t\\t\\t</div>\\n\\t\\t\\t<h1 class=\\"text-xl font-bold tracking-tight\\">OTM <span class=\\"text-cyan-400\\">Pro</span></h1>\\n\\t\\t</div>\\n\\t\\t<nav class=\\"flex-1 px-4 py-4 space-y-2\\">\\n\\t\\t\\t{#each tabs as tab}\\n\\t\\t\\t\\t<button on:click={() => selectTab(tab.id)} class=\\"w-full flex items-center gap-3 px-4 py-3 rounded-xl transition-all duration-200 {activeTab === tab.id ? 'bg-cyan-500/10 text-cyan-400 border border-cyan-500/20' : 'text-slate-400 hover:bg-slate-800 hover:text-slate-200'}\\">\\n\\t\\t\\t\\t\\t<span class=\\"text-xl\\">{tab.icon}</span>\\n\\t\\t\\t\\t\\t<span class=\\"font-medium\\">{tab.label}</span>\\n\\t\\t\\t\\t\\t{#if activeTab === tab.id}<div class=\\"ml-auto w-1.5 h-1.5 rounded-full bg-cyan-400\\"></div>{/if}\\n\\t\\t\\t\\t</button>\\n\\t\\t\\t{/each}\\n\\t\\t</nav>\\n\\t\\t<div class=\\"p-4 border-t border-slate-800\\">\\n\\t\\t\\t<div class=\\"bg-slate-800/40 rounded-xl p-3 mb-3\\">\\n\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2\\">License</p>\\n\\t\\t\\t\\t<p class=\\"text-xs text-slate-300 truncate\\" title={accountEmail}>{accountEmail}</p>\\n\\t\\t\\t\\t<div class=\\"flex items-center justify-between mt-1\\">\\n\\t\\t\\t\\t\\t<span class=\\"text-[10px] text-cyan-400 font-semibold uppercase\\">Licensed</span>\\n\\t\\t\\t\\t\\t{#if accountOffline}\\n\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] text-amber-400 font-semibold\\">Offline · 24h</span>\\n\\t\\t\\t\\t\\t{:else}\\n\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] text-emerald-400 font-semibold\\">Online</span>\\n\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\ton:click={() => authActions.signOut()}\\n\\t\\t\\t\\t\\tclass=\\"mt-2 w-full text-[11px] py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700/50 text-slate-400 hover:text-slate-200 transition-colors\\"\\n\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\tSign out\\n\\t\\t\\t\\t</button>\\n\\t\\t\\t</div>\\n\\t\\t\\t<div class=\\"bg-slate-800/40 rounded-xl p-3\\">\\n\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2\\">Engine Status</p>\\n\\t\\t\\t\\t<div class=\\"flex items-center gap-2\\">\\n\\t\\t\\t\\t\\t<div class=\\"w-2 h-2 rounded-full bg-emerald-500 animate-pulse\\"></div>\\n\\t\\t\\t\\t\\t<span class=\\"text-xs text-emerald-400 font-medium\\">System Linked</span>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-600 mt-2 leading-snug\\">\\n\\t\\t\\t\\t\\tMinimiza ou fecha para enviar para a bandeja. Para sair, usa o menu do ícone.\\n\\t\\t\\t\\t</p>\\n\\t\\t\\t</div>\\n\\t\\t</div>\\n\\t</aside>\\n\\n\\t<main class=\\"flex-1 flex flex-col relative overflow-hidden\\">\\n\\t\\t<header class=\\"h-16 border-b border-slate-800/50 flex items-center justify-between px-8 bg-slate-900/20 backdrop-blur-md\\">\\n\\t\\t\\t<div class=\\"flex items-center gap-2\\">\\n\\t\\t\\t\\t<span class=\\"text-slate-500 capitalize\\">{activeTab}</span>\\n\\t\\t\\t\\t<span class=\\"text-slate-700\\">/</span>\\n\\t\\t\\t\\t<span class=\\"text-slate-200 font-medium\\">{tabs.find(t => t.id === activeTab)?.label}</span>\\n\\t\\t\\t</div>\\n\\t\\t\\t<div class=\\"flex items-center gap-3\\">\\n\\t\\t\\t\\t{#if socdEnabled}\\n\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-2 px-3 py-1.5 bg-cyan-500/10 rounded-lg border border-cyan-500/20\\">\\n\\t\\t\\t\\t\\t\\t<span class=\\"w-2 h-2 rounded-full bg-cyan-400\\"></span>\\n\\t\\t\\t\\t\\t\\t<span class=\\"text-xs font-semibold text-cyan-300\\">SOCD ON</span>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t<div class=\\"flex items-center gap-2 px-3 py-1.5 bg-slate-800/50 rounded-lg border border-slate-700/50\\">\\n\\t\\t\\t\\t\\t<span class=\\"w-2 h-2 rounded-full {booster.is_boosting ? 'bg-cyan-400' : 'bg-slate-600'}\\"></span>\\n\\t\\t\\t\\t\\t<span class=\\"text-xs font-semibold\\">{booster.is_boosting ? 'BOOST ACTIVE' : 'SYSTEM NORMAL'}</span>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t</div>\\n\\t\\t</header>\\n\\n\\t\\t<div class=\\"flex-1 overflow-y-auto p-8\\">\\n\\t\\t\\t{#if message}\\n\\t\\t\\t\\t<div class=\\"mb-6 px-4 py-3 rounded-xl bg-cyan-500/10 border border-cyan-500/20 text-cyan-200 text-sm flex items-center gap-3\\">\\n\\t\\t\\t\\t\\t<span class=\\"text-lg\\">✨</span>\\n\\t\\t\\t\\t\\t{message}\\n\\t\\t\\t\\t\\t<button class=\\"ml-auto text-cyan-500 hover:text-cyan-300\\" on:click={() => message = ''}>✕</button>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'dashboard'}\\n\\t\\t\\t\\t<div class=\\"grid grid-cols-1 md:grid-cols-3 gap-6 mb-8\\">\\n\\t\\t\\t\\t\\t<StatusCard label=\\"CPU Load\\" value={status.cpu_usage.toFixed(1) + '%'} icon=\\"⚡\\" progress={status.cpu_usage} history={cpuHistory} color={colorForValue(status.cpu_usage, [50, 80])} />\\n\\t\\t\\t\\t\\t<StatusCard\\n\\t\\t\\t\\t\\t\\tlabel=\\"RAM Used\\"\\n\\t\\t\\t\\t\\t\\tvalue={\`\${(status.memory_usage / 1024 / 1024 / 1024).toFixed(1)} GB\`}\\n\\t\\t\\t\\t\\t\\thint={\`of \${(status.memory_total / 1024 / 1024 / 1024).toFixed(1)} GB\`}\\n\\t\\t\\t\\t\\t\\ticon=\\"📊\\"\\n\\t\\t\\t\\t\\t\\tprogress={ramUsedPercent}\\n\\t\\t\\t\\t\\t\\thistory={ramHistory}\\n\\t\\t\\t\\t\\t\\tcolor={colorForValue(ramUsedPercent, [60, 85])}\\n\\t\\t\\t\\t\\t/>\\n\\t\\t\\t\\t\\t<StatusCard label=\\"Engine Uptime\\" value={status.uptime} icon=\\"⏱️\\" />\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t<div class=\\"grid grid-cols-1 lg:grid-cols-2 gap-8\\">\\n\\t\\t\\t\\t\\t<SectionCard title=\\"Active Boost\\" icon=\\"🚀\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30 mb-3\\">\\n\\t\\t\\t\\t\\t\\t\\t<div><h4 class=\\"font-bold text-slate-200\\">System Performance</h4><p class=\\"text-xs text-slate-500 mt-1\\">Suspend non-essential background processes</p></div>\\n\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('booster', () => actions.toggleBooster())} disabled={busy === 'booster'} class=\\"relative inline-flex h-6 w-11 items-center rounded-full {booster.is_boosting ? 'bg-cyan-500' : 'bg-slate-700'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"inline-block h-4 w-4 transform rounded-full bg-white {booster.is_boosting ? 'translate-x-6' : 'translate-x-1'}\\"></span>\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between px-4 py-3 bg-slate-800/20 rounded-xl border border-slate-700/20 mb-4\\">\\n\\t\\t\\t\\t\\t\\t\\t<div><h4 class=\\"font-bold text-slate-200 text-sm\\">Auto Boost</h4><p class=\\"text-xs text-slate-500 mt-1\\">Ativa ao detetar FiveM, GTA V e outros jogos</p></div>\\n\\t\\t\\t\\t\\t\\t\\t<ToggleSwitch checked={booster.auto_boost} disabled={busy === 'auto'} onEvent={(checked) => run('auto', () => actions.setAutoBoost(checked))} />\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t{#if booster.is_boosting}\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"space-y-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-500 uppercase font-bold tracking-widest\\">Running Ops</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-3 bg-cyan-500/5 rounded-xl border border-cyan-500/10 space-y-1\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-cyan-300 flex items-center gap-2\\"><span class=\\"w-1.5 h-1.5 rounded-full bg-cyan-400\\"></span>{booster.suspended_processes.length} Processes optimized for gaming</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-cyan-300/80 flex items-center gap-2\\"><span class=\\"w-1.5 h-1.5 rounded-full bg-cyan-400\\"></span>{booster.freed_memory_mb} MB RAM freed</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if booster.auto_boost_game}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-500 mt-1\\">Ativado automaticamente: {booster.auto_boost_game}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t</SectionCard>\\n\\t\\t\\t\\t\\t<SectionCard title=\\"Live Detection\\" icon=\\"🔍\\">\\n\\t\\t\\t\\t\\t\\t<button on:click={() => run('detect', () => actions.detectGames())} disabled={busy === 'detect'} class=\\"w-full py-3 bg-slate-800 hover:bg-slate-700 rounded-xl font-bold transition-all border border-slate-700/50 mb-4\\">\\n\\t\\t\\t\\t\\t\\t\\t{busy === 'detect' ? 'Scanning Environment...' : 'Manual Environment Scan'}\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t<div class=\\"min-h-[100px] flex flex-col items-center justify-center text-slate-500 text-sm\\">\\n\\t\\t\\t\\t\\t\\t\\t{#if liveGames.length > 0}\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"w-full space-y-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#each liveGames as game}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-3 p-3 bg-emerald-500/5 border border-emerald-500/10 rounded-xl\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"w-8 h-8 bg-emerald-500/20 rounded-lg flex items-center justify-center text-emerald-400\\">🎮</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-emerald-300 font-medium\\">{game}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"ml-auto text-[10px] bg-emerald-500/20 px-2 py-0.5 rounded text-emerald-400 uppercase font-bold\\">In Game</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t{:else}\\n\\t\\t\\t\\t\\t\\t\\t\\t<p>No active games detected.</p>\\n\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</SectionCard>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'booster'}\\n\\t\\t\\t\\t<div class=\\"max-w-4xl mx-auto space-y-6\\">\\n\\t\\t\\t\\t\\t<div class=\\"bg-gradient-to-br from-slate-900 to-slate-950 p-8 rounded-3xl border border-slate-800 shadow-2xl relative overflow-hidden\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"absolute top-0 right-0 p-8 opacity-10 pointer-events-none select-none\\"><span class=\\"text-9xl\\">🚀</span></div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"relative z-10\\">\\n\\t\\t\\t\\t\\t\\t\\t<h2 class=\\"text-3xl font-bold mb-2\\">Game Boost Engine</h2>\\n\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-400 mb-8 max-w-lg\\">Suspende aplicações em segundo plano (sem as fechar) e liberta RAM para o jogo. Com o Auto Boost ligado, arranca sozinho quando deteta FiveM ou outro jogo. Tudo é retomado ao desligar o boost ou ao sair da app.</p>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-6\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('booster', () => actions.toggleBooster())} disabled={busy === 'booster'} class=\\"cursor-pointer px-10 py-4 rounded-2xl font-bold text-lg transition-all duration-300 shadow-xl {booster.is_boosting ? 'bg-rose-500 hover:bg-rose-600 text-white shadow-rose-500/20' : 'bg-cyan-500 hover:bg-cyan-600 text-white shadow-cyan-500/20'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{busy === 'booster' ? 'Processing...' : booster.is_boosting ? 'Disable Engine' : 'Activate Engine'}\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"space-y-1\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-sm font-semibold text-slate-300 uppercase tracking-wider\\">Engine State</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"w-2.5 h-2.5 rounded-full {booster.is_boosting ? 'bg-cyan-400 shadow-[0_0_10px_#22d3ee]' : 'bg-slate-700'}\\"></div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"font-bold {booster.is_boosting ? 'text-cyan-400' : 'text-slate-500'}\\">{booster.is_boosting ? 'MAXIMUM PERFORMANCE' : 'READY FOR BOOST'}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"mt-8 grid grid-cols-1 md:grid-cols-2 gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"font-bold text-slate-200\\">Auto Boost</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1\\">Liga sozinho quando deteta FiveM, GTA V, CS2, etc.</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<ToggleSwitch checked={booster.auto_boost} disabled={busy === 'auto'} onEvent={(checked) => run('auto', () => actions.setAutoBoost(checked))} />\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('freemem', () => actions.freeMemoryNow())} disabled={busy === 'freemem'} class=\\"cursor-pointer flex items-center justify-between p-4 bg-slate-800/30 hover:bg-slate-800/60 rounded-2xl border border-slate-700/30 transition-all disabled:opacity-50\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"text-left\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"font-bold text-slate-200\\">Free RAM Now</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1\\">Move páginas para a lista de standby e liberta RAM física.</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-2xl\\">{busy === 'freemem' ? '⏳' : '🧠'}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"mt-4 p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"font-bold text-slate-200\\">Auto-Purge RAM</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1\\">Limpa working sets quando a RAM livre descer abaixo de {purgeThreshold} MB (máx. 1x por minuto).</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<ToggleSwitch checked={booster.auto_purge} disabled={busy === 'purge'} onEvent={(checked) => run('purge', () => actions.setAutoPurge(checked, purgeThreshold))} />\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2 mt-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#each [1024, 2048, 4096] as threshold}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => run('purge', () => actions.setAutoPurge(booster.auto_purge, threshold))}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tdisabled={busy === 'purge'}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"px-3 py-1.5 rounded-lg text-xs font-bold border transition-colors {booster.purge_threshold_mb === threshold ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-700/40 hover:border-slate-600'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{threshold} MB\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t{#if booster.is_boosting && booster.auto_boost_game}\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-cyan-300/80 mt-4\\">Ativado automaticamente por <span class=\\"font-bold\\">{booster.auto_boost_game}</span>.</p>\\n\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between gap-3 mb-2\\">\\n\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-bold text-slate-200 flex items-center gap-2\\"><span>🛡️</span> Custom Whitelist</h4>\\n\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] font-bold uppercase tracking-widest text-slate-500\\">{customWhitelist.length} exclusion(s)</span>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500\\">Executáveis que nunca são suspensos nem têm a RAM limpa. Guardado em <span class=\\"font-mono text-slate-400\\">%LOCALAPPDATA%\\\\OTM\\\\custom_whitelist.json</span>.</p>\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex gap-2 mt-4\\">\\n\\t\\t\\t\\t\\t\\t\\t<input\\n\\t\\t\\t\\t\\t\\t\\t\\tbind:value={whitelistInput}\\n\\t\\t\\t\\t\\t\\t\\t\\ton:keydown={(event) => { if (event.key === 'Enter') addWhitelistEntry(); }}\\n\\t\\t\\t\\t\\t\\t\\t\\tplaceholder=\\"spotify.exe\\"\\n\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"flex-1 bg-slate-900/60 border border-slate-700/60 rounded-xl px-3 py-2 text-sm text-slate-200 placeholder:text-slate-600 focus:outline-none focus:border-cyan-500/40\\"\\n\\t\\t\\t\\t\\t\\t\\t/>\\n\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\ton:click={addWhitelistEntry}\\n\\t\\t\\t\\t\\t\\t\\t\\tdisabled={whitelistBusy || !whitelistInput.trim()}\\n\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"px-4 py-2 rounded-xl bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white border border-cyan-500/20 font-bold text-sm transition-all disabled:opacity-40\\"\\n\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\tAdd\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2 mt-3\\">\\n\\t\\t\\t\\t\\t\\t\\t{#each customWhitelist as entry}\\n\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-slate-800/60 border border-slate-700/50 text-xs font-mono text-slate-300\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{entry}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => removeWhitelistEntry(entry)} disabled={whitelistBusy} title=\\"Remove\\" class=\\"text-slate-500 hover:text-rose-400 transition-colors\\">✕</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t</span>\\n\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t{#if customWhitelist.length === 0}\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-600 italic\\">No custom exclusions yet.</p>\\n\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-1 md:grid-cols-2 gap-6\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50\\">\\n\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-bold text-slate-200 mb-4 flex items-center gap-2\\"><span>⚙️</span> Engine Features</h4>\\n\\t\\t\\t\\t\\t\\t\\t<ul class=\\"space-y-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<li class=\\"flex items-start gap-3\\"><div class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5\\"></div><div><p class=\\"text-sm font-semibold text-slate-200\\">Process Suspension</p><p class=\\"text-xs text-slate-500\\">Freezes background apps without closing them</p></div></li>\\n\\t\\t\\t\\t\\t\\t\\t\\t<li class=\\"flex items-start gap-3\\"><div class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5\\"></div><div><p class=\\"text-sm font-semibold text-slate-200\\">Auto Game Detection</p><p class=\\"text-xs text-slate-500\\">Starts when FiveM, GTA V, CS2 or another profile is detected</p></div></li>\\n\\t\\t\\t\\t\\t\\t\\t\\t<li class=\\"flex items-start gap-3\\"><div class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5\\"></div><div><p class=\\"text-sm font-semibold text-slate-200\\">RAM Reclamation</p><p class=\\"text-xs text-slate-500\\">Trims background working sets without closing anything</p></div></li>\\n\\t\\t\\t\\t\\t\\t\\t\\t<li class=\\"flex items-start gap-3\\"><div class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5\\"></div><div><p class=\\"text-sm font-semibold text-slate-200\\">Automatic Resume</p><p class=\\"text-xs text-slate-500\\">Restores everything when disabled or when OTM exits</p></div></li>\\n\\t\\t\\t\\t\\t\\t\\t\\t<li class=\\"flex items-start gap-3\\"><div class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5\\"></div><div><p class=\\"text-sm font-semibold text-slate-200\\">Safe Whitelist</p><p class=\\"text-xs text-slate-500\\">Never touches Windows, drivers, audio, anti-cheat or the active game</p></div></li>\\n\\t\\t\\t\\t\\t\\t\\t</ul>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50\\">\\n\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-bold text-slate-200 mb-4\\">Optimized Stats</h4>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-3 gap-4 text-center\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 bg-slate-800/30 rounded-xl\\"><p class=\\"text-2xl font-bold text-cyan-400\\">{booster.suspended_processes.length}</p><p class=\\"text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">Suspended</p></div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 bg-slate-800/30 rounded-xl\\"><p class=\\"text-2xl font-bold text-cyan-400\\">{booster.freed_memory_mb}<span class=\\"text-sm font-normal text-slate-500\\"> MB</span></p><p class=\\"text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">RAM Freed</p></div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 bg-slate-800/30 rounded-xl\\"><p class=\\"text-2xl font-bold {booster.is_boosting ? 'text-cyan-400' : 'text-slate-500'}\\">{booster.is_boosting ? 'ON' : 'OFF'}</p><p class=\\"text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">Engine</p></div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-600 mt-4 leading-snug\\">Processos elevados (como alguns launchers) só são suspensos se o OTM correr como administrador.</p>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'optimizer'}\\n\\t\\t\\t\\t<div class=\\"max-w-6xl mx-auto space-y-8\\">\\n\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap items-end justify-between gap-6\\">\\n\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<h2 class=\\"text-3xl font-bold\\">Optimization Center</h2>\\n\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-xs font-bold px-3 py-1 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/20\\">{appliedCount}/{totalCount} active</span>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-500 text-sm mt-2 max-w-xl\\">Tweaks de sistema organizados por componente. Cada alteração pode ser revertida individualmente.</p>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t<button on:click={() => runGroup(true)} disabled={busy !== ''} class=\\"px-5 py-2.5 rounded-xl bg-cyan-600 hover:bg-cyan-500 text-white font-bold text-sm transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t\\tApply {selectedLabel}\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t<button on:click={() => runGroup(false)} disabled={busy !== ''} class=\\"px-5 py-2.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 font-bold text-sm transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t\\tRevert {selectedLabel}\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2\\">\\n\\t\\t\\t\\t\\t\\t<button on:click={() => run('restore-point', () => actions.createRestorePoint())} disabled={busy !== ''} class=\\"px-4 py-2 rounded-xl text-sm font-semibold bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 hover:bg-emerald-500/20 transition-colors disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t🛡️ {busy === 'restore-point' ? 'Creating...' : 'Create Restore Point'}\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t<button on:click={() => run('export', () => actions.exportProfile())} disabled={busy !== ''} class=\\"px-4 py-2 rounded-xl text-sm font-semibold bg-slate-900/40 text-slate-300 border border-slate-800 hover:border-slate-700 transition-colors disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t⬇️ Export Profile\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t<button on:click={openImportDialog} disabled={busy !== ''} class=\\"px-4 py-2 rounded-xl text-sm font-semibold bg-slate-900/40 text-slate-300 border border-slate-800 hover:border-slate-700 transition-colors disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t⬆️ Import Profile\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t<input bind:this={importInput} on:change={handleImportFile} type=\\"file\\" accept=\\".json,application/json\\" class=\\"hidden\\" />\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2\\">\\n\\t\\t\\t\\t\\t\\t<button on:click={() => selectedCategory = 'all'} class=\\"px-4 py-2 rounded-xl text-sm font-semibold border transition-colors {selectedCategory === 'all' ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-800 hover:border-slate-700'}\\">\\n\\t\\t\\t\\t\\t\\t\\tAll\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t{#each optimizationCategories as category (category.id)}\\n\\t\\t\\t\\t\\t\\t\\t<button on:click={() => selectedCategory = category.id} class=\\"px-4 py-2 rounded-xl text-sm font-semibold border transition-colors {selectedCategory === category.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-800 hover:border-slate-700'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t{category.icon} {category.label}\\n\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] font-mono opacity-60\\">{categoryCounts[category.id]}</span>\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"relative\\">\\n\\t\\t\\t\\t\\t\\t<span class=\\"absolute left-4 top-1/2 -translate-y-1/2 text-slate-600\\">🔎</span>\\n\\t\\t\\t\\t\\t\\t<input bind:value={query} placeholder=\\"Search optimizations...\\" class=\\"w-full bg-slate-900/50 border border-slate-800 rounded-2xl pl-11 pr-5 py-3 text-sm text-slate-200 placeholder:text-slate-600 focus:outline-none focus:border-cyan-500/40\\" />\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t{#each optimizationGroups as group (group.id)}\\n\\t\\t\\t\\t\\t\\t<section>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between gap-4 mb-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"w-10 h-10 rounded-xl bg-slate-800/60 border border-slate-700/40 flex items-center justify-center text-xl\\">{group.icon}</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<h3 class=\\"text-lg font-bold text-slate-100\\">{group.label}</h3>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500\\">{group.blurb}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('group-' + group.id, () => actions.applyOptimizationGroup(group.id))} disabled={busy !== ''} class=\\"text-[10px] font-bold uppercase tracking-wider px-3 py-1.5 rounded-lg bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 hover:bg-emerald-500/20 disabled:opacity-40\\">Apply</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('group-' + group.id, () => actions.revertOptimizationGroup(group.id))} disabled={busy !== ''} class=\\"text-[10px] font-bold uppercase tracking-wider px-3 py-1.5 rounded-lg bg-slate-800 text-slate-400 border border-slate-700 hover:bg-slate-700 disabled:opacity-40\\">Revert</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-1 lg:grid-cols-2 gap-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t{#each group.items as opt (opt.id)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 rounded-2xl bg-slate-900/40 border transition-colors {opt.applied ? 'border-cyan-500/25' : 'border-slate-800/70'} {opt.supported ? '' : 'opacity-60'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-start justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"min-w-0\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-2 flex-wrap\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-semibold text-slate-100 text-sm\\">{opt.name}</h4>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if opt.requires_restart}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded bg-amber-500/10 text-amber-400 border border-amber-500/20\\">Reboot</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if !opt.supported}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded bg-slate-700/40 text-slate-400 border border-slate-600/40\\" title=\\"Este componente não existe nesta instalação do Windows\\">N/A</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1 leading-relaxed\\">{opt.description}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"inline-block mt-2 text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded border {riskMeta[opt.risk]?.className ?? 'bg-slate-500/10 text-slate-400 border-slate-500/20'}\\">{riskMeta[opt.risk]?.label ?? opt.risk}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if opt.supported}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<ToggleSwitch checked={opt.applied} disabled={busy === opt.id} labelOn=\\"\\" labelOff=\\"\\" onEvent={(enabled) => toggleOptimization(opt, enabled)} />\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{:else}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] font-bold uppercase tracking-widest text-slate-600\\">Indisponível</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t</section>\\n\\t\\t\\t\\t\\t{/each}\\n\\n\\t\\t\\t\\t\\t{#if optimizationGroups.length === 0}\\n\\t\\t\\t\\t\\t\\t<div class=\\"text-center py-16 text-slate-600 text-sm\\">No optimizations match your filters.</div>\\n\\t\\t\\t\\t\\t{/if}\\n\\n\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-2 text-[11px] text-slate-600\\">\\n\\t\\t\\t\\t\\t\\t<span class=\\"w-1.5 h-1.5 rounded-full bg-cyan-500\\"></span>\\n\\t\\t\\t\\t\\t\\tAlterações de registo/serviços exigem privilégios de administrador. Algumas só ficam ativas após reiniciar. Em dev, usa <span class=\\"font-mono text-slate-400\\">npm run tauri:dev:admin</span>.\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'profiles'}\\n\\t\\t\\t\\t<div class=\\"max-w-6xl mx-auto space-y-6\\">\\n\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t<h2 class=\\"text-3xl font-bold\\">Game Profiles</h2>\\n\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-500 text-sm mt-2 max-w-2xl\\">Otimiza o processo do jogo em execução: prioridade HIGH, otimizações de fullscreen desativadas e preferência pela GPU dedicada no registo do Windows.</p>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/40 rounded-3xl border border-slate-800/60\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap items-center justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<h3 class=\\"text-lg font-bold text-slate-100 flex items-center gap-2\\">⚡ Power Management</h3>\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1 max-w-xl\\">Ativa o plano Ultimate Performance e desativa o USB Selective Suspend para reduzir micro-cortes em periféricos.</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2 mt-2 text-[10px] font-semibold uppercase tracking-wider\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"px-2 py-1 rounded-lg bg-slate-800/60 border border-slate-700/40 text-slate-400\\">Plan: {powerStatus?.active_scheme ?? '—'}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"px-2 py-1 rounded-lg {powerStatus?.ultimate_available ? 'bg-emerald-500/10 border border-emerald-500/20 text-emerald-300' : 'bg-slate-800/60 border border-slate-700/40 text-slate-500'}\\">Ultimate: {powerStatus?.ultimate_available ? 'ready' : 'not created'}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"px-2 py-1 rounded-lg {powerStatus?.usb_suspend_disabled ? 'bg-emerald-500/10 border border-emerald-500/20 text-emerald-300' : 'bg-slate-800/60 border border-slate-700/40 text-slate-500'}\\">USB suspend: {powerStatus?.usb_suspend_disabled ? 'off' : 'on'}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => runPower('plan', () => actions.applyUltimatePerformance())} disabled={powerBusy !== ''} class=\\"px-4 py-2 rounded-xl bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white border border-cyan-500/20 text-sm font-bold transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{powerBusy === 'plan' ? 'Applying...' : 'Ultimate Performance'}\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => runPower('usb', () => actions.disableUsbSuspend())} disabled={powerBusy !== ''} class=\\"px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 border border-slate-700 text-sm font-bold transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{powerBusy === 'usb' ? 'Applying...' : 'Disable USB Suspend'}\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => runPower('restore', () => actions.restorePowerDefaults())} disabled={powerBusy !== ''} class=\\"px-4 py-2 rounded-xl bg-slate-900/60 hover:bg-slate-800 text-slate-400 border border-slate-800 text-sm font-bold transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{powerBusy === 'restore' ? 'Restoring...' : 'Restore Defaults'}\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6\\">\\n\\t\\t\\t\\t\\t\\t{#each profiles as profile}\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"bg-slate-900/40 rounded-3xl border border-slate-800/60 p-6 flex flex-col group hover:border-cyan-500/30 transition-all\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between mb-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"w-12 h-12 bg-slate-800/50 rounded-2xl flex items-center justify-center text-2xl group-hover:scale-110 transition-transform\\">🎮</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[10px] bg-slate-800 px-3 py-1 rounded-full text-slate-400 font-bold uppercase tracking-widest\\">{profile.category}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<h3 class=\\"text-xl font-bold text-slate-100\\">{profile.name}</h3>\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1\\">Prioridade HIGH, fullscreen otimizado e preferência pela GPU dedicada.</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"text-[10px] text-slate-600 font-mono mt-2\\">{profile.process_name}</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"mt-4 mb-5\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[9px] font-bold uppercase tracking-widest text-slate-500 mb-1\\">CPU Affinity</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex gap-1\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{#each affinityModes as mode}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => setAffinityMode(profile.process_name, mode.id)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"flex-1 px-2 py-1.5 rounded-lg text-[10px] font-bold border transition-colors {affinityFor(profile.process_name).mode === mode.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-800/40 text-slate-500 border-slate-700/40 hover:bg-slate-800'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{mode.label}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if affinityFor(profile.process_name).mode === 'custom'}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap gap-1 mt-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{#each Array(cpuTopology?.logical_processors ?? 8) as _, core}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => toggleAffinityCore(profile.process_name, core)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"w-6 h-6 rounded text-[10px] font-bold border transition-colors {affinityFor(profile.process_name).cores.includes(core) ? 'bg-cyan-500 text-slate-950 border-cyan-400' : 'bg-slate-900 text-slate-500 border-slate-700 hover:border-cyan-500/40'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{core}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"mt-auto flex items-center gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('profile-' + profile.process_name, () => actions.applyGameProfile(profile, affinityFor(profile.process_name).mode, affinityFor(profile.process_name).cores))} disabled={busy === 'profile-' + profile.process_name} class=\\"flex-1 py-2.5 bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white rounded-xl font-bold transition-all border border-cyan-500/20\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{busy === 'profile-' + profile.process_name ? 'Applying...' : 'Optimize'}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button on:click={() => run('revert-' + profile.process_name, () => actions.revertGameProfile(profile))} disabled={busy === 'revert-' + profile.process_name} title=\\"Reverter tweaks deste jogo\\" class=\\"px-3 py-2.5 bg-slate-800 hover:bg-slate-700 text-slate-400 rounded-xl font-bold transition-all border border-slate-700\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{busy === 'revert-' + profile.process_name ? '...' : '↺'}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'network'}\\n\\t\\t\\t\\t<div class=\\"max-w-5xl mx-auto space-y-6\\">\\n\\t\\t\\t\\t\\t<div class=\\"flex flex-wrap items-end justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t<h2 class=\\"text-3xl font-bold\\">Network Monitor</h2>\\n\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-500 text-sm mt-2 max-w-2xl\\">Latência TCP e jitter para servidores de referência na Europa. O teste repete automaticamente a cada 10 segundos enquanto esta aba estiver aberta.</p>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<button on:click={refreshNetwork} disabled={networkBusy} class=\\"px-5 py-2.5 rounded-xl bg-cyan-600 hover:bg-cyan-500 text-white font-bold text-sm transition-all disabled:opacity-40\\">\\n\\t\\t\\t\\t\\t\\t\\t{networkBusy ? 'Testing...' : 'Run Test Now'}\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-1 md:grid-cols-2 gap-4\\">\\n\\t\\t\\t\\t\\t\\t{#each networkResults as result}\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-5 rounded-2xl border transition-colors {result.ok ? 'bg-slate-900/50 border-slate-800/70' : 'bg-rose-500/5 border-rose-500/20'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-start justify-between gap-3\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"font-bold text-slate-100\\">{result.name}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[10px] uppercase tracking-widest text-slate-500 font-bold mt-0.5\\">{result.region}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-[9px] font-bold uppercase tracking-wider px-2 py-1 rounded-lg border {result.ok ? 'bg-emerald-500/10 text-emerald-300 border-emerald-500/20' : 'bg-rose-500/10 text-rose-300 border-rose-500/20'}\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{result.ok ? 'Online' : 'Failed'}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t{#if result.ok}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-3 gap-2 mt-4 text-center\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-3 bg-slate-800/30 rounded-xl\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-2xl font-bold text-cyan-400\\">{result.avg_ms}<span class=\\"text-xs font-normal text-slate-500\\"> ms</span></p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">Average</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-3 bg-slate-800/30 rounded-xl\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-2xl font-bold {result.jitter_ms > 10 ? 'text-amber-400' : 'text-cyan-400'}\\">{result.jitter_ms}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">Jitter</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-3 bg-slate-800/30 rounded-xl\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-2xl font-bold text-slate-300\\">{result.min_ms}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1\\">Best</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t{:else}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-rose-300 mt-3\\">{result.error}</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t{#if networkResults.length === 0}\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"md:col-span-2 text-center py-12 text-slate-600 text-sm\\">Run a test to measure latency and jitter.</div>\\n\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/40 rounded-3xl border border-slate-800/60\\">\\n\\t\\t\\t\\t\\t\\t<h3 class=\\"text-lg font-bold flex items-center gap-2\\">🌐 DNS Switcher</h3>\\n\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-1\\">Aplica DNS de baixa latência a todos os adaptadores físicos ativos e limpa o cache do resolver.</p>\\n\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-2 md:grid-cols-4 gap-2 mt-4\\">\\n\\t\\t\\t\\t\\t\\t\\t{#each dnsOptions as option}\\n\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => switchDns(option.id)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\tdisabled={dnsBusy}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"p-3 rounded-xl border text-left transition-colors disabled:opacity-40 {dnsProvider === option.id ? 'bg-cyan-500/15 border-cyan-500/30' : 'bg-slate-900/40 border-slate-800 hover:border-slate-700'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"block text-sm font-bold {dnsProvider === option.id ? 'text-cyan-300' : 'text-slate-200'}\\">{option.label}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"block text-[10px] font-mono text-slate-500 mt-0.5\\">{option.ips}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t<p class=\\"text-[10px] text-slate-600 mt-3\\">Alterar DNS requer privilégios de administrador. O <span class=\\"font-mono\\">ipconfig /flushdns</span> é executado automaticamente.</p>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'socd'}\\n\\t\\t\\t\\t<div class=\\"max-w-4xl mx-auto space-y-6\\">\\n\\t\\t\\t\\t\\t<div class=\\"bg-gradient-to-br from-slate-900 to-slate-950 p-8 rounded-3xl border border-slate-800 shadow-2xl relative overflow-hidden\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"absolute top-0 right-0 p-8 opacity-10 pointer-events-none select-none\\"><span class=\\"text-9xl\\">⌨️</span></div>\\n\\t\\t\\t\\t\\t\\t<div class=\\"relative z-10 flex flex-wrap items-center justify-between gap-6\\">\\n\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-3 mb-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<h2 class=\\"text-3xl font-bold\\">SOCD Cleaner</h2>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-xs font-bold px-3 py-1 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/20\\">Last Wins · v0.0.8</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-400 max-w-lg text-sm\\">Resolve direções opostas simultâneas (A+D / W+S) enviando scancodes diretos, dando prioridade imediata à última tecla premida (Snap Tap) e reativando a anterior ao soltar.</p>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => syncSocd(!socdEnabled)}\\n\\t\\t\\t\\t\\t\\t\\t\\tdisabled={busy === 'socd'}\\n\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-8 py-4 rounded-2xl font-bold text-base transition-all duration-300 shadow-xl {socdEnabled ? 'bg-rose-500 hover:bg-rose-600 text-white shadow-rose-500/20' : 'bg-cyan-500 hover:bg-cyan-600 text-white shadow-cyan-500/20'}\\"\\n\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t{busy === 'socd' ? 'Applying...' : socdEnabled ? 'Disable SOCD' : 'Enable SOCD'}\\n\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t<div class=\\"relative z-10 mt-6 p-3.5 rounded-xl bg-amber-500/10 border border-amber-500/20 text-amber-300 text-xs flex items-center gap-3\\">\\n\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-base\\">⚠️</span>\\n\\t\\t\\t\\t\\t\\t\\t<span>Desativa manualmente antes de jogar em servidores oficiais de CS2 ou Valorant (anti-cheats podem expulsar da partida).</span>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-1 md:grid-cols-2 gap-6\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/50 rounded-2xl border border-slate-800/60 space-y-4\\">\\n\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-bold text-slate-200 flex items-center gap-2\\"><span>🎯</span> Direction Preset</h4>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-3 gap-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t{#each socdPresets as presetOption}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => selectSocdPreset(presetOption.id)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer py-2.5 rounded-xl text-sm font-bold border transition-all {socdPreset === presetOption.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-800/40 text-slate-400 border-slate-700/40 hover:bg-slate-800'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{presetOption.label}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-2 gap-3 pt-2\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t{#each dirLabels as dir, i}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center justify-between p-3 bg-slate-800/30 rounded-xl border border-slate-700/30\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<span class=\\"text-xs text-slate-400 font-semibold\\">{dir}</span>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => (listeningTarget = \`dir-\${i}\`)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-3 py-1 rounded-lg text-xs font-mono font-bold border transition-colors {listeningTarget === \`dir-\${i}\` ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{listeningTarget === \`dir-\${i}\`\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t? 'Press key...'\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t: socdPreset === 'wasd'\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t? ['A', 'D', 'W', 'S'][i]\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t: socdPreset === 'arrows'\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t? ['← Left', '→ Right', '↑ Up', '↓ Down'][i]\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t: vkToLabel(socdCustomBinds[i] ?? 0)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t{/each}\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-900/50 rounded-2xl border border-slate-800/60 space-y-4\\">\\n\\t\\t\\t\\t\\t\\t\\t<h4 class=\\"font-bold text-slate-200 flex items-center gap-2\\"><span>🛠️</span> Utility Binds</h4>\\n\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 bg-slate-800/30 rounded-xl border border-slate-700/30 flex items-center justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-sm font-semibold text-slate-200\\">Hold to Suspend</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-0.5\\">Pausa o SOCD enquanto esta tecla estiver premida</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-1.5\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => (listeningTarget = 'disable')}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-3 py-1.5 rounded-lg text-xs font-mono font-bold border {listeningTarget === 'disable' ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{listeningTarget === 'disable' ? 'Press...' : vkToLabel(socdDisableBind)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if socdDisableBind !== 0}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => {\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tsocdDisableBind = 0;\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tif (socdEnabled) syncSocd(true);\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t}}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ttitle=\\"Remover tecla\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-2 py-1.5 rounded-lg text-xs bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-400\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t✕\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-4 bg-slate-800/30 rounded-xl border border-slate-700/30 flex items-center justify-between gap-4\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t<div>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-sm font-semibold text-slate-200\\">Remap ESC Key</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-xs text-slate-500 mt-0.5\\">Envia o scancode de ESC ao premir esta tecla</p>\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t\\t<div class=\\"flex items-center gap-1.5\\">\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => (listeningTarget = 'esc')}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-3 py-1.5 rounded-lg text-xs font-mono font-bold border {listeningTarget === 'esc' ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t{listeningTarget === 'esc' ? 'Press...' : vkToLabel(socdEscBind)}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{#if socdEscBind !== 0}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t<button\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ton:click={() => {\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tsocdEscBind = 0;\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tif (socdEnabled) syncSocd(true);\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t}}\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\ttitle=\\"Remover tecla\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\tclass=\\"cursor-pointer px-2 py-1.5 rounded-lg text-xs bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-400\\"\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t✕\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t\\t\\t\\t{/if}\\n\\t\\t\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t\\t\\t</div>\\n\\n\\t\\t\\t\\t\\t\\t\\t<p class=\\"text-[11px] text-slate-500 pt-1\\">\\n\\t\\t\\t\\t\\t\\t\\t\\tCréditos: lógica baseada no <span class=\\"text-slate-300 font-medium\\">hitboxer v0.0.8</span> (Valentin Ignatev).\\n\\t\\t\\t\\t\\t\\t\\t</p>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\n\\t\\t\\t{#if activeTab === 'cleaner'}\\n\\t\\t\\t\\t<div class=\\"max-w-3xl mx-auto\\">\\n\\t\\t\\t\\t\\t<div class=\\"bg-slate-900/40 rounded-3xl border border-slate-800/60 p-8 text-center\\">\\n\\t\\t\\t\\t\\t\\t<div class=\\"w-24 h-24 bg-emerald-500/10 rounded-full flex items-center justify-center text-5xl mx-auto mb-6\\">🧹</div>\\n\\t\\t\\t\\t\\t\\t<h2 class=\\"text-2xl font-bold\\">System Purge</h2>\\n\\t\\t\\t\\t\\t\\t<p class=\\"text-slate-500 mt-2 mb-8\\">Delete temporary files, log dumps, and browser cache to reduce disk overhead.</p>\\n\\t\\t\\t\\t\\t\\t<button on:click={() => run('clean', () => actions.cleanCache())} disabled={busy === 'clean'} class=\\"px-12 py-4 bg-emerald-500 hover:bg-emerald-600 text-white rounded-2xl font-bold text-lg shadow-xl shadow-emerald-500/20 transition-all\\">\\n\\t\\t\\t\\t\\t\\t\\t{busy === 'clean' ? 'Purging Files...' : 'Run Deep Clean'}\\n\\t\\t\\t\\t\\t\\t</button>\\n\\t\\t\\t\\t\\t\\t<div class=\\"grid grid-cols-3 gap-4 mt-12\\">\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20\\"><span class=\\"text-2xl block mb-2\\">🪟</span><p class=\\"text-xs font-bold text-slate-300 uppercase tracking-widest\\">Win Temp</p><p class=\\"text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1\\"><span>●</span> READY</p></div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20\\"><span class=\\"text-2xl block mb-2\\">🌐</span><p class=\\"text-xs font-bold text-slate-300 uppercase tracking-widest\\">App Cache</p><p class=\\"text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1\\"><span>●</span> READY</p></div>\\n\\t\\t\\t\\t\\t\\t\\t<div class=\\"p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20\\"><span class=\\"text-2xl block mb-2\\">📜</span><p class=\\"text-xs font-bold text-slate-300 uppercase tracking-widest\\">Log Dumps</p><p class=\\"text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1\\"><span>●</span> READY</p></div>\\n\\t\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t\\t</div>\\n\\t\\t\\t\\t</div>\\n\\t\\t\\t{/if}\\n\\t\\t</div>\\n\\t</main>\\n</div>\\n\\n<style>\\n\\t:global(body) { background: #020617; -webkit-user-select: none; -moz-user-select: none; user-select: none; }\\n\\t::-webkit-scrollbar { width: 6px; }\\n\\t::-webkit-scrollbar-track { background: transparent; }\\n\\t::-webkit-scrollbar-thumb { background: rgba(51, 65, 85, 0.4); border-radius: 10px; }\\n\\t::-webkit-scrollbar-thumb:hover { background: rgba(148, 163, 184, 0.4); }\\n</style>"],"names":[],"mappings":"AAuiCS,IAAM,CAAE,UAAU,CAAE,OAAO,CAAE,mBAAmB,CAAE,IAAI,CAAE,gBAAgB,CAAE,IAAI,CAAE,WAAW,CAAE,IAAM,eAC3G,mBAAoB,CAAE,KAAK,CAAE,GAAK,eAClC,yBAA0B,CAAE,UAAU,CAAE,WAAa,eACrD,yBAA0B,CAAE,UAAU,CAAE,KAAK,EAAE,CAAC,CAAC,EAAE,CAAC,CAAC,EAAE,CAAC,CAAC,GAAG,CAAC,CAAE,aAAa,CAAE,IAAM,eACpF,yBAAyB,MAAO,CAAE,UAAU,CAAE,KAAK,GAAG,CAAC,CAAC,GAAG,CAAC,CAAC,GAAG,CAAC,CAAC,GAAG,CAAG"}`
};
const Page = create_ssr_component(($$result, $$props, $$bindings, slots) => {
  let filteredOptimizations;
  let accountEmail;
  let accountOffline;
  let ramUsedPercent;
  let liveGames;
  let $detectedGames, $$unsubscribe_detectedGames;
  let $session, $$unsubscribe_session;
  let $gameProfiles, $$unsubscribe_gameProfiles;
  let $boosterState, $$unsubscribe_boosterState;
  let $systemStatus, $$unsubscribe_systemStatus;
  let $optimizations, $$unsubscribe_optimizations;
  $$unsubscribe_detectedGames = subscribe(detectedGames, (value) => $detectedGames = value);
  $$unsubscribe_session = subscribe(session, (value) => $session = value);
  $$unsubscribe_gameProfiles = subscribe(gameProfiles, (value) => $gameProfiles = value);
  $$unsubscribe_boosterState = subscribe(boosterState, (value) => $boosterState = value);
  $$unsubscribe_systemStatus = subscribe(systemStatus, (value) => $systemStatus = value);
  $$unsubscribe_optimizations = subscribe(optimizations, (value) => $optimizations = value);
  let status;
  let booster;
  let profiles;
  let busy = "";
  let message = "";
  let activeTab = "dashboard";
  let affinityInitialized = false;
  let cpuHistory = [];
  let ramHistory = [];
  let selectedCategory = "all";
  let query = "";
  const optimizationCategories = [
    {
      id: "cpu",
      label: "CPU",
      icon: "🧠",
      blurb: "Scheduling, power and boost behaviour"
    },
    {
      id: "gpu",
      label: "GPU",
      icon: "🎮",
      blurb: "Frame pacing, overlays and scheduling"
    },
    {
      id: "windows",
      label: "Windows",
      icon: "🪟",
      blurb: "Visual effects, telemetry and input"
    },
    {
      id: "network",
      label: "Network",
      icon: "🌐",
      blurb: "TCP stack, throttling and latency"
    },
    {
      id: "services",
      label: "Services",
      icon: "🧩",
      blurb: "Background Windows services"
    }
  ];
  const tabs = [
    {
      id: "dashboard",
      label: "Dashboard",
      icon: "🏠"
    },
    {
      id: "booster",
      label: "Game Boost",
      icon: "🚀"
    },
    {
      id: "optimizer",
      label: "Optimizer",
      icon: "⚙️"
    },
    {
      id: "profiles",
      label: "Profiles",
      icon: "🎯"
    },
    {
      id: "network",
      label: "Network",
      icon: "🌐"
    },
    {
      id: "socd",
      label: "SOCD Cleaner",
      icon: "⌨️"
    },
    {
      id: "cleaner",
      label: "Cleaner",
      icon: "🧹"
    }
  ];
  const colorForValue = (value, thresholds) => {
    const warning = thresholds[0] ?? 50;
    const critical = thresholds[1] ?? 80;
    if (value > critical) return "red";
    if (value > warning) return "yellow";
    return "green";
  };
  async function run(label, fn) {
    busy = label;
    message = "";
    try {
      message = await fn();
    } finally {
      busy = "";
    }
  }
  $$result.css.add(css);
  filteredOptimizations = $optimizations.filter((opt) => {
    const matchesCategory = selectedCategory === "all";
    const q = query.trim().toLowerCase();
    const matchesQuery = !q || opt.name.toLowerCase().includes(q) || opt.description.toLowerCase().includes(q);
    return matchesCategory && matchesQuery;
  });
  optimizationCategories.map((category) => ({
    ...category,
    items: filteredOptimizations.filter((opt) => opt.category === category.id)
  })).filter((group) => group.items.length > 0);
  $optimizations.filter((opt) => opt.supported && opt.applied).length;
  $optimizations.filter((opt) => opt.supported).length;
  optimizationCategories.reduce(
    (acc, category) => {
      const items = $optimizations.filter((opt) => opt.category === category.id && opt.supported);
      acc[category.id] = `${items.filter((opt) => opt.applied).length}/${items.length}`;
      return acc;
    },
    {}
  );
  status = $systemStatus;
  booster = $boosterState;
  profiles = $gameProfiles;
  accountEmail = $session.status === "ready" ? $session.email : "";
  accountOffline = $session.status === "ready" ? $session.offline : false;
  ramUsedPercent = status && status.memory_total > 0 ? status.memory_usage / status.memory_total * 100 : 0;
  liveGames = booster.auto_boost_game ? [booster.auto_boost_game] : $detectedGames;
  booster.purge_threshold_mb || 2048;
  {
    if (!affinityInitialized && profiles.length > 0) {
      const next = {};
      for (const profile of profiles) {
        next[profile.process_name] = {
          mode: profile.affinity_mode ?? "all",
          cores: profile.affinity_cores ?? []
        };
      }
      affinityInitialized = true;
    }
  }
  $$unsubscribe_detectedGames();
  $$unsubscribe_session();
  $$unsubscribe_gameProfiles();
  $$unsubscribe_boosterState();
  $$unsubscribe_systemStatus();
  $$unsubscribe_optimizations();
  return ` <div class="flex h-screen bg-slate-950 text-slate-100 overflow-hidden svelte-rrobva"><aside class="w-64 bg-slate-900/50 border-r border-slate-800 flex flex-col z-20 svelte-rrobva"><div class="p-6 flex items-center gap-3 svelte-rrobva" data-svelte-h="svelte-12juwmu"><div class="w-10 h-10 rounded-xl overflow-hidden shadow-lg shadow-cyan-500/20 ring-1 ring-white/10 svelte-rrobva"><img src="/icon.png" alt="OTM" class="w-full h-full object-cover svelte-rrobva"></div> <h1 class="text-xl font-bold tracking-tight svelte-rrobva">OTM <span class="text-cyan-400 svelte-rrobva">Pro</span></h1></div> <nav class="flex-1 px-4 py-4 space-y-2 svelte-rrobva">${each(tabs, (tab) => {
    return `<button class="${"w-full flex items-center gap-3 px-4 py-3 rounded-xl transition-all duration-200 " + escape(
      activeTab === tab.id ? "bg-cyan-500/10 text-cyan-400 border border-cyan-500/20" : "text-slate-400 hover:bg-slate-800 hover:text-slate-200",
      true
    ) + " svelte-rrobva"}"><span class="text-xl svelte-rrobva">${escape(tab.icon)}</span> <span class="font-medium svelte-rrobva">${escape(tab.label)}</span> ${activeTab === tab.id ? `<div class="ml-auto w-1.5 h-1.5 rounded-full bg-cyan-400 svelte-rrobva"></div>` : ``} </button>`;
  })}</nav> <div class="p-4 border-t border-slate-800 svelte-rrobva"><div class="bg-slate-800/40 rounded-xl p-3 mb-3 svelte-rrobva"><p class="text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2 svelte-rrobva" data-svelte-h="svelte-3ca2bn">License</p> <p class="text-xs text-slate-300 truncate svelte-rrobva"${add_attribute("title", accountEmail, 0)}>${escape(accountEmail)}</p> <div class="flex items-center justify-between mt-1 svelte-rrobva"><span class="text-[10px] text-cyan-400 font-semibold uppercase svelte-rrobva" data-svelte-h="svelte-11eaeqg">Licensed</span> ${accountOffline ? `<span class="text-[10px] text-amber-400 font-semibold svelte-rrobva" data-svelte-h="svelte-1awgmcb">Offline · 24h</span>` : `<span class="text-[10px] text-emerald-400 font-semibold svelte-rrobva" data-svelte-h="svelte-jp25cv">Online</span>`}</div> <button class="mt-2 w-full text-[11px] py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700/50 text-slate-400 hover:text-slate-200 transition-colors svelte-rrobva" data-svelte-h="svelte-fmc58n">Sign out</button></div> <div class="bg-slate-800/40 rounded-xl p-3 svelte-rrobva" data-svelte-h="svelte-1wn5nr7"><p class="text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2 svelte-rrobva">Engine Status</p> <div class="flex items-center gap-2 svelte-rrobva"><div class="w-2 h-2 rounded-full bg-emerald-500 animate-pulse svelte-rrobva"></div> <span class="text-xs text-emerald-400 font-medium svelte-rrobva">System Linked</span></div> <p class="text-[10px] text-slate-600 mt-2 leading-snug svelte-rrobva">Minimiza ou fecha para enviar para a bandeja. Para sair, usa o menu do ícone.</p></div></div></aside> <main class="flex-1 flex flex-col relative overflow-hidden svelte-rrobva"><header class="h-16 border-b border-slate-800/50 flex items-center justify-between px-8 bg-slate-900/20 backdrop-blur-md svelte-rrobva"><div class="flex items-center gap-2 svelte-rrobva"><span class="text-slate-500 capitalize svelte-rrobva">${escape(activeTab)}</span> <span class="text-slate-700 svelte-rrobva" data-svelte-h="svelte-22cw8l">/</span> <span class="text-slate-200 font-medium svelte-rrobva">${escape(tabs.find((t) => t.id === activeTab)?.label)}</span></div> <div class="flex items-center gap-3 svelte-rrobva">${``} <div class="flex items-center gap-2 px-3 py-1.5 bg-slate-800/50 rounded-lg border border-slate-700/50 svelte-rrobva"><span class="${"w-2 h-2 rounded-full " + escape(booster.is_boosting ? "bg-cyan-400" : "bg-slate-600", true) + " svelte-rrobva"}"></span> <span class="text-xs font-semibold svelte-rrobva">${escape(booster.is_boosting ? "BOOST ACTIVE" : "SYSTEM NORMAL")}</span></div></div></header> <div class="flex-1 overflow-y-auto p-8 svelte-rrobva">${message ? `<div class="mb-6 px-4 py-3 rounded-xl bg-cyan-500/10 border border-cyan-500/20 text-cyan-200 text-sm flex items-center gap-3 svelte-rrobva"><span class="text-lg svelte-rrobva" data-svelte-h="svelte-1pslz5u">✨</span> ${escape(message)} <button class="ml-auto text-cyan-500 hover:text-cyan-300 svelte-rrobva" data-svelte-h="svelte-1ufd5nj">✕</button></div>` : ``} ${`<div class="grid grid-cols-1 md:grid-cols-3 gap-6 mb-8 svelte-rrobva">${validate_component(StatusCard, "StatusCard").$$render(
    $$result,
    {
      label: "CPU Load",
      value: status.cpu_usage.toFixed(1) + "%",
      icon: "⚡",
      progress: status.cpu_usage,
      history: cpuHistory,
      color: colorForValue(status.cpu_usage, [50, 80])
    },
    {},
    {}
  )} ${validate_component(StatusCard, "StatusCard").$$render(
    $$result,
    {
      label: "RAM Used",
      value: `${(status.memory_usage / 1024 / 1024 / 1024).toFixed(1)} GB`,
      hint: `of ${(status.memory_total / 1024 / 1024 / 1024).toFixed(1)} GB`,
      icon: "📊",
      progress: ramUsedPercent,
      history: ramHistory,
      color: colorForValue(ramUsedPercent, [60, 85])
    },
    {},
    {}
  )} ${validate_component(StatusCard, "StatusCard").$$render(
    $$result,
    {
      label: "Engine Uptime",
      value: status.uptime,
      icon: "⏱️"
    },
    {},
    {}
  )}</div> <div class="grid grid-cols-1 lg:grid-cols-2 gap-8 svelte-rrobva">${validate_component(SectionCard, "SectionCard").$$render($$result, { title: "Active Boost", icon: "🚀" }, {}, {
    default: () => {
      return `<div class="flex items-center justify-between p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30 mb-3 svelte-rrobva"><div class="svelte-rrobva" data-svelte-h="svelte-1vymtjm"><h4 class="font-bold text-slate-200 svelte-rrobva">System Performance</h4><p class="text-xs text-slate-500 mt-1 svelte-rrobva">Suspend non-essential background processes</p></div> <button ${busy === "booster" ? "disabled" : ""} class="${"relative inline-flex h-6 w-11 items-center rounded-full " + escape(booster.is_boosting ? "bg-cyan-500" : "bg-slate-700", true) + " svelte-rrobva"}"><span class="${"inline-block h-4 w-4 transform rounded-full bg-white " + escape(booster.is_boosting ? "translate-x-6" : "translate-x-1", true) + " svelte-rrobva"}"></span></button></div> <div class="flex items-center justify-between px-4 py-3 bg-slate-800/20 rounded-xl border border-slate-700/20 mb-4 svelte-rrobva"><div class="svelte-rrobva" data-svelte-h="svelte-12ke8so"><h4 class="font-bold text-slate-200 text-sm svelte-rrobva">Auto Boost</h4><p class="text-xs text-slate-500 mt-1 svelte-rrobva">Ativa ao detetar FiveM, GTA V e outros jogos</p></div> ${validate_component(ToggleSwitch, "ToggleSwitch").$$render(
        $$result,
        {
          checked: booster.auto_boost,
          disabled: busy === "auto",
          onEvent: (checked) => run("auto", () => actions.setAutoBoost(checked))
        },
        {},
        {}
      )}</div> ${booster.is_boosting ? `<div class="space-y-2 svelte-rrobva"><p class="text-[10px] text-slate-500 uppercase font-bold tracking-widest svelte-rrobva" data-svelte-h="svelte-13h3fy5">Running Ops</p> <div class="p-3 bg-cyan-500/5 rounded-xl border border-cyan-500/10 space-y-1 svelte-rrobva"><p class="text-xs text-cyan-300 flex items-center gap-2 svelte-rrobva"><span class="w-1.5 h-1.5 rounded-full bg-cyan-400 svelte-rrobva"></span>${escape(booster.suspended_processes.length)} Processes optimized for gaming</p> <p class="text-xs text-cyan-300/80 flex items-center gap-2 svelte-rrobva"><span class="w-1.5 h-1.5 rounded-full bg-cyan-400 svelte-rrobva"></span>${escape(booster.freed_memory_mb)} MB RAM freed</p> ${booster.auto_boost_game ? `<p class="text-[10px] text-slate-500 mt-1 svelte-rrobva">Ativado automaticamente: ${escape(booster.auto_boost_game)}</p>` : ``}</div></div>` : ``}`;
    }
  })} ${validate_component(SectionCard, "SectionCard").$$render($$result, { title: "Live Detection", icon: "🔍" }, {}, {
    default: () => {
      return `<button ${busy === "detect" ? "disabled" : ""} class="w-full py-3 bg-slate-800 hover:bg-slate-700 rounded-xl font-bold transition-all border border-slate-700/50 mb-4 svelte-rrobva">${escape(busy === "detect" ? "Scanning Environment..." : "Manual Environment Scan")}</button> <div class="min-h-[100px] flex flex-col items-center justify-center text-slate-500 text-sm svelte-rrobva">${liveGames.length > 0 ? `<div class="w-full space-y-2 svelte-rrobva">${each(liveGames, (game) => {
        return `<div class="flex items-center gap-3 p-3 bg-emerald-500/5 border border-emerald-500/10 rounded-xl svelte-rrobva"><div class="w-8 h-8 bg-emerald-500/20 rounded-lg flex items-center justify-center text-emerald-400 svelte-rrobva" data-svelte-h="svelte-uur80o">🎮</div> <span class="text-emerald-300 font-medium svelte-rrobva">${escape(game)}</span> <span class="ml-auto text-[10px] bg-emerald-500/20 px-2 py-0.5 rounded text-emerald-400 uppercase font-bold svelte-rrobva" data-svelte-h="svelte-no0mhg">In Game</span> </div>`;
      })}</div>` : `<p class="svelte-rrobva" data-svelte-h="svelte-1qw5x58">No active games detected.</p>`}</div>`;
    }
  })}</div>`} ${``} ${``} ${``} ${``} ${``} ${``}</div></main> </div>`;
});
export {
  Page as default
};
