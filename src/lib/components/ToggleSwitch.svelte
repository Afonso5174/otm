<script lang="ts">
	export let checked: boolean = false;
	export let disabled: boolean = false;
	export let labelOn: string = 'On';
	export let labelOff: string = 'Off';
	export let onEvent: ((checked: boolean) => void) = () => {};

	function toggle() {
		if (!disabled) {
			onEvent(!checked);
		}
	}
</script>

<button
	type="button"
	role="switch"
	aria-checked={checked}
	{disabled}
	on:click={toggle}
	class="inline-flex items-center gap-3 cursor-pointer select-none disabled:opacity-50 disabled:cursor-not-allowed"
>
	<span class="text-sm text-slate-400">{checked ? labelOn : labelOff}</span>
	<span
		class="relative inline-flex h-7 w-14 items-center rounded-full transition-colors duration-300 {checked
			? 'bg-cyan-600'
			: 'bg-slate-600/70'}"
	>
		<span
			class="inline-block h-6 w-6 transform rounded-full bg-white shadow transition-transform duration-300 {checked
				? 'translate-x-6'
				: 'translate-x-1'}"
		/>
	</span>
</button>
