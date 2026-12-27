<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { systemStatus, boosterState, gameProfiles, detectedGames, optimizations, actions } from '../lib/stores/appStore';
	import { session, authActions } from '../lib/stores/licenseStore';
	import type { SystemStatus, BoosterState, GameProfile, OptimizationInfo, OptimizationCategory, AffinityMode, CpuTopology, PowerStatus, NetworkTargetResult } from '../lib/types';
	import StatusCard from '../lib/components/StatusCard.svelte';
	import SectionCard from '../lib/components/SectionCard.svelte';
	import ToggleSwitch from '../lib/components/ToggleSwitch.svelte';

	let status: SystemStatus;
	let booster: BoosterState;
	let profiles: GameProfile[];
	let busy = '';
	let message = '';
	let activeTab = 'dashboard';

	// -------------------------------------------------------------------------
	// Auto-Purge, whitelist, power, affinity and network state
	// -------------------------------------------------------------------------
	let purgeThreshold = 2048;

	let customWhitelist: string[] = [];
	let whitelistInput = '';
	let whitelistBusy = false;

	let powerStatus: PowerStatus | null = null;
	let powerBusy = '';

	let cpuTopology: CpuTopology | null = null;
	let affinityByProcess: Record<string, { mode: AffinityMode; cores: number[] }> = {};
	let affinityInitialized = false;

	const affinityModes: { id: AffinityMode; label: string }[] = [
		{ id: 'all', label: 'All' },
		{ id: 'physical', label: 'Physical' },
		{ id: 'custom', label: 'Custom' }
	];

	let networkResults: NetworkTargetResult[] = [];
	let networkBusy = false;
	let dnsBusy = false;
	let dnsProvider = 'dhcp';

	const dnsOptions: { id: string; label: string; ips: string }[] = [
		{ id: 'cloudflare', label: 'Cloudflare', ips: '1.1.1.1 · 1.0.0.1' },
		{ id: 'google', label: 'Google', ips: '8.8.8.8 · 8.8.4.4' },
		{ id: 'quad9', label: 'Quad9', ips: '9.9.9.9 · 149.112.112.112' },
		{ id: 'dhcp', label: 'Automatic', ips: 'DHCP' }
	];

	let importInput: HTMLInputElement | null = null;

	const HISTORY_LENGTH = 60;
	let cpuHistory: number[] = [];
	let ramHistory: number[] = [];

	type CategoryId = OptimizationCategory;
	type CategoryFilter = 'all' | CategoryId;

	let selectedCategory: CategoryFilter = 'all';
	let query = '';

	const optimizationCategories: {
		id: CategoryId;
		label: string;
		icon: string;
		blurb: string;
	}[] = [
		{ id: 'cpu', label: 'CPU', icon: '🧠', blurb: 'Scheduling, power and boost behaviour' },
		{ id: 'gpu', label: 'GPU', icon: '🎮', blurb: 'Frame pacing, overlays and scheduling' },
		{ id: 'windows', label: 'Windows', icon: '🪟', blurb: 'Visual effects, telemetry and input' },
		{ id: 'network', label: 'Network', icon: '🌐', blurb: 'TCP stack, throttling and latency' },
		{ id: 'services', label: 'Services', icon: '🧩', blurb: 'Background Windows services' }
	];

	const riskMeta: Record<string, { label: string; className: string }> = {
		safe: { label: 'Safe', className: 'bg-emerald-500/10 text-emerald-400 border-emerald-500/20' },
		moderate: { label: 'Moderate', className: 'bg-amber-500/10 text-amber-400 border-amber-500/20' },
		advanced: { label: 'Advanced', className: 'bg-rose-500/10 text-rose-400 border-rose-500/20' }
	};

	$: filteredOptimizations = $optimizations.filter((opt) => {
		const matchesCategory = selectedCategory === 'all' || opt.category === selectedCategory;
		const q = query.trim().toLowerCase();
		const matchesQuery = !q || opt.name.toLowerCase().includes(q) || opt.description.toLowerCase().includes(q);
		return matchesCategory && matchesQuery;
	});

	$: optimizationGroups = optimizationCategories
		.map((category) => ({
			...category,
			items: filteredOptimizations.filter((opt) => opt.category === category.id)
		}))
		.filter((group) => group.items.length > 0);

	$: appliedCount = $optimizations.filter((opt) => opt.supported && opt.applied).length;
	$: totalCount = $optimizations.filter((opt) => opt.supported).length;
	$: selectedLabel = selectedCategory === 'all'
		? 'all categories'
		: optimizationCategories.find((c) => c.id === selectedCategory)?.label ?? '';

	$: categoryCounts = optimizationCategories.reduce<Record<string, string>>((acc, category) => {
		const items = $optimizations.filter((opt) => opt.category === category.id && opt.supported);
		acc[category.id] = `${items.filter((opt) => opt.applied).length}/${items.length}`;
		return acc;
	}, {});

	function toggleOptimization(opt: OptimizationInfo, enabled: boolean) {
		run(opt.id, () => enabled ? actions.applyOptimization(opt.id) : actions.revertOptimization(opt.id));
	}

	function runGroup(enable: boolean) {
		const label = `group-${selectedCategory}`;
		run(label, () => enable
			? actions.applyOptimizationGroup(selectedCategory)
			: actions.revertOptimizationGroup(selectedCategory));
	}

	// -------------------------------------------------------------------------
	// SOCD Cleaner (Hitboxer v0.0.8 - Manual Toggle)
	// -------------------------------------------------------------------------
	type SocdPreset = 'wasd' | 'arrows' | 'custom';
	const socdPresets: { id: SocdPreset; label: string }[] = [
		{ id: 'wasd', label: 'WASD' },
		{ id: 'arrows', label: 'Arrows' },
		{ id: 'custom', label: 'Custom' }
	];

	let socdEnabled = false;
	let socdPreset: SocdPreset = 'wasd';
	let socdCustomBinds: [number, number, number, number] = [0x41, 0x44, 0x57, 0x53]; // Left, Right, Up, Down
	let socdDisableBind = 0x45; // 'E' por defeito (0 = desativado)
	let socdEscBind = 0; // 0 = desativado
	let socdGameOnly = true; // só aplica SOCD quando um jogo está em foco
	let listeningTarget: string | null = null;

	const dirLabels = ['Left', 'Right', 'Up', 'Down'];

	function selectSocdPreset(preset: SocdPreset) {
		socdPreset = preset;
		if (socdEnabled) {
			syncSocd(true);
		} else {
			saveSocdPrefs();
		}
	}

	function saveSocdPrefs() {
		localStorage.setItem(
			'otm_socd_prefs',
			JSON.stringify({
				preset: socdPreset,
				custom_binds: socdCustomBinds,
				disable_bind: socdDisableBind,
				esc_bind: socdEscBind,
				game_only: socdGameOnly
			})
		);
	}

	function setSocdGameOnly(value: boolean) {
		socdGameOnly = value;
		if (socdEnabled) {
			syncSocd(true);
		} else {
			saveSocdPrefs();
		}
	}

	function vkToLabel(vk: number): string {
		if (!vk) return 'None';
		const map: Record<number, string> = {
			0x08: 'Backspace', 0x09: 'Tab', 0x0D: 'Enter', 0x10: 'Shift',
			0x11: 'Ctrl', 0x12: 'Alt', 0x14: 'CapsLock', 0x20: 'Space',
			0x25: '← Left', 0x26: '↑ Up', 0x27: '→ Right', 0x28: '↓ Down',
			0xA0: 'L-Shift', 0xA1: 'R-Shift', 0xA2: 'L-Ctrl', 0xA3: 'R-Ctrl',
			0xA4: 'L-Alt', 0xA5: 'R-Alt'
		};
		if (map[vk]) return map[vk];
		if ((vk >= 0x30 && vk <= 0x39) || (vk >= 0x41 && vk <= 0x5A)) {
			return String.fromCharCode(vk);
		}
		if (vk >= 0x70 && vk <= 0x7B) return `F${vk - 0x6F}`;
		return `0x${vk.toString(16).toUpperCase()}`;
	}

	async function syncSocd(nextEnabled = socdEnabled) {
		busy = 'socd';
		try {
			const active = await invoke<boolean>('set_socd_state', {
				config: {
					enabled: nextEnabled,
					preset: socdPreset,
					custom_binds: socdCustomBinds,
					disable_bind: socdDisableBind,
					esc_bind: socdEscBind,
					game_only: socdGameOnly
				}
			});
			socdEnabled = active;
			saveSocdPrefs();
			message = socdEnabled
				? socdGameOnly
					? 'SOCD Cleaner (Last Wins) ativado — apenas no jogo em foco.'
					: 'SOCD Cleaner (Last Wins) ativado.'
				: 'SOCD Cleaner desativado.';
		} catch (e) {
			message = String(e);
			socdEnabled = false;
		} finally {
			busy = '';
		}
	}

	function handleKeyCapture(e: KeyboardEvent) {
		if (!listeningTarget) return;
		e.preventDefault();
		e.stopPropagation();

		if (e.key === 'Escape') {
			listeningTarget = null;
			return;
		}

		const vk = e.keyCode;
		if (listeningTarget.startsWith('dir-')) {
			const idx = Number(listeningTarget.split('-')[1]);
			socdCustomBinds[idx] = vk;
			socdCustomBinds = [...socdCustomBinds] as [number, number, number, number];
			socdPreset = 'custom';
		} else if (listeningTarget === 'disable') {
			socdDisableBind = vk;
		} else if (listeningTarget === 'esc') {
			socdEscBind = vk;
		}

		listeningTarget = null;
		if (socdEnabled) {
			syncSocd(true);
		} else {
			saveSocdPrefs();
		}
	}

	// -------------------------------------------------------------------------
	// Game Boost extras: Auto-Purge + custom whitelist
	// -------------------------------------------------------------------------
	async function loadCustomWhitelist() {
		try {
			customWhitelist = await actions.loadCustomWhitelist();
		} catch {
			customWhitelist = [];
		}
	}

	async function addWhitelistEntry() {
		const entry = whitelistInput.trim();
		if (!entry || whitelistBusy) return;
		whitelistBusy = true;
		try {
			customWhitelist = await actions.addCustomWhitelist(entry);
			whitelistInput = '';
			message = `${entry} added to the custom whitelist.`;
		} catch (e) {
			message = `Falhou: ${e}`;
		} finally {
			whitelistBusy = false;
		}
	}

	async function removeWhitelistEntry(entry: string) {
		if (whitelistBusy) return;
		whitelistBusy = true;
		try {
			customWhitelist = await actions.removeCustomWhitelist(entry);
			message = `${entry} removed from the custom whitelist.`;
		} catch (e) {
			message = `Falhou: ${e}`;
		} finally {
			whitelistBusy = false;
		}
	}

	// -------------------------------------------------------------------------
	// Power management
	// -------------------------------------------------------------------------
	async function loadPowerStatus() {
		powerStatus = await actions.getPowerStatus();
	}

	async function runPower(label: string, fn: () => Promise<string>) {
		if (powerBusy) return;
		powerBusy = label;
		try {
			message = await fn();
			await loadPowerStatus();
		} finally {
			powerBusy = '';
		}
	}

	// -------------------------------------------------------------------------
	// CPU affinity
	// -------------------------------------------------------------------------
	function affinityFor(processName: string): { mode: AffinityMode; cores: number[] } {
		return affinityByProcess[processName] ?? { mode: 'all', cores: [] };
	}

	function setAffinityMode(processName: string, mode: AffinityMode) {
		const current = affinityFor(processName);
		affinityByProcess = {
			...affinityByProcess,
			[processName]: { mode, cores: current.cores }
		};
	}

	function toggleAffinityCore(processName: string, core: number) {
		const current = affinityFor(processName);
		const cores = current.cores.includes(core)
			? current.cores.filter((value) => value !== core)
			: [...current.cores, core].sort((a, b) => a - b);
		affinityByProcess = {
			...affinityByProcess,
			[processName]: { mode: 'custom', cores }
		};
	}

	// -------------------------------------------------------------------------
	// Network monitor + DNS
	// -------------------------------------------------------------------------
	async function refreshNetwork() {
		if (networkBusy) return;
		networkBusy = true;
		try {
			networkResults = await actions.testNetworkLatency();
		} catch (e) {
			message = `Falhou: ${e}`;
		} finally {
			networkBusy = false;
		}
	}

	async function switchDns(provider: string) {
		if (dnsBusy) return;
		dnsBusy = true;
		try {
			const result = await actions.setDnsProvider(provider);
			message = result;
			if (!result.startsWith('Falhou')) dnsProvider = provider;
		} finally {
			dnsBusy = false;
		}
	}

	// -------------------------------------------------------------------------
	// Profile export / import
	// -------------------------------------------------------------------------
	function openImportDialog() {
		importInput?.click();
	}

	async function handleImportFile(event: Event) {
		const input = event.target as HTMLInputElement;
		const file = input.files?.[0];
		input.value = '';
		if (!file || busy) return;

		busy = 'import';
		message = '';
		try {
			const text = await file.text();
			message = await actions.importProfile(text);
			customWhitelist = await actions.loadCustomWhitelist();
		} catch (e) {
			message = `Falhou: ${e}`;
		} finally {
			busy = '';
		}
	}

	function selectTab(id: string) {
		activeTab = id;
		if (id === 'network') void refreshNetwork();
		if (id === 'profiles' && !powerStatus) void loadPowerStatus();
		if (id === 'booster' && customWhitelist.length === 0) void loadCustomWhitelist();
	}

	const tabs = [
		{ id: 'dashboard', label: 'Dashboard', icon: '🏠' },
		{ id: 'booster', label: 'Game Boost', icon: '🚀' },
		{ id: 'optimizer', label: 'Optimizer', icon: '⚙️' },
		{ id: 'profiles', label: 'Profiles', icon: '🎯' },
		{ id: 'network', label: 'Network', icon: '🌐' },
		{ id: 'socd', label: 'SOCD Cleaner', icon: '⌨️' },
		{ id: 'cleaner', label: 'Cleaner', icon: '🧹' }
	];

	const colorForValue = (value: number, thresholds: number[]): 'green' | 'yellow' | 'red' => {
		const warning = thresholds[0] ?? 50;
		const critical = thresholds[1] ?? 80;
		if (value > critical) return 'red';
		if (value > warning) return 'yellow';
		return 'green';
	};

	async function run(label: string, fn: () => Promise<string>) {
		busy = label;
		message = '';
		try {
			message = await fn();
		} finally {
			busy = '';
		}
	}

	onMount(() => {
		try {
			const saved = localStorage.getItem('otm_socd_prefs');
			if (saved) {
				const parsed = JSON.parse(saved);
				if (parsed.preset) socdPreset = parsed.preset;
				if (Array.isArray(parsed.custom_binds) && parsed.custom_binds.length === 4) {
					socdCustomBinds = parsed.custom_binds;
				}
				if (typeof parsed.disable_bind === 'number') socdDisableBind = parsed.disable_bind;
				if (typeof parsed.esc_bind === 'number') socdEscBind = parsed.esc_bind;
				if (typeof parsed.game_only === 'boolean') socdGameOnly = parsed.game_only;
			}
		} catch {}

		invoke<boolean>('get_socd_state')
			.then((active) => (socdEnabled = active))
			.catch(() => {});

		let ticks = 0;
		const tick = () => {
			// Com o jogo em primeiro plano a janela perde o foco: pausar os
			// polls evita trabalho desnecessário do WebView/CPU durante o jogo.
			if (document.hidden || !document.hasFocus()) return;
			actions.fetchSystemStatus();
			if (ticks++ % 3 === 0) actions.refreshBoosterStatus();
			if (ticks % 10 === 0 && activeTab === 'network') void refreshNetwork();
		};

		const interval = setInterval(tick, 1000);
		const onVisibilityChange = () => {
			if (!document.hidden) {
				actions.fetchSystemStatus();
				actions.refreshBoosterStatus();
			}
		};
		const onWindowFocus = () => {
			actions.fetchSystemStatus();
			actions.refreshBoosterStatus();
		};
		document.addEventListener('visibilitychange', onVisibilityChange);
		window.addEventListener('focus', onWindowFocus);

		actions.fetchSystemStatus();
		actions.refreshBoosterStatus();
		actions.loadGameProfiles();
		actions.loadOptimizations();
		void loadCustomWhitelist();
		void loadPowerStatus();
		void actions.getCpuTopology().then((topology) => (cpuTopology = topology));

		const unsubscribe = systemStatus.subscribe((current) => {
			if (!current || current.memory_total === 0) return;

			const cpu = Math.max(0, Math.min(100, current.cpu_usage));
			const ramUsed = Math.max(
				0,
				Math.min(100, (current.memory_usage / current.memory_total) * 100)
			);

			cpuHistory = [...cpuHistory, cpu].slice(-HISTORY_LENGTH);
			ramHistory = [...ramHistory, ramUsed].slice(-HISTORY_LENGTH);
		});

		return () => {
			clearInterval(interval);
			document.removeEventListener('visibilitychange', onVisibilityChange);
			window.removeEventListener('focus', onWindowFocus);
			unsubscribe();
		};
	});

	$: status = $systemStatus;
	$: booster = $boosterState;
	$: profiles = $gameProfiles;
	$: accountEmail = $session.status === 'ready' ? $session.email : '';
	$: accountOffline = $session.status === 'ready' ? $session.offline : false;
	$: ramUsedPercent = status && status.memory_total > 0
		? (status.memory_usage / status.memory_total) * 100
		: 0;

	$: liveGames = booster.auto_boost_game ? [booster.auto_boost_game] : $detectedGames;
	$: purgeThreshold = booster.purge_threshold_mb || 2048;

	$: if (!affinityInitialized && profiles.length > 0) {
		const next: Record<string, { mode: AffinityMode; cores: number[] }> = {};
		for (const profile of profiles) {
			next[profile.process_name] = {
				mode: profile.affinity_mode ?? 'all',
				cores: profile.affinity_cores ?? []
			};
		}
		affinityByProcess = next;
		affinityInitialized = true;
	}
