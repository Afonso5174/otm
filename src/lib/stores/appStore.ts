import { writable, derived, get } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import type {
	SystemStatus,
	BoosterState,
	GameProfile,
	GameDetectionResult,
	RegistryStatus,
	ServiceStatus,
	OptimizationInfo,
	OptimizationCategory,
	AffinityMode,
	CpuTopology,
	PowerStatus,
	NetworkTargetResult
} from '../types';

export const systemStatus = writable<SystemStatus>({
	cpu_usage: 0,
	memory_usage: 0,
	memory_total: 0,
	disk_usage: '0.0 / 0.0 GB',
	uptime: '0d 0h 0m'
});

export const boosterState = writable<BoosterState>({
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

export const gameProfiles = writable<GameProfile[]>([]);
export const detectedGames = writable<string[]>([]);
export const serviceStatus = writable<ServiceStatus[]>([]);

export const optimizations = writable<OptimizationInfo[]>([]);

export const optimizationSummary = derived(optimizations, ($items) => ({
	total: $items.length,
	applied: $items.filter((item) => item.applied).length
}));

export const registryStatus = writable<RegistryStatus>({
	TcpNoDelay: false,
	TcpAckFrequency: false,
	Win32PrioritySeparation: false
});

export const memoryUsagePercent = derived(systemStatus, ($s) => {
	if ($s.memory_total === 0) return 0;
	return ($s.memory_usage / $s.memory_total) * 100;
});

export const isBoosting = derived(boosterState, ($b) => $b.is_boosting);
export const disabledServiceCount = derived(boosterState, ($b) => $b.disabled_services.length);

export const actionHistory: string[] = [];
function log(action: string, msg: unknown) {
	actionHistory.push(`[${new Date().toLocaleTimeString()}] ${action}: ${String(msg)}`);
}

async function refreshRegistry() {
	const status = await invoke<Record<string, boolean>>('get_registry_status');
	registryStatus.set({
		TcpNoDelay: !!status.TcpNoDelay,
		TcpAckFrequency: !!status.TcpAckFrequency,
		Win32PrioritySeparation: !!status.Win32PrioritySeparation
	});
}

async function refreshServices() {
	const s = await invoke<ServiceStatus[]>('get_services_status');
	serviceStatus.set(s);
	return s;
}

export const actions = {
	async fetchSystemStatus(): Promise<void> {
		try {
			const status = await invoke<SystemStatus>('get_system_status');
			systemStatus.set(status);
		} catch (e) {
			console.error('Failed to fetch system status:', e);
		}
	},

	async refreshBoosterStatus(): Promise<void> {
		try {
			const state = await invoke<BoosterState>('get_booster_status');
			boosterState.set(state);
		} catch (e) {
			console.error('Failed to fetch booster status:', e);
		}
	},

	async startBooster(): Promise<string> {
		const result = await invoke<string>('start_game_booster');
		await actions.refreshBoosterStatus();
		log('START_BOOSTER', result);
		return result;
	},

	async stopBooster(): Promise<string> {
		const result = await invoke<string>('stop_game_booster');
		await actions.refreshBoosterStatus();
		log('STOP_BOOSTER', result);
		return result;
	},

	async setAutoBoost(enabled: boolean): Promise<string> {
		try {
			const result = await invoke<string>('set_auto_boost', { enabled });
			await actions.refreshBoosterStatus();
			log('AUTO_BOOST', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async freeMemoryNow(): Promise<string> {
		try {
			const result = await invoke<string>('free_memory_now');
			await actions.refreshBoosterStatus();
			log('FREE_MEMORY', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async setAutoPurge(enabled: boolean, thresholdMb: number): Promise<string> {
		try {
			const result = await invoke<string>('set_auto_purge', { enabled, thresholdMb });
			await actions.refreshBoosterStatus();
			log('AUTO_PURGE', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async createRestorePoint(): Promise<string> {
		try {
			const result = await invoke<string>('create_restore_point');
			log('RESTORE_POINT', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async exportProfile(): Promise<string> {
		try {
			const result = await invoke<string>('export_profile');
			log('EXPORT_PROFILE', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async importProfile(json: string): Promise<string> {
		try {
			const result = await invoke<string>('import_profile', { json });
			await actions.loadOptimizations();
			await actions.refreshBoosterStatus();
			log('IMPORT_PROFILE', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async loadCustomWhitelist(): Promise<string[]> {
		try {
			return await invoke<string[]>('get_custom_whitelist');
		} catch (e) {
			console.error('Failed to load whitelist:', e);
			return [];
		}
	},

	async addCustomWhitelist(entry: string): Promise<string[]> {
		const list = await invoke<string[]>('add_custom_whitelist', { entry });
		log('WHITELIST_ADD', entry);
		return list;
	},

	async removeCustomWhitelist(entry: string): Promise<string[]> {
		const list = await invoke<string[]>('remove_custom_whitelist', { entry });
		log('WHITELIST_REMOVE', entry);
		return list;
	},

	async getCpuTopology(): Promise<CpuTopology | null> {
		try {
			return await invoke<CpuTopology>('get_cpu_topology');
		} catch (e) {
			console.error('Failed to load CPU topology:', e);
			return null;
		}
	},

	async getPowerStatus(): Promise<PowerStatus | null> {
		try {
			return await invoke<PowerStatus>('get_power_status');
		} catch (e) {
			console.error('Failed to load power status:', e);
			return null;
		}
	},

	async applyUltimatePerformance(): Promise<string> {
		try {
			const result = await invoke<string>('apply_ultimate_performance_plan');
			log('POWER_PLAN', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async disableUsbSuspend(): Promise<string> {
		try {
			const result = await invoke<string>('disable_usb_selective_suspend');
			log('USB_SUSPEND', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async restorePowerDefaults(): Promise<string> {
		try {
			const result = await invoke<string>('restore_power_defaults');
			log('POWER_RESTORE', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async testNetworkLatency(): Promise<NetworkTargetResult[]> {
		return await invoke<NetworkTargetResult[]>('test_network_latency');
	},

	async setDnsProvider(provider: string): Promise<string> {
		try {
			const result = await invoke<string>('set_dns_provider', { provider });
			log('DNS_SWITCH', result);
			return result;
		} catch (e) {
			return `Falhou: ${e}`;
		}
	},

	async toggleBooster(): Promise<string> {
		const current = get(boosterState);
		return current.is_boosting ? actions.stopBooster() : actions.startBooster();
	},

	async loadGameProfiles(): Promise<void> {
		try {
			const profiles = await invoke<GameProfile[]>('get_game_profiles');
			gameProfiles.set(profiles);
		} catch (e) {
			console.error('Failed to load game profiles:', e);
		}
	},

	async detectGames(): Promise<string> {
		const result = await invoke<GameDetectionResult>('detect_running_games');
		detectedGames.set(result.games);
		log('DETECT_GAMES', result.games.join(', '));
		return result.games.length > 0 ? `Detetados: ${result.games.join(', ')}` : 'Nenhum jogo detetado em execução.';
	},

	async loadRegistryStatus(): Promise<void> {
		try { await refreshRegistry(); } catch (e) { console.error(e); }
	},

	async loadServicesStatus(): Promise<void> {
		try { await refreshServices(); } catch (e) { console.error(e); }
	},

	async loadOptimizations(): Promise<void> {
		try {
			const items = await invoke<OptimizationInfo[]>('get_optimizations');
			optimizations.set(items);
		} catch (e) {
			console.error('Failed to load optimizations:', e);
		}
	},

	async applyOptimization(id: string): Promise<string> {
		let result: string;
		try {
			result = await invoke<string>('apply_optimization', { id });
		} catch (e) {
			result = `Falhou: ${e}`;
		}
		await actions.loadOptimizations();
		log('APPLY_OPTIMIZATION', result);
		return result;
	},

	async revertOptimization(id: string): Promise<string> {
		let result: string;
		try {
			result = await invoke<string>('revert_optimization', { id });
		} catch (e) {
			result = `Falhou: ${e}`;
		}
		await actions.loadOptimizations();
		log('REVERT_OPTIMIZATION', result);
		return result;
	},

	async applyOptimizationGroup(category: OptimizationCategory | 'all'): Promise<string> {
		let result: string;
		try {
			result = await invoke<string>('apply_optimization_group', { category });
		} catch (e) {
			result = `Falhou: ${e}`;
		}
		await actions.loadOptimizations();
		log('APPLY_GROUP', result);
		return result;
	},

	async revertOptimizationGroup(category: OptimizationCategory | 'all'): Promise<string> {
		let result: string;
		try {
			result = await invoke<string>('revert_optimization_group', { category });
		} catch (e) {
			result = `Falhou: ${e}`;
		}
		await actions.loadOptimizations();
		log('REVERT_GROUP', result);
		return result;
	},

	async applyRegistryOptimizations(): Promise<string> {
		try {
			const result = await invoke<string>('apply_registry_optimizations');
			await refreshRegistry();
			log('REGISTRY_OPTIMIZE', result);
			return result;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async resetRegistryOptimizations(): Promise<string> {
		try {
			const result = await invoke<string>('reset_registry_optimizations');
			await refreshRegistry();
			log('REGISTRY_RESET', result);
			return result;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async cleanCache(): Promise<string> {
		try {
			const result = await invoke<string>('clean_cache');
			log('CLEAN_CACHE', result);
			return result;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async toggleServices(disabled: boolean): Promise<string> {
		try {
			const names = await invoke<string[]>('toggle_services', { disable: disabled });
			await refreshServices();
			const msg = disabled ? `Desativados: ${names.join(', ')}` : `Reativados: ${names.join(', ')}`;
			log('TOGGLE_SERVICES', msg);
			return msg;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async toggleService(name: string, disable: boolean): Promise<string> {
		try {
			await invoke('toggle_service', { name, disable });
			await refreshServices();
			const msg = disable ? `Desativado: ${name}` : `Reativado: ${name}`;
			log('TOGGLE_SERVICE', msg);
			return msg;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async applyGameProfile(profile: GameProfile, affinityMode?: AffinityMode, affinityCores?: number[]): Promise<string> {
		try {
			const result = await invoke<string>('apply_game_profile', {
				profileName: profile.name,
				affinityMode: affinityMode ?? profile.affinity_mode ?? 'all',
				affinityCores: affinityCores ?? profile.affinity_cores ?? []
			});
			log('GAME_PROFILE', result);
			return result;
		} catch (e) { return `Falhou: ${e}`; }
	},

	async revertGameProfile(profile: GameProfile): Promise<string> {
		try {
			const result = await invoke<string>('revert_game_profile', { profileName: profile.name });
			log('GAME_REVERT', result);
			return result;
		} catch (e) { return `Falhou: ${e}`; }
	}
};