<script lang="ts">
	import { onMount } from 'svelte';
	import { isTauri } from '@tauri-apps/api/core';
	import { check, type Update } from '@tauri-apps/plugin-updater';

	let update: Update | null = null;
	let checking = false;
	let installing = false;
	let message = '';
	let error = '';
	let dismissed = false;

	onMount(() => {
		if (import.meta.env.DEV || !isTauri()) return;

		void checkForUpdates();
		const timer = window.setInterval(() => void checkForUpdates(), 12 * 60 * 60 * 1000);

		return () => {
			window.clearInterval(timer);
			if (update) void update.close();
		};
	});

	async function checkForUpdates() {
		if (checking || installing || update || !isTauri()) return;
		checking = true;
		message = '';
		error = '';

		try {
			const available = await check({ timeout: 15_000 });
			if (available) {
				update = available;
				dismissed = false;
			}
		} catch (cause) {
			// Falha de rede ou endpoint ainda não configurado não deve bloquear o arranque.
			console.warn('Update check failed:', cause);
		} finally {
			checking = false;
		}
	}

	async function installUpdate() {
		if (!update || installing) return;
		installing = true;
		error = '';
		message = 'Downloading update...';

		try {
			await update.downloadAndInstall((event) => {
				if (event.event === 'Started') message = 'Downloading update...';
				if (event.event === 'Finished') message = 'Installing update...';
			});
			// On Windows the installer handles closing/restarting the application.
		} catch (cause) {
			error = cause instanceof Error ? cause.message : String(cause);
			message = '';
			installing = false;
		}
	}

	async function dismissUpdate() {
		dismissed = true;
		if (update) {
			await update.close();
			update = null;
		}
	}
</script>

{#if update && !dismissed}
	<aside
		class="fixed bottom-5 right-5 z-[100] w-[min(24rem,calc(100vw-2.5rem))] rounded-2xl border border-cyan-500/30 bg-slate-900/95 p-5 text-slate-100 shadow-2xl shadow-black/50 backdrop-blur-xl"
		aria-live="polite"
	>
		<div class="flex items-start gap-3">
			<div class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-cyan-500/10 text-xl">⬆️</div>
			<div class="min-w-0 flex-1">
				<p class="text-sm font-bold">Update available</p>
				<p class="mt-1 text-xs text-slate-400">OTM {update.version} is ready to install.</p>
				{#if update.body}
					<p class="mt-2 max-h-20 overflow-y-auto whitespace-pre-line text-xs text-slate-500">{update.body}</p>
				{/if}
				{#if message}
					<p class="mt-3 text-xs text-cyan-300">{message}</p>
				{/if}
				{#if error}
					<p class="mt-3 text-xs text-rose-300">Update failed: {error}</p>
				{/if}
				<div class="mt-4 flex gap-2">
					<button
						type="button"
						on:click={installUpdate}
						disabled={installing}
						class="rounded-lg bg-cyan-500 px-3 py-2 text-xs font-bold text-slate-950 transition hover:bg-cyan-400 disabled:cursor-wait disabled:opacity-60"
					>
						{installing ? 'Installing...' : 'Install and restart'}
					</button>
					{#if !installing}
						<button
							type="button"
							on:click={dismissUpdate}
							class="rounded-lg px-3 py-2 text-xs font-semibold text-slate-400 transition hover:bg-slate-800 hover:text-slate-200"
						>
							Later
						</button>
					{/if}
				</div>
			</div>
		</div>
	</aside>
{/if}
