<script lang="ts">
	export let values: number[] = [];
	export let capacity = 60;
	export let height = 44;
	export let width = 300;
	export let color = '#22d3ee';
	export let max = 100;
	export let autoScale = true;

	$: data = values.slice(-capacity);
	$: peak = data.length ? Math.max(...data) : 0;
	$: top = autoScale ? Math.max(10, Math.ceil(peak / 10) * 10) : max;

	$: points = data.map((value, index) => {
		const x = capacity > 1 ? (index / (capacity - 1)) * width : 0;
		const ratio = Math.max(0, Math.min(top, value)) / top;
		const y = height - ratio * (height - 2) - 1;
		return [x, y] as const;
	});

	$: line = points
		.map(([x, y], index) => `${index === 0 ? 'M' : 'L'}${x.toFixed(1)},${y.toFixed(1)}`)
		.join(' ');

	$: area = points.length > 1 && points[points.length - 1]
		? `${line} L${points[points.length - 1]![0].toFixed(1)},${height} L0,${height} Z`
		: '';

	$: last = points.length ? points[points.length - 1] : null;
</script>

<svg
	viewBox="0 0 {width} {height}"
	preserveAspectRatio="none"
	class="w-full block"
	style="height: {height}px"
	role="img"
	aria-label="Histórico dos últimos {capacity} segundos"
>
	<line x1="0" y1={height - 0.5} x2={width} y2={height - 0.5} stroke="currentColor" stroke-opacity="0.12" />
	{#if area}
		<path d={area} fill={color} fill-opacity="0.12" />
	{/if}
	{#if line}
		<path
			d={line}
			fill="none"
			stroke={color}
			stroke-width="1.6"
			stroke-linejoin="round"
			stroke-linecap="round"
			vector-effect="non-scaling-stroke"
		/>
	{/if}
	{#if last}
		<circle cx={last[0]} cy={last[1]} r="2.5" fill={color} />
	{/if}
</svg>