</script>

<svelte:window on:keydown={handleKeyCapture} />

<div class="flex h-screen bg-slate-950 text-slate-100 overflow-hidden">
	<aside class="w-64 bg-slate-900/50 border-r border-slate-800 flex flex-col z-20">
		<div class="p-6 flex items-center gap-3">
			<div class="w-10 h-10 rounded-xl overflow-hidden shadow-lg shadow-cyan-500/20 ring-1 ring-white/10">
				<img src="/icon.png" alt="OTM" class="w-full h-full object-cover" />
			</div>
			<h1 class="text-xl font-bold tracking-tight">OTM <span class="text-cyan-400">Pro</span></h1>
		</div>
		<nav class="flex-1 px-4 py-4 space-y-2">
			{#each tabs as tab}
				<button on:click={() => selectTab(tab.id)} class="w-full flex items-center gap-3 px-4 py-3 rounded-xl transition-all duration-200 {activeTab === tab.id ? 'bg-cyan-500/10 text-cyan-400 border border-cyan-500/20' : 'text-slate-400 hover:bg-slate-800 hover:text-slate-200'}">
					<span class="text-xl">{tab.icon}</span>
					<span class="font-medium">{tab.label}</span>
					{#if activeTab === tab.id}<div class="ml-auto w-1.5 h-1.5 rounded-full bg-cyan-400"></div>{/if}
				</button>
			{/each}
		</nav>
		<div class="p-4 border-t border-slate-800">
			<div class="bg-slate-800/40 rounded-xl p-3 mb-3">
				<p class="text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2">License</p>
				<p class="text-xs text-slate-300 truncate" title={accountEmail}>{accountEmail}</p>
				<div class="flex items-center justify-between mt-1">
					<span class="text-[10px] text-cyan-400 font-semibold uppercase">Licensed</span>
					{#if accountOffline}
						<span class="text-[10px] text-amber-400 font-semibold">Offline · 24h</span>
					{:else}
						<span class="text-[10px] text-emerald-400 font-semibold">Online</span>
					{/if}
				</div>
				<button
					on:click={() => authActions.signOut()}
					class="mt-2 w-full text-[11px] py-1.5 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700/50 text-slate-400 hover:text-slate-200 transition-colors"
				>
					Sign out
				</button>
			</div>
			<div class="bg-slate-800/40 rounded-xl p-3">
				<p class="text-[10px] text-slate-500 uppercase tracking-widest font-bold mb-2">Engine Status</p>
				<div class="flex items-center gap-2">
					<div class="w-2 h-2 rounded-full bg-emerald-500 animate-pulse"></div>
					<span class="text-xs text-emerald-400 font-medium">System Linked</span>
				</div>
				<p class="text-[10px] text-slate-600 mt-2 leading-snug">
					Minimiza ou fecha para enviar para a bandeja. Para sair, usa o menu do ícone.
				</p>
			</div>
		</div>
	</aside>

	<main class="flex-1 flex flex-col relative overflow-hidden">
		<header class="h-16 border-b border-slate-800/50 flex items-center justify-between px-8 bg-slate-900/20 backdrop-blur-md">
			<div class="flex items-center gap-2">
				<span class="text-slate-500 capitalize">{activeTab}</span>
				<span class="text-slate-700">/</span>
				<span class="text-slate-200 font-medium">{tabs.find(t => t.id === activeTab)?.label}</span>
			</div>
			<div class="flex items-center gap-3">
				{#if socdEnabled}
					<div class="flex items-center gap-2 px-3 py-1.5 bg-cyan-500/10 rounded-lg border border-cyan-500/20">
						<span class="w-2 h-2 rounded-full bg-cyan-400"></span>
						<span class="text-xs font-semibold text-cyan-300">SOCD ON</span>
					</div>
				{/if}
				<div class="flex items-center gap-2 px-3 py-1.5 bg-slate-800/50 rounded-lg border border-slate-700/50">
					<span class="w-2 h-2 rounded-full {booster.is_boosting ? 'bg-cyan-400' : 'bg-slate-600'}"></span>
					<span class="text-xs font-semibold">{booster.is_boosting ? 'BOOST ACTIVE' : 'SYSTEM NORMAL'}</span>
				</div>
			</div>
		</header>

		<div class="flex-1 overflow-y-auto p-8">
			{#if message}
				<div class="mb-6 px-4 py-3 rounded-xl bg-cyan-500/10 border border-cyan-500/20 text-cyan-200 text-sm flex items-center gap-3">
					<span class="text-lg">✨</span>
					{message}
					<button class="ml-auto text-cyan-500 hover:text-cyan-300" on:click={() => message = ''}>✕</button>
				</div>
			{/if}

			{#if activeTab === 'dashboard'}
				<div class="grid grid-cols-1 md:grid-cols-3 gap-6 mb-8">
					<StatusCard label="CPU Load" value={status.cpu_usage.toFixed(1) + '%'} icon="⚡" progress={status.cpu_usage} history={cpuHistory} color={colorForValue(status.cpu_usage, [50, 80])} />
					<StatusCard
						label="RAM Used"
						value={`${(status.memory_usage / 1024 / 1024 / 1024).toFixed(1)} GB`}
						hint={`of ${(status.memory_total / 1024 / 1024 / 1024).toFixed(1)} GB`}
						icon="📊"
						progress={ramUsedPercent}
						history={ramHistory}
						color={colorForValue(ramUsedPercent, [60, 85])}
					/>
					<StatusCard label="Engine Uptime" value={status.uptime} icon="⏱️" />
				</div>
				<div class="grid grid-cols-1 lg:grid-cols-2 gap-8">
					<SectionCard title="Active Boost" icon="🚀">
						<div class="flex items-center justify-between p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30 mb-3">
							<div><h4 class="font-bold text-slate-200">System Performance</h4><p class="text-xs text-slate-500 mt-1">Suspend non-essential background processes</p></div>
							<button on:click={() => run('booster', () => actions.toggleBooster())} disabled={busy === 'booster'} class="relative inline-flex h-6 w-11 items-center rounded-full {booster.is_boosting ? 'bg-cyan-500' : 'bg-slate-700'}">
								<span class="inline-block h-4 w-4 transform rounded-full bg-white {booster.is_boosting ? 'translate-x-6' : 'translate-x-1'}"></span>
							</button>
						</div>
						<div class="flex items-center justify-between px-4 py-3 bg-slate-800/20 rounded-xl border border-slate-700/20 mb-4">
							<div><h4 class="font-bold text-slate-200 text-sm">Auto Boost</h4><p class="text-xs text-slate-500 mt-1">Ativa ao detetar FiveM, GTA V e outros jogos</p></div>
							<ToggleSwitch checked={booster.auto_boost} disabled={busy === 'auto'} onEvent={(checked) => run('auto', () => actions.setAutoBoost(checked))} />
						</div>
						{#if booster.is_boosting}
							<div class="space-y-2">
								<p class="text-[10px] text-slate-500 uppercase font-bold tracking-widest">Running Ops</p>
								<div class="p-3 bg-cyan-500/5 rounded-xl border border-cyan-500/10 space-y-1">
									<p class="text-xs text-cyan-300 flex items-center gap-2"><span class="w-1.5 h-1.5 rounded-full bg-cyan-400"></span>{booster.suspended_processes.length} Processes optimized for gaming</p>
									<p class="text-xs text-cyan-300/80 flex items-center gap-2"><span class="w-1.5 h-1.5 rounded-full bg-cyan-400"></span>{booster.freed_memory_mb} MB RAM freed</p>
									{#if booster.auto_boost_game}
										<p class="text-[10px] text-slate-500 mt-1">Ativado automaticamente: {booster.auto_boost_game}</p>
									{/if}
								</div>
							</div>
						{/if}
					</SectionCard>
					<SectionCard title="Live Detection" icon="🔍">
						<button on:click={() => run('detect', () => actions.detectGames())} disabled={busy === 'detect'} class="w-full py-3 bg-slate-800 hover:bg-slate-700 rounded-xl font-bold transition-all border border-slate-700/50 mb-4">
							{busy === 'detect' ? 'Scanning Environment...' : 'Manual Environment Scan'}
						</button>
						<div class="min-h-[100px] flex flex-col items-center justify-center text-slate-500 text-sm">
							{#if liveGames.length > 0}
								<div class="w-full space-y-2">
									{#each liveGames as game}
										<div class="flex items-center gap-3 p-3 bg-emerald-500/5 border border-emerald-500/10 rounded-xl">
											<div class="w-8 h-8 bg-emerald-500/20 rounded-lg flex items-center justify-center text-emerald-400">🎮</div>
											<span class="text-emerald-300 font-medium">{game}</span>
											<span class="ml-auto text-[10px] bg-emerald-500/20 px-2 py-0.5 rounded text-emerald-400 uppercase font-bold">In Game</span>
										</div>
									{/each}
								</div>
							{:else}
								<p>No active games detected.</p>
							{/if}
						</div>
					</SectionCard>
				</div>
			{/if}

			{#if activeTab === 'booster'}
				<div class="max-w-4xl mx-auto space-y-6">
					<div class="bg-gradient-to-br from-slate-900 to-slate-950 p-8 rounded-3xl border border-slate-800 shadow-2xl relative overflow-hidden">
						<div class="absolute top-0 right-0 p-8 opacity-10 pointer-events-none select-none"><span class="text-9xl">🚀</span></div>
						<div class="relative z-10">
							<h2 class="text-3xl font-bold mb-2">Game Boost Engine</h2>
							<p class="text-slate-400 mb-8 max-w-lg">Suspende aplicações em segundo plano (sem as fechar) e liberta RAM para o jogo. Com o Auto Boost ligado, arranca sozinho quando deteta FiveM ou outro jogo. Tudo é retomado ao desligar o boost ou ao sair da app.</p>
							<div class="flex items-center gap-6">
								<button on:click={() => run('booster', () => actions.toggleBooster())} disabled={busy === 'booster'} class="cursor-pointer px-10 py-4 rounded-2xl font-bold text-lg transition-all duration-300 shadow-xl {booster.is_boosting ? 'bg-rose-500 hover:bg-rose-600 text-white shadow-rose-500/20' : 'bg-cyan-500 hover:bg-cyan-600 text-white shadow-cyan-500/20'}">
									{busy === 'booster' ? 'Processing...' : booster.is_boosting ? 'Disable Engine' : 'Activate Engine'}
								</button>
								<div class="space-y-1">
									<p class="text-sm font-semibold text-slate-300 uppercase tracking-wider">Engine State</p>
									<div class="flex items-center gap-2">
										<div class="w-2.5 h-2.5 rounded-full {booster.is_boosting ? 'bg-cyan-400 shadow-[0_0_10px_#22d3ee]' : 'bg-slate-700'}"></div>
										<span class="font-bold {booster.is_boosting ? 'text-cyan-400' : 'text-slate-500'}">{booster.is_boosting ? 'MAXIMUM PERFORMANCE' : 'READY FOR BOOST'}</span>
									</div>
								</div>
							</div>
							<div class="mt-8 grid grid-cols-1 md:grid-cols-2 gap-4">
								<div class="flex items-center justify-between p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30">
									<div>
										<p class="font-bold text-slate-200">Auto Boost</p>
										<p class="text-xs text-slate-500 mt-1">Liga sozinho quando deteta FiveM, GTA V, CS2, etc.</p>
									</div>
									<ToggleSwitch checked={booster.auto_boost} disabled={busy === 'auto'} onEvent={(checked) => run('auto', () => actions.setAutoBoost(checked))} />
								</div>
								<button on:click={() => run('freemem', () => actions.freeMemoryNow())} disabled={busy === 'freemem'} class="cursor-pointer flex items-center justify-between p-4 bg-slate-800/30 hover:bg-slate-800/60 rounded-2xl border border-slate-700/30 transition-all disabled:opacity-50">
									<div class="text-left">
										<p class="font-bold text-slate-200">Free RAM Now</p>
										<p class="text-xs text-slate-500 mt-1">Move páginas para a lista de standby e liberta RAM física.</p>
									</div>
									<span class="text-2xl">{busy === 'freemem' ? '⏳' : '🧠'}</span>
								</button>
							</div>
							<div class="mt-4 p-4 bg-slate-800/30 rounded-2xl border border-slate-700/30">
								<div class="flex items-center justify-between gap-4">
									<div>
										<p class="font-bold text-slate-200">Auto-Purge RAM</p>
										<p class="text-xs text-slate-500 mt-1">Limpa working sets quando a RAM livre descer abaixo de {purgeThreshold} MB (máx. 1x por minuto).</p>
									</div>
									<ToggleSwitch checked={booster.auto_purge} disabled={busy === 'purge'} onEvent={(checked) => run('purge', () => actions.setAutoPurge(checked, purgeThreshold))} />
								</div>
								<div class="flex flex-wrap gap-2 mt-3">
									{#each [1024, 2048, 4096] as threshold}
										<button
											on:click={() => run('purge', () => actions.setAutoPurge(booster.auto_purge, threshold))}
											disabled={busy === 'purge'}
											class="px-3 py-1.5 rounded-lg text-xs font-bold border transition-colors {booster.purge_threshold_mb === threshold ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-700/40 hover:border-slate-600'}"
										>
											{threshold} MB
										</button>
									{/each}
								</div>
							</div>
							{#if booster.is_boosting && booster.auto_boost_game}
								<p class="text-xs text-cyan-300/80 mt-4">Ativado automaticamente por <span class="font-bold">{booster.auto_boost_game}</span>.</p>
							{/if}
						</div>
					</div>
					<div class="p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50">
						<div class="flex items-center justify-between gap-3 mb-2">
							<h4 class="font-bold text-slate-200 flex items-center gap-2"><span>🛡️</span> Custom Whitelist</h4>
							<span class="text-[10px] font-bold uppercase tracking-widest text-slate-500">{customWhitelist.length} exclusion(s)</span>
						</div>
						<p class="text-xs text-slate-500">Executáveis que nunca são suspensos nem têm a RAM limpa. Sem limite de entradas; nomes com espaços também são aceites. Guardado em <span class="font-mono text-slate-400">%LOCALAPPDATA%\OTM\custom_whitelist.json</span>.</p>
						<div class="flex gap-2 mt-4">
							<input
								bind:value={whitelistInput}
								on:keydown={(event) => { if (event.key === 'Enter') addWhitelistEntry(); }}
								placeholder="spotify.exe"
								class="flex-1 bg-slate-900/60 border border-slate-700/60 rounded-xl px-3 py-2 text-sm text-slate-200 placeholder:text-slate-600 focus:outline-none focus:border-cyan-500/40"
							/>
							<button
								on:click={addWhitelistEntry}
								disabled={whitelistBusy || !whitelistInput.trim()}
								class="px-4 py-2 rounded-xl bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white border border-cyan-500/20 font-bold text-sm transition-all disabled:opacity-40"
							>
								Add
							</button>
						</div>
						<div class="flex flex-wrap gap-2 mt-3">
							{#each customWhitelist as entry}
								<span class="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-slate-800/60 border border-slate-700/50 text-xs font-mono text-slate-300">
									{entry}
									<button on:click={() => removeWhitelistEntry(entry)} disabled={whitelistBusy} title="Remove" class="text-slate-500 hover:text-rose-400 transition-colors">✕</button>
								</span>
							{/each}
							{#if customWhitelist.length === 0}
								<p class="text-xs text-slate-600 italic">No custom exclusions yet.</p>
							{/if}
						</div>
					</div>
					<div class="grid grid-cols-1 md:grid-cols-2 gap-6">
						<div class="p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50">
							<h4 class="font-bold text-slate-200 mb-4 flex items-center gap-2"><span>⚙️</span> Engine Features</h4>
							<ul class="space-y-3">
								<li class="flex items-start gap-3"><div class="w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5"></div><div><p class="text-sm font-semibold text-slate-200">Process Suspension</p><p class="text-xs text-slate-500">Freezes background apps without closing them</p></div></li>
								<li class="flex items-start gap-3"><div class="w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5"></div><div><p class="text-sm font-semibold text-slate-200">Auto Game Detection</p><p class="text-xs text-slate-500">Starts when FiveM, GTA V, CS2 or another profile is detected</p></div></li>
								<li class="flex items-start gap-3"><div class="w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5"></div><div><p class="text-sm font-semibold text-slate-200">RAM Reclamation</p><p class="text-xs text-slate-500">Trims background working sets without closing anything</p></div></li>
								<li class="flex items-start gap-3"><div class="w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5"></div><div><p class="text-sm font-semibold text-slate-200">Automatic Resume</p><p class="text-xs text-slate-500">Restores everything when disabled or when OTM exits</p></div></li>
								<li class="flex items-start gap-3"><div class="w-1.5 h-1.5 rounded-full bg-cyan-500 mt-1.5"></div><div><p class="text-sm font-semibold text-slate-200">Safe Whitelist</p><p class="text-xs text-slate-500">Never touches Windows, drivers, audio, anti-cheat or the active game</p></div></li>
							</ul>
						</div>
						<div class="p-6 bg-slate-900/50 rounded-2xl border border-slate-800/50">
							<h4 class="font-bold text-slate-200 mb-4">Optimized Stats</h4>
							<div class="grid grid-cols-3 gap-4 text-center">
								<div class="p-4 bg-slate-800/30 rounded-xl"><p class="text-2xl font-bold text-cyan-400">{booster.suspended_processes.length}</p><p class="text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1">Suspended</p></div>
								<div class="p-4 bg-slate-800/30 rounded-xl"><p class="text-2xl font-bold text-cyan-400">{booster.freed_memory_mb}<span class="text-sm font-normal text-slate-500"> MB</span></p><p class="text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1">RAM Freed</p></div>
								<div class="p-4 bg-slate-800/30 rounded-xl"><p class="text-2xl font-bold {booster.is_boosting ? 'text-cyan-400' : 'text-slate-500'}">{booster.is_boosting ? 'ON' : 'OFF'}</p><p class="text-[10px] text-slate-500 uppercase font-bold tracking-widest mt-1">Engine</p></div>
							</div>
							<p class="text-[10px] text-slate-600 mt-4 leading-snug">Processos elevados (como alguns launchers) só são suspensos se o OTM correr como administrador.</p>
						</div>
					</div>
				</div>
			{/if}

			{#if activeTab === 'optimizer'}
				<div class="max-w-6xl mx-auto space-y-8">
					<div class="flex flex-wrap items-end justify-between gap-6">
						<div>
							<div class="flex items-center gap-3">
								<h2 class="text-3xl font-bold">Optimization Center</h2>
								<span class="text-xs font-bold px-3 py-1 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/20">{appliedCount}/{totalCount} active</span>
							</div>
							<p class="text-slate-500 text-sm mt-2 max-w-xl">Tweaks de sistema organizados por componente. Cada alteração pode ser revertida individualmente.</p>
						</div>
						<div class="flex flex-wrap gap-2">
							<button on:click={() => runGroup(true)} disabled={busy !== ''} class="px-5 py-2.5 rounded-xl bg-cyan-600 hover:bg-cyan-500 text-white font-bold text-sm transition-all disabled:opacity-40">
								Apply {selectedLabel}
							</button>
							<button on:click={() => runGroup(false)} disabled={busy !== ''} class="px-5 py-2.5 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 font-bold text-sm transition-all disabled:opacity-40">
								Revert {selectedLabel}
							</button>
						</div>
					</div>

					<div class="flex flex-wrap gap-2">
						<button on:click={() => run('restore-point', () => actions.createRestorePoint())} disabled={busy !== ''} class="px-4 py-2 rounded-xl text-sm font-semibold bg-emerald-500/10 text-emerald-300 border border-emerald-500/20 hover:bg-emerald-500/20 transition-colors disabled:opacity-40">
							🛡️ {busy === 'restore-point' ? 'Creating...' : 'Create Restore Point'}
						</button>
						<button on:click={() => run('export', () => actions.exportProfile())} disabled={busy !== ''} class="px-4 py-2 rounded-xl text-sm font-semibold bg-slate-900/40 text-slate-300 border border-slate-800 hover:border-slate-700 transition-colors disabled:opacity-40">
							⬇️ Export Profile
						</button>
						<button on:click={openImportDialog} disabled={busy !== ''} class="px-4 py-2 rounded-xl text-sm font-semibold bg-slate-900/40 text-slate-300 border border-slate-800 hover:border-slate-700 transition-colors disabled:opacity-40">
							⬆️ Import Profile
						</button>
						<input bind:this={importInput} on:change={handleImportFile} type="file" accept=".json,application/json" class="hidden" />
					</div>

					<div class="flex flex-wrap gap-2">
						<button on:click={() => selectedCategory = 'all'} class="px-4 py-2 rounded-xl text-sm font-semibold border transition-colors {selectedCategory === 'all' ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-800 hover:border-slate-700'}">
							All
						</button>
						{#each optimizationCategories as category (category.id)}
							<button on:click={() => selectedCategory = category.id} class="px-4 py-2 rounded-xl text-sm font-semibold border transition-colors {selectedCategory === category.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-900/40 text-slate-400 border-slate-800 hover:border-slate-700'}">
								{category.icon} {category.label}
								<span class="text-[10px] font-mono opacity-60">{categoryCounts[category.id]}</span>
							</button>
						{/each}
					</div>

					<div class="relative">
						<span class="absolute left-4 top-1/2 -translate-y-1/2 text-slate-600">🔎</span>
						<input bind:value={query} placeholder="Search optimizations..." class="w-full bg-slate-900/50 border border-slate-800 rounded-2xl pl-11 pr-5 py-3 text-sm text-slate-200 placeholder:text-slate-600 focus:outline-none focus:border-cyan-500/40" />
					</div>

					{#each optimizationGroups as group (group.id)}
						<section>
							<div class="flex items-center justify-between gap-4 mb-4">
								<div class="flex items-center gap-3">
									<div class="w-10 h-10 rounded-xl bg-slate-800/60 border border-slate-700/40 flex items-center justify-center text-xl">{group.icon}</div>
									<div>
										<h3 class="text-lg font-bold text-slate-100">{group.label}</h3>
										<p class="text-xs text-slate-500">{group.blurb}</p>
									</div>
								</div>
								<div class="flex gap-2">
									<button on:click={() => run('group-' + group.id, () => actions.applyOptimizationGroup(group.id))} disabled={busy !== ''} class="text-[10px] font-bold uppercase tracking-wider px-3 py-1.5 rounded-lg bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 hover:bg-emerald-500/20 disabled:opacity-40">Apply</button>
									<button on:click={() => run('group-' + group.id, () => actions.revertOptimizationGroup(group.id))} disabled={busy !== ''} class="text-[10px] font-bold uppercase tracking-wider px-3 py-1.5 rounded-lg bg-slate-800 text-slate-400 border border-slate-700 hover:bg-slate-700 disabled:opacity-40">Revert</button>
								</div>
							</div>
							<div class="grid grid-cols-1 lg:grid-cols-2 gap-3">
								{#each group.items as opt (opt.id)}
									<div class="p-4 rounded-2xl bg-slate-900/40 border transition-colors {opt.applied ? 'border-cyan-500/25' : 'border-slate-800/70'} {opt.supported ? '' : 'opacity-60'}">
										<div class="flex items-start justify-between gap-4">
											<div class="min-w-0">
												<div class="flex items-center gap-2 flex-wrap">
													<h4 class="font-semibold text-slate-100 text-sm">{opt.name}</h4>
													{#if opt.requires_restart}
														<span class="text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded bg-amber-500/10 text-amber-400 border border-amber-500/20">Reboot</span>
													{/if}
													{#if !opt.supported}
														<span class="text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded bg-slate-700/40 text-slate-400 border border-slate-600/40" title="Este componente não existe nesta instalação do Windows">N/A</span>
													{/if}
												</div>
												<p class="text-xs text-slate-500 mt-1 leading-relaxed">{opt.description}</p>
												<span class="inline-block mt-2 text-[9px] font-bold uppercase tracking-wider px-1.5 py-0.5 rounded border {riskMeta[opt.risk]?.className ?? 'bg-slate-500/10 text-slate-400 border-slate-500/20'}">{riskMeta[opt.risk]?.label ?? opt.risk}</span>
											</div>
											{#if opt.supported}
												<ToggleSwitch checked={opt.applied} disabled={busy === opt.id} labelOn="" labelOff="" onEvent={(enabled) => toggleOptimization(opt, enabled)} />
											{:else}
												<span class="text-[10px] font-bold uppercase tracking-widest text-slate-600">Indisponível</span>
											{/if}
										</div>
									</div>
								{/each}
							</div>
						</section>
					{/each}

					{#if optimizationGroups.length === 0}
						<div class="text-center py-16 text-slate-600 text-sm">No optimizations match your filters.</div>
					{/if}

					<div class="flex items-center gap-2 text-[11px] text-slate-600">
						<span class="w-1.5 h-1.5 rounded-full bg-cyan-500"></span>
						Alterações de registo/serviços exigem privilégios de administrador. Algumas só ficam ativas após reiniciar. Em dev, usa <span class="font-mono text-slate-400">npm run tauri:dev:admin</span>.
					</div>
				</div>
			{/if}

			{#if activeTab === 'profiles'}
				<div class="max-w-6xl mx-auto space-y-6">
					<div>
						<h2 class="text-3xl font-bold">Game Profiles</h2>
						<p class="text-slate-500 text-sm mt-2 max-w-2xl">Otimiza o processo do jogo em execução: prioridade HIGH, otimizações de fullscreen desativadas e preferência pela GPU dedicada no registo do Windows.</p>
					</div>
					<div class="p-6 bg-slate-900/40 rounded-3xl border border-slate-800/60">
						<div class="flex flex-wrap items-center justify-between gap-4">
							<div>
								<h3 class="text-lg font-bold text-slate-100 flex items-center gap-2">⚡ Power Management</h3>
								<p class="text-xs text-slate-500 mt-1 max-w-xl">Ativa o plano Ultimate Performance e desativa o USB Selective Suspend para reduzir micro-cortes em periféricos.</p>
								<div class="flex flex-wrap gap-2 mt-2 text-[10px] font-semibold uppercase tracking-wider">
									<span class="px-2 py-1 rounded-lg bg-slate-800/60 border border-slate-700/40 text-slate-400">Plan: {powerStatus?.active_scheme ?? '—'}</span>
									<span class="px-2 py-1 rounded-lg {powerStatus?.ultimate_available ? 'bg-emerald-500/10 border border-emerald-500/20 text-emerald-300' : 'bg-slate-800/60 border border-slate-700/40 text-slate-500'}">Ultimate: {powerStatus?.ultimate_available ? 'ready' : 'not created'}</span>
									<span class="px-2 py-1 rounded-lg {powerStatus?.usb_suspend_disabled ? 'bg-emerald-500/10 border border-emerald-500/20 text-emerald-300' : 'bg-slate-800/60 border border-slate-700/40 text-slate-500'}">USB suspend: {powerStatus?.usb_suspend_disabled ? 'off' : 'on'}</span>
								</div>
							</div>
							<div class="flex flex-wrap gap-2">
								<button on:click={() => runPower('plan', () => actions.applyUltimatePerformance())} disabled={powerBusy !== ''} class="px-4 py-2 rounded-xl bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white border border-cyan-500/20 text-sm font-bold transition-all disabled:opacity-40">
									{powerBusy === 'plan' ? 'Applying...' : 'Ultimate Performance'}
								</button>
								<button on:click={() => runPower('usb', () => actions.disableUsbSuspend())} disabled={powerBusy !== ''} class="px-4 py-2 rounded-xl bg-slate-800 hover:bg-slate-700 text-slate-300 border border-slate-700 text-sm font-bold transition-all disabled:opacity-40">
									{powerBusy === 'usb' ? 'Applying...' : 'Disable USB Suspend'}
								</button>
								<button on:click={() => runPower('restore', () => actions.restorePowerDefaults())} disabled={powerBusy !== ''} class="px-4 py-2 rounded-xl bg-slate-900/60 hover:bg-slate-800 text-slate-400 border border-slate-800 text-sm font-bold transition-all disabled:opacity-40">
									{powerBusy === 'restore' ? 'Restoring...' : 'Restore Defaults'}
								</button>
							</div>
						</div>
					</div>
					<div class="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-6">
						{#each profiles as profile}
							<div class="bg-slate-900/40 rounded-3xl border border-slate-800/60 p-6 flex flex-col group hover:border-cyan-500/30 transition-all">
								<div class="flex items-center justify-between mb-4">
									<div class="w-12 h-12 bg-slate-800/50 rounded-2xl flex items-center justify-center text-2xl group-hover:scale-110 transition-transform">🎮</div>
									<span class="text-[10px] bg-slate-800 px-3 py-1 rounded-full text-slate-400 font-bold uppercase tracking-widest">{profile.category}</span>
								</div>
								<h3 class="text-xl font-bold text-slate-100">{profile.name}</h3>
								<p class="text-xs text-slate-500 mt-1">Prioridade HIGH, fullscreen otimizado e preferência pela GPU dedicada.</p>
								<div class="text-[10px] text-slate-600 font-mono mt-2">{profile.process_name}</div>
								<div class="mt-4 mb-5">
									<p class="text-[9px] font-bold uppercase tracking-widest text-slate-500 mb-1">CPU Affinity</p>
									<div class="flex gap-1">
										{#each affinityModes as mode}
											<button
												on:click={() => setAffinityMode(profile.process_name, mode.id)}
												class="flex-1 px-2 py-1.5 rounded-lg text-[10px] font-bold border transition-colors {affinityFor(profile.process_name).mode === mode.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-800/40 text-slate-500 border-slate-700/40 hover:bg-slate-800'}"
											>
												{mode.label}
											</button>
										{/each}
									</div>
									{#if affinityFor(profile.process_name).mode === 'custom'}
										<div class="flex flex-wrap gap-1 mt-2">
											{#each Array(cpuTopology?.logical_processors ?? 8) as _, core}
												<button
													on:click={() => toggleAffinityCore(profile.process_name, core)}
													class="w-6 h-6 rounded text-[10px] font-bold border transition-colors {affinityFor(profile.process_name).cores.includes(core) ? 'bg-cyan-500 text-slate-950 border-cyan-400' : 'bg-slate-900 text-slate-500 border-slate-700 hover:border-cyan-500/40'}"
												>
													{core}
												</button>
											{/each}
										</div>
									{/if}
								</div>
								<div class="mt-auto flex items-center gap-2">
									<button on:click={() => run('profile-' + profile.process_name, () => actions.applyGameProfile(profile, affinityFor(profile.process_name).mode, affinityFor(profile.process_name).cores))} disabled={busy === 'profile-' + profile.process_name} class="flex-1 py-2.5 bg-cyan-500/10 hover:bg-cyan-500 text-cyan-400 hover:text-white rounded-xl font-bold transition-all border border-cyan-500/20">
										{busy === 'profile-' + profile.process_name ? 'Applying...' : 'Optimize'}
									</button>
									<button on:click={() => run('revert-' + profile.process_name, () => actions.revertGameProfile(profile))} disabled={busy === 'revert-' + profile.process_name} title="Reverter tweaks deste jogo" class="px-3 py-2.5 bg-slate-800 hover:bg-slate-700 text-slate-400 rounded-xl font-bold transition-all border border-slate-700">
										{busy === 'revert-' + profile.process_name ? '...' : '↺'}
									</button>
								</div>
							</div>
						{/each}
					</div>
				</div>
			{/if}

			{#if activeTab === 'network'}
				<div class="max-w-5xl mx-auto space-y-6">
					<div class="flex flex-wrap items-end justify-between gap-4">
						<div>
							<h2 class="text-3xl font-bold">Network Monitor</h2>
							<p class="text-slate-500 text-sm mt-2 max-w-2xl">Latência TCP e jitter para servidores de referência na Europa. O teste repete automaticamente a cada 10 segundos enquanto esta aba estiver aberta.</p>
						</div>
						<button on:click={refreshNetwork} disabled={networkBusy} class="px-5 py-2.5 rounded-xl bg-cyan-600 hover:bg-cyan-500 text-white font-bold text-sm transition-all disabled:opacity-40">
							{networkBusy ? 'Testing...' : 'Run Test Now'}
						</button>
					</div>

					<div class="grid grid-cols-1 md:grid-cols-2 gap-4">
						{#each networkResults as result}
							<div class="p-5 rounded-2xl border transition-colors {result.ok ? 'bg-slate-900/50 border-slate-800/70' : 'bg-rose-500/5 border-rose-500/20'}">
								<div class="flex items-start justify-between gap-3">
									<div>
										<p class="font-bold text-slate-100">{result.name}</p>
										<p class="text-[10px] uppercase tracking-widest text-slate-500 font-bold mt-0.5">{result.region}</p>
									</div>
									<span class="text-[9px] font-bold uppercase tracking-wider px-2 py-1 rounded-lg border {result.ok ? 'bg-emerald-500/10 text-emerald-300 border-emerald-500/20' : 'bg-rose-500/10 text-rose-300 border-rose-500/20'}">
										{result.ok ? 'Online' : 'Failed'}
									</span>
								</div>
								{#if result.ok}
									<div class="grid grid-cols-3 gap-2 mt-4 text-center">
										<div class="p-3 bg-slate-800/30 rounded-xl">
											<p class="text-2xl font-bold text-cyan-400">{result.avg_ms}<span class="text-xs font-normal text-slate-500"> ms</span></p>
											<p class="text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1">Average</p>
										</div>
										<div class="p-3 bg-slate-800/30 rounded-xl">
											<p class="text-2xl font-bold {result.jitter_ms > 10 ? 'text-amber-400' : 'text-cyan-400'}">{result.jitter_ms}</p>
											<p class="text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1">Jitter</p>
										</div>
										<div class="p-3 bg-slate-800/30 rounded-xl">
											<p class="text-2xl font-bold text-slate-300">{result.min_ms}</p>
											<p class="text-[9px] text-slate-500 uppercase font-bold tracking-widest mt-1">Best</p>
										</div>
									</div>
								{:else}
									<p class="text-xs text-rose-300 mt-3">{result.error}</p>
								{/if}
							</div>
						{/each}
						{#if networkResults.length === 0}
							<div class="md:col-span-2 text-center py-12 text-slate-600 text-sm">Run a test to measure latency and jitter.</div>
						{/if}
					</div>

					<div class="p-6 bg-slate-900/40 rounded-3xl border border-slate-800/60">
						<h3 class="text-lg font-bold flex items-center gap-2">🌐 DNS Switcher</h3>
						<p class="text-xs text-slate-500 mt-1">Aplica DNS de baixa latência a todos os adaptadores físicos ativos e limpa o cache do resolver.</p>
						<div class="grid grid-cols-2 md:grid-cols-4 gap-2 mt-4">
							{#each dnsOptions as option}
								<button
									on:click={() => switchDns(option.id)}
									disabled={dnsBusy}
									class="p-3 rounded-xl border text-left transition-colors disabled:opacity-40 {dnsProvider === option.id ? 'bg-cyan-500/15 border-cyan-500/30' : 'bg-slate-900/40 border-slate-800 hover:border-slate-700'}"
								>
									<span class="block text-sm font-bold {dnsProvider === option.id ? 'text-cyan-300' : 'text-slate-200'}">{option.label}</span>
									<span class="block text-[10px] font-mono text-slate-500 mt-0.5">{option.ips}</span>
								</button>
							{/each}
						</div>
						<p class="text-[10px] text-slate-600 mt-3">Alterar DNS requer privilégios de administrador. O <span class="font-mono">ipconfig /flushdns</span> é executado automaticamente.</p>
					</div>
				</div>
			{/if}

			{#if activeTab === 'socd'}
				<div class="max-w-4xl mx-auto space-y-6">
					<div class="bg-gradient-to-br from-slate-900 to-slate-950 p-8 rounded-3xl border border-slate-800 shadow-2xl relative overflow-hidden">
						<div class="absolute top-0 right-0 p-8 opacity-10 pointer-events-none select-none"><span class="text-9xl">⌨️</span></div>
						<div class="relative z-10 flex flex-wrap items-center justify-between gap-6">
							<div>
								<div class="flex items-center gap-3 mb-2">
									<h2 class="text-3xl font-bold">SOCD Cleaner</h2>
									<span class="text-xs font-bold px-3 py-1 rounded-full bg-cyan-500/10 text-cyan-400 border border-cyan-500/20">Last Wins · v0.0.8</span>
								</div>
								<p class="text-slate-400 max-w-lg text-sm">Resolve direções opostas simultâneas (A+D / W+S) enviando scancodes diretos, dando prioridade imediata à última tecla premida (Snap Tap) e reativando a anterior ao soltar.</p>
							</div>

							<button
								on:click={() => syncSocd(!socdEnabled)}
								disabled={busy === 'socd'}
								class="cursor-pointer px-8 py-4 rounded-2xl font-bold text-base transition-all duration-300 shadow-xl {socdEnabled ? 'bg-rose-500 hover:bg-rose-600 text-white shadow-rose-500/20' : 'bg-cyan-500 hover:bg-cyan-600 text-white shadow-cyan-500/20'}"
							>
								{busy === 'socd' ? 'Applying...' : socdEnabled ? 'Disable SOCD' : 'Enable SOCD'}
							</button>
						</div>

						<div class="relative z-10 mt-6 p-3.5 rounded-xl bg-amber-500/10 border border-amber-500/20 text-amber-300 text-xs flex items-center gap-3">
							<span class="text-base">⚠️</span>
							<span>Desativa manualmente antes de jogar em servidores oficiais de CS2 ou Valorant (anti-cheats podem expulsar da partida).</span>
						</div>
					</div>

					<div class="grid grid-cols-1 md:grid-cols-2 gap-6">
						<div class="p-6 bg-slate-900/50 rounded-2xl border border-slate-800/60 space-y-4">
							<h4 class="font-bold text-slate-200 flex items-center gap-2"><span>🎯</span> Direction Preset</h4>
							<div class="grid grid-cols-3 gap-2">
								{#each socdPresets as presetOption}
									<button
										on:click={() => selectSocdPreset(presetOption.id)}
										class="cursor-pointer py-2.5 rounded-xl text-sm font-bold border transition-all {socdPreset === presetOption.id ? 'bg-cyan-500/15 text-cyan-300 border-cyan-500/30' : 'bg-slate-800/40 text-slate-400 border-slate-700/40 hover:bg-slate-800'}"
									>
										{presetOption.label}
									</button>
								{/each}
							</div>

							<div class="grid grid-cols-2 gap-3 pt-2">
								{#each dirLabels as dir, i}
									<div class="flex items-center justify-between p-3 bg-slate-800/30 rounded-xl border border-slate-700/30">
										<span class="text-xs text-slate-400 font-semibold">{dir}</span>
										<button
											on:click={() => (listeningTarget = `dir-${i}`)}
											class="cursor-pointer px-3 py-1 rounded-lg text-xs font-mono font-bold border transition-colors {listeningTarget === `dir-${i}` ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}"
										>
											{listeningTarget === `dir-${i}`
												? 'Press key...'
												: socdPreset === 'wasd'
													? ['A', 'D', 'W', 'S'][i]
													: socdPreset === 'arrows'
														? ['← Left', '→ Right', '↑ Up', '↓ Down'][i]
														: vkToLabel(socdCustomBinds[i] ?? 0)}
										</button>
									</div>
								{/each}
							</div>

							<div class="p-4 bg-slate-800/30 rounded-xl border border-slate-700/30 flex items-center justify-between gap-4">
								<div>
									<p class="text-sm font-semibold text-slate-200">Only Active in Game</p>
									<p class="text-xs text-slate-500 mt-0.5">Só aplica SOCD quando um jogo detetado (FiveM, CS2, etc.) está em primeiro plano; fora do jogo as teclas passam normais.</p>
								</div>
								<ToggleSwitch
									checked={socdGameOnly}
									labelOn="ON"
									labelOff="OFF"
									onEvent={(checked) => setSocdGameOnly(checked)}
								/>
							</div>
						</div>

						<div class="p-6 bg-slate-900/50 rounded-2xl border border-slate-800/60 space-y-4">
							<h4 class="font-bold text-slate-200 flex items-center gap-2"><span>🛠️</span> Utility Binds</h4>

							<div class="p-4 bg-slate-800/30 rounded-xl border border-slate-700/30 flex items-center justify-between gap-4">
								<div>
									<p class="text-sm font-semibold text-slate-200">Hold to Suspend</p>
									<p class="text-xs text-slate-500 mt-0.5">Pausa o SOCD enquanto esta tecla estiver premida</p>
								</div>
								<div class="flex items-center gap-1.5">
									<button
										on:click={() => (listeningTarget = 'disable')}
										class="cursor-pointer px-3 py-1.5 rounded-lg text-xs font-mono font-bold border {listeningTarget === 'disable' ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}"
									>
										{listeningTarget === 'disable' ? 'Press...' : vkToLabel(socdDisableBind)}
									</button>
									{#if socdDisableBind !== 0}
										<button
											on:click={() => {
												socdDisableBind = 0;
												if (socdEnabled) syncSocd(true);
											}}
											title="Remover tecla"
											class="cursor-pointer px-2 py-1.5 rounded-lg text-xs bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-400"
										>
											✕
										</button>
									{/if}
								</div>
							</div>

							<div class="p-4 bg-slate-800/30 rounded-xl border border-slate-700/30 flex items-center justify-between gap-4">
								<div>
									<p class="text-sm font-semibold text-slate-200">Remap ESC Key</p>
									<p class="text-xs text-slate-500 mt-0.5">Envia o scancode de ESC ao premir esta tecla</p>
								</div>
								<div class="flex items-center gap-1.5">
									<button
										on:click={() => (listeningTarget = 'esc')}
										class="cursor-pointer px-3 py-1.5 rounded-lg text-xs font-mono font-bold border {listeningTarget === 'esc' ? 'bg-cyan-500 text-slate-950 border-cyan-400 animate-pulse' : 'bg-slate-900 text-cyan-300 border-slate-700 hover:border-cyan-500/40'}"
									>
										{listeningTarget === 'esc' ? 'Press...' : vkToLabel(socdEscBind)}
									</button>
									{#if socdEscBind !== 0}
										<button
											on:click={() => {
												socdEscBind = 0;
												if (socdEnabled) syncSocd(true);
											}}
											title="Remover tecla"
											class="cursor-pointer px-2 py-1.5 rounded-lg text-xs bg-slate-800 hover:bg-rose-500/20 text-slate-400 hover:text-rose-400"
										>
											✕
										</button>
									{/if}
								</div>
							</div>

							<p class="text-[11px] text-slate-500 pt-1">
								Créditos: lógica baseada no <span class="text-slate-300 font-medium">hitboxer v0.0.8</span> (Valentin Ignatev).
							</p>
						</div>
					</div>
				</div>
			{/if}

			{#if activeTab === 'cleaner'}
				<div class="max-w-3xl mx-auto">
					<div class="bg-slate-900/40 rounded-3xl border border-slate-800/60 p-8 text-center">
						<div class="w-24 h-24 bg-emerald-500/10 rounded-full flex items-center justify-center text-5xl mx-auto mb-6">🧹</div>
						<h2 class="text-2xl font-bold">System Purge</h2>
						<p class="text-slate-500 mt-2 mb-8">Delete temporary files, log dumps, and browser cache to reduce disk overhead.</p>
						<button on:click={() => run('clean', () => actions.cleanCache())} disabled={busy === 'clean'} class="px-12 py-4 bg-emerald-500 hover:bg-emerald-600 text-white rounded-2xl font-bold text-lg shadow-xl shadow-emerald-500/20 transition-all">
							{busy === 'clean' ? 'Purging Files...' : 'Run Deep Clean'}
						</button>
						<div class="grid grid-cols-3 gap-4 mt-12">
							<div class="p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20"><span class="text-2xl block mb-2">🪟</span><p class="text-xs font-bold text-slate-300 uppercase tracking-widest">Win Temp</p><p class="text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1"><span>●</span> READY</p></div>
							<div class="p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20"><span class="text-2xl block mb-2">🌐</span><p class="text-xs font-bold text-slate-300 uppercase tracking-widest">App Cache</p><p class="text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1"><span>●</span> READY</p></div>
							<div class="p-6 bg-slate-800/20 rounded-2xl border border-slate-700/20"><span class="text-2xl block mb-2">📜</span><p class="text-xs font-bold text-slate-300 uppercase tracking-widest">Log Dumps</p><p class="text-[10px] text-emerald-500 font-bold mt-2 flex items-center justify-center gap-1"><span>●</span> READY</p></div>
						</div>
					</div>
				</div>
			{/if}
		</div>
	</main>
</div>

<style>
	:global(body) { background: #020617; user-select: none; }
	::-webkit-scrollbar { width: 6px; }
	::-webkit-scrollbar-track { background: transparent; }
	::-webkit-scrollbar-thumb { background: rgba(51, 65, 85, 0.4); border-radius: 10px; }
	::-webkit-scrollbar-thumb:hover { background: rgba(148, 163, 184, 0.4); }
</style>