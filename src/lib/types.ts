export interface SystemStatus {
	cpu_usage: number;
	memory_usage: number;
	memory_total: number;
	disk_usage: string;
	uptime: string;
}

export interface GameProfile {
	name: string;
	process_name: string;
	category: string;
	cpu_priority: number;
	memory_limit?: number;
}

export interface BoosterState {
	is_boosting: boolean;
	auto_boost: boolean;
	auto_boost_game?: string | null;
	auto_paused_for?: string | null;
	freed_memory_mb: number;
	disabled_services: string[];
	suspended_processes: string[];
}

export interface ServiceStatus {
	name: string;
	display_name: string;
	is_disabled: boolean;
}

export type OptimizationCategory = 'cpu' | 'gpu' | 'windows' | 'network' | 'services';
export type OptimizationRisk = 'safe' | 'moderate' | 'advanced';

export interface OptimizationInfo {
	id: string;
	name: string;
	description: string;
	category: OptimizationCategory;
	risk: OptimizationRisk;
	requires_restart: boolean;
	applied: boolean;
	supported: boolean;
}

export interface RegistryStatus {
	TcpNoDelay: boolean;
	TcpAckFrequency: boolean;
	Win32PrioritySeparation: boolean;
}

export interface NetworkOptimization {
	name: string;
	enabled: boolean;
}

export interface CpuOptimization {
	name: string;
	enabled: boolean;
}

export interface GpuOptimization {
	name: string;
	enabled: boolean;
}

export interface WindowsOptimization {
	name: string;
	enabled: boolean;
}

export interface ServiceOptimization {
	name: string;
	display_name: string;
	enabled: boolean;
}

export interface OptimizationState {
	network: NetworkOptimization[];
	cpu: CpuOptimization[];
	gpu: GpuOptimization[];
	windows: WindowsOptimization[];
	services: ServiceOptimization[];
}

export interface HistoryItem {
	timestamp: string;
	action: string;
	success: boolean;
	message?: string;
}

export interface GameDetectionResult {
	games: string[];
	overlays: string[];
	processes: string[];
}