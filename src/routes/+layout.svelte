<script lang="ts">
	import '../app.css';
	import { onMount } from 'svelte';
	import { session, initLicense } from '../lib/stores/licenseStore';
	import AuthGate from '../lib/components/AuthGate.svelte';
	import UpdateNotice from '../lib/components/UpdateNotice.svelte';

	onMount(() => {
		initLicense();
	});
</script>

<svelte:head>
	<title>OTM Gaming Optimizer</title>
</svelte:head>

<div class="min-h-screen bg-slate-950 text-slate-100">
	{#if $session.status === 'ready'}
		<slot />
	{:else}
		<AuthGate />
	{/if}
	<UpdateNotice />
</div>
