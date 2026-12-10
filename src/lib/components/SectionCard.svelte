<script lang="ts">
	export let title: string;
	export let icon: string = "🔧";
	export let active: boolean = false;
	export let compact: boolean = false;
	export let collapsible: boolean = false;
	let isCollapsed = false;
</script>

<div class="relative {compact ? 'compact' : ''} rounded-xl bg-slate-800/60 backdrop-blur-sm border border-slate-700/50 overflow-hidden">
	<div class="absolute top-0 left-0 right-0 h-1 bg-gradient-to-r from-cyan-500 to-purple-500 opacity-0 transition-opacity duration-300 {active ? 'opacity-100' : 'opacity-0'}"></div>

	<div class="p-4 {compact ? 'p-3' : 'p-5'}">
		{#if collapsible}
			<button
				on:click={() => isCollapsed = !isCollapsed}
				class="flex items-center gap-2 mb-3 hover:text-cyan-400 transition-colors"
			>
				<span class="text-2xl {compact ? 'text-lg' : ''}">{icon}</span>
				<h3 class="text-lg font-semibold text-white {compact ? 'text-sm' : ''}">{title}</h3>
				<span class="text-xs text-slate-400">{isCollapsed ? '▼' : '▶'}</span>
			</button>
			{#if !isCollapsed}
				<slot />
			{/if}
		{:else}
			<div class="flex items-center gap-3 mb-3">
				<span class="text-2xl {compact ? 'text-lg' : ''}">{icon}</span>
				<h3 class="text-lg font-semibold text-white {compact ? 'text-sm' : ''}">{title}</h3>
			</div>
			<slot />
		{/if}
	</div>
</div>

<style>
	.compact {
		min-width: 280px;
	}
</style>