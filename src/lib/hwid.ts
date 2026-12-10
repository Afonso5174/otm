import { invoke } from '@tauri-apps/api/core';

let cached: string | null = null;

/** HWID do PC (UUID da motherboard), calculado pelo backend Rust. */
export async function getHwid(): Promise<string> {
	if (cached) return cached;
	cached = await invoke<string>('get_hwid');
	return cached;
}

export function clearHwidCache(): void {
	cached = null;
}
