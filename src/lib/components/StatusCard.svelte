<script lang="ts">
	import Sparkline from './Sparkline.svelte';

	export let label: string;
	export let value: string;
	export let icon: string = "📊";
	export let color: "green" | "yellow" | "red" | "blue" = "blue";
	export let progress: number | undefined = undefined;
	export let history: number[] | undefined = undefined;
	export let historyMax = 100;
	export let historyCapacity = 60;
	export let hint = '';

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

	$: safeProgress = Math.max(0, Math.min(100, progress ?? 0));
</script>

<div class="bg-slate-800/60 rounded-xl p-4 border border-slate-700/50">
	<div class="flex items-center justify-between mb-3">
		<div class="text-slate-400 text-sm flex items-center gap-2">
			<span>{icon}</span>
			<span>{label}</span>
		</div>
		<div class="text-right">
			<div class="text-2xl font-bold text-white">
				{value}
			</div>
			{#if hint}
				<div class="text-[10px] text-slate-500 font-medium">{hint}</div>
			{/if}
		</div>
	</div>

	{#if history && history.length > 1}
		<div class="mb-3">
			<Sparkline
				values={history}
				capacity={historyCapacity}
				max={historyMax}
				color={colorHex[color]}
			/>
			<div class="flex items-center justify-between text-[9px] text-slate-600 mt-1">
				<span>last {historyCapacity}s</span>
				<span>peak {Math.round(Math.max(...history))}%</span>
			</div>
		</div>
	{/if}

	{#if progress !== undefined}
		<div class="h-2 bg-slate-700 rounded-full overflow-hidden">
			<div
				class="h-full bg-gradient-to-r transition-all duration-500 ease-out rounded-full {colorClasses[color]}"
				style="width: {safeProgress}%"
			></div>
		</div>
	{/if}
</div>
