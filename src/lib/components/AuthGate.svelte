<script lang="ts">
	import { get } from 'svelte/store';
	import { session, authActions } from '../stores/licenseStore';
	import { errorMessage } from '../license';

	type Mode = 'signin' | 'signup';

	let mode: Mode = 'signin';
	let email = '';
	let password = '';
	let confirmPassword = '';
	let key = '';
	let busy = false;
	let error = '';
	let notice = '';
	let copied = false;

	$: phase = $session.status;
	$: verifyEmail = $session.status === 'verify_email' ? $session.email : '';
	$: activateEmail = $session.status === 'activate' ? $session.email : '';
	$: activateHwid = $session.status === 'activate' ? $session.hwid : '';
	$: mismatchHwid = $session.status === 'hwid_mismatch' ? $session.hwid : '';
	$: invalidReason = $session.status === 'invalid' ? $session.reason : '';
	$: errorText = $session.status === 'error' ? $session.message : '';

	async function submitCredentials(event: SubmitEvent) {
		event.preventDefault();
		error = '';
		notice = '';

		if (!email.trim()) {
			error = 'Enter your email address.';
			return;
		}
		if (password.length < 6) {
			error = 'Password must be at least 6 characters.';
			return;
		}
		if (mode === 'signup' && password !== confirmPassword) {
			error = 'Passwords do not match.';
			return;
		}

		busy = true;
		try {
			if (mode === 'signup') {
				await authActions.signUp(email, password);
				password = '';
				confirmPassword = '';
			} else {
				await authActions.signIn(email, password);
				password = '';
			}
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function submitActivation(event: SubmitEvent) {
		event.preventDefault();
		error = '';
		notice = '';
		busy = true;
		try {
			await authActions.activate(key);
			key = '';
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function resend() {
		error = '';
		notice = '';
		busy = true;
		try {
			await authActions.resendVerification();
			notice = 'Verification email sent. Check your inbox and spam folder.';
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function continueAfterVerify() {
		error = '';
		notice = '';
		busy = true;
		try {
			await authActions.continueAfterVerify();
			if (get(session).status === 'verify_email') {
				notice = 'Still not verified. Open the link in your email, then try again.';
			}
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function retry() {
		error = '';
		notice = '';
		busy = true;
		try {
			await authActions.retry();
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function signOutNow() {
		error = '';
		notice = '';
		busy = true;
		try {
			await authActions.signOut();
		} catch (e) {
			error = errorMessage(e);
		} finally {
			busy = false;
		}
	}

	async function copyHwid(hwid: string) {
		try {
			await navigator.clipboard.writeText(hwid);
			copied = true;
			setTimeout(() => (copied = false), 1500);
		} catch {
			error = 'Could not copy to the clipboard.';
		}
	}

	function switchMode(next: Mode) {
		mode = next;
		error = '';
		notice = '';
	}
</script>

<div class="relative min-h-screen bg-slate-950 text-slate-100 flex items-center justify-center p-6 overflow-hidden">
	<div class="absolute -top-40 -left-40 w-[32rem] h-[32rem] rounded-full bg-cyan-500/10 blur-3xl"></div>
	<div class="absolute -bottom-40 -right-40 w-[32rem] h-[32rem] rounded-full bg-blue-600/10 blur-3xl"></div>

	<div class="relative w-full max-w-md">
		<div class="flex items-center gap-3 mb-8 justify-center">
			<div class="w-12 h-12 rounded-2xl overflow-hidden shadow-lg shadow-cyan-500/20 ring-1 ring-white/10">
				<img src="/icon.png" alt="OTM" class="w-full h-full object-cover" />
			</div>
			<div>
				<h1 class="text-2xl font-bold tracking-tight leading-none">OTM <span class="text-cyan-400">Pro</span></h1>
				<p class="text-[11px] text-slate-500 uppercase tracking-widest font-bold mt-1">License required</p>
			</div>
		</div>

		<div class="bg-slate-900/70 backdrop-blur-xl border border-slate-800 rounded-3xl p-6 shadow-2xl">
			{#if error}
				<div class="mb-5 px-4 py-3 rounded-xl bg-rose-500/10 border border-rose-500/20 text-rose-200 text-sm">
					{error}
				</div>
			{/if}
			{#if notice}
				<div class="mb-5 px-4 py-3 rounded-xl bg-cyan-500/10 border border-cyan-500/20 text-cyan-200 text-sm">
					{notice}
				</div>
			{/if}

			{#if phase === 'loading'}
				<div class="py-14 flex flex-col items-center gap-4 text-slate-400">
					<div class="w-8 h-8 rounded-full border-2 border-slate-700 border-t-cyan-400 animate-spin"></div>
					<p class="text-sm">Checking your license...</p>
				</div>

			{:else if phase === 'not_configured'}
				<div class="space-y-4">
					<h2 class="text-lg font-bold text-slate-100">Firebase is not configured</h2>
					<p class="text-sm text-slate-400 leading-relaxed">
						Create a <code class="text-cyan-300">.env</code> file in the project root from
						<code class="text-cyan-300">.env.example</code> and fill in the
						<code class="text-cyan-300">VITE_FIREBASE_*</code> values from the Firebase Console.
					</p>
					<p class="text-xs text-slate-500">See docs/firebase-license-setup.md for the full setup guide.</p>
				</div>

			{:else if phase === 'signed_out'}
				<div class="flex gap-2 p-1 bg-slate-800/60 rounded-xl mb-6">
					<button
						type="button"
						class="flex-1 py-2 rounded-lg text-sm font-semibold transition-all {mode === 'signin' ? 'bg-slate-700 text-white shadow' : 'text-slate-400 hover:text-slate-200'}"
						on:click={() => switchMode('signin')}
					>
						Sign in
					</button>
					<button
						type="button"
						class="flex-1 py-2 rounded-lg text-sm font-semibold transition-all {mode === 'signup' ? 'bg-slate-700 text-white shadow' : 'text-slate-400 hover:text-slate-200'}"
						on:click={() => switchMode('signup')}
					>
						Create account
					</button>
				</div>

				<form on:submit={submitCredentials} class="space-y-4">
					<div>
						<label for="email" class="block text-xs font-bold text-slate-400 uppercase tracking-widest mb-2">Email</label>
						<input
							id="email"
							type="email"
							autocomplete="email"
							bind:value={email}
							placeholder="you@example.com"
							class="w-full px-4 py-3 bg-slate-800/60 border border-slate-700 rounded-xl text-sm placeholder-slate-600 focus:outline-none focus:ring-2 focus:ring-cyan-500/40 focus:border-cyan-500/50"
						/>
					</div>

					<div>
						<label for="password" class="block text-xs font-bold text-slate-400 uppercase tracking-widest mb-2">Password</label>
						<input
							id="password"
							type="password"
							autocomplete={mode === 'signup' ? 'new-password' : 'current-password'}
							bind:value={password}
							placeholder="••••••••"
							class="w-full px-4 py-3 bg-slate-800/60 border border-slate-700 rounded-xl text-sm placeholder-slate-600 focus:outline-none focus:ring-2 focus:ring-cyan-500/40 focus:border-cyan-500/50"
						/>
					</div>

					{#if mode === 'signup'}
						<div>
							<label for="confirm" class="block text-xs font-bold text-slate-400 uppercase tracking-widest mb-2">Confirm password</label>
							<input
								id="confirm"
								type="password"
								autocomplete="new-password"
								bind:value={confirmPassword}
								placeholder="••••••••"
								class="w-full px-4 py-3 bg-slate-800/60 border border-slate-700 rounded-xl text-sm placeholder-slate-600 focus:outline-none focus:ring-2 focus:ring-cyan-500/40 focus:border-cyan-500/50"
							/>
						</div>
					{/if}

					<button
						type="submit"
						disabled={busy}
						class="w-full py-3 rounded-xl font-bold bg-cyan-500 text-slate-950 hover:bg-cyan-400 disabled:opacity-50 disabled:cursor-not-allowed transition-all shadow-lg shadow-cyan-500/20"
					>
						{busy ? 'Please wait...' : mode === 'signup' ? 'Create account' : 'Sign in'}
					</button>
				</form>

				<p class="text-[11px] text-slate-600 mt-5 leading-relaxed">
					{#if mode === 'signup'}
						Your PC's hardware ID is linked to the account when you activate your license key.
					{:else}
						Your account is locked to the PC where it was first activated.
					{/if}
				</p>

			{:else if phase === 'verify_email'}
				<div class="space-y-5">
					<div>
						<h2 class="text-lg font-bold text-slate-100">Verify your email</h2>
						<p class="text-sm text-slate-400 mt-2 leading-relaxed">
							We sent a verification link to <span class="text-slate-200 font-medium">{verifyEmail}</span>.
							Open it, then continue.
						</p>
					</div>
					<button
						type="button"
						on:click={continueAfterVerify}
						disabled={busy}
						class="w-full py-3 rounded-xl font-bold bg-cyan-500 text-slate-950 hover:bg-cyan-400 disabled:opacity-50 transition-all"
					>
						{busy ? 'Checking...' : "I've verified — continue"}
					</button>
					<div class="flex items-center justify-between text-sm">
						<button type="button" on:click={resend} disabled={busy} class="text-cyan-400 hover:text-cyan-300 font-medium">
							Resend email
						</button>
						<button type="button" on:click={signOutNow} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Sign out
						</button>
					</div>
				</div>

			{:else if phase === 'activate'}
				<div class="space-y-5">
					<div>
						<h2 class="text-lg font-bold text-slate-100">Activate your license</h2>
						<p class="text-sm text-slate-400 mt-2 leading-relaxed">
							Signed in as <span class="text-slate-200 font-medium">{activateEmail}</span>.
							Enter the key you received. It will be locked to this PC.
						</p>
					</div>

					<div>
						<p class="text-[10px] font-bold text-slate-500 uppercase tracking-widest mb-2">This PC's HWID</p>
						<div class="flex items-center gap-2">
							<code class="flex-1 text-[11px] font-mono text-slate-400 bg-slate-800/60 border border-slate-700/60 rounded-lg px-3 py-2 break-all">
								{activateHwid}
							</code>
							<button
								type="button"
								on:click={() => copyHwid(activateHwid)}
								class="shrink-0 text-xs font-semibold px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700/60 text-slate-300"
							>
								{copied ? 'Copied' : 'Copy'}
							</button>
						</div>
					</div>

					<form on:submit={submitActivation} class="space-y-4">
						<div>
							<label for="key" class="block text-xs font-bold text-slate-400 uppercase tracking-widest mb-2">License key</label>
							<input
								id="key"
								type="text"
								bind:value={key}
								spellcheck="false"
								autocomplete="off"
								placeholder="OTM-XXXX-XXXX-XXXX-XXXX-XXXX"
								class="w-full px-4 py-3 bg-slate-800/60 border border-slate-700 rounded-xl text-sm font-mono tracking-wider placeholder-slate-600 focus:outline-none focus:ring-2 focus:ring-cyan-500/40 focus:border-cyan-500/50"
							/>
						</div>
						<button
							type="submit"
							disabled={busy}
							class="w-full py-3 rounded-xl font-bold bg-cyan-500 text-slate-950 hover:bg-cyan-400 disabled:opacity-50 transition-all shadow-lg shadow-cyan-500/20"
						>
							{busy ? 'Activating...' : 'Activate license'}
						</button>
					</form>

					<div class="flex items-center justify-between text-sm">
						<button type="button" on:click={retry} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Refresh
						</button>
						<button type="button" on:click={signOutNow} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Sign out
						</button>
					</div>
				</div>

			{:else if phase === 'hwid_mismatch'}
				<div class="space-y-5">
					<div class="w-12 h-12 rounded-2xl bg-rose-500/10 border border-rose-500/20 flex items-center justify-center text-2xl">🔒</div>
					<div>
						<h2 class="text-lg font-bold text-slate-100">This license belongs to another PC</h2>
						<p class="text-sm text-slate-400 mt-2 leading-relaxed">
							The account's hardware ID does not match this machine. If you changed or reinstalled Windows,
							contact support and send the HWID below to request a reset.
						</p>
					</div>
					<div>
						<p class="text-[10px] font-bold text-slate-500 uppercase tracking-widest mb-2">This PC's HWID</p>
						<div class="flex items-center gap-2">
							<code class="flex-1 text-[11px] font-mono text-slate-400 bg-slate-800/60 border border-slate-700/60 rounded-lg px-3 py-2 break-all">
								{mismatchHwid}
							</code>
							<button
								type="button"
								on:click={() => copyHwid(mismatchHwid)}
								class="shrink-0 text-xs font-semibold px-3 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700/60 text-slate-300"
							>
								{copied ? 'Copied' : 'Copy'}
							</button>
						</div>
					</div>
					<div class="flex items-center justify-between text-sm">
						<button type="button" on:click={retry} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Try again
						</button>
						<button type="button" on:click={signOutNow} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Sign out
						</button>
					</div>
				</div>

			{:else if phase === 'invalid'}
				<div class="space-y-5">
					<div class="w-12 h-12 rounded-2xl bg-amber-500/10 border border-amber-500/20 flex items-center justify-center text-2xl">⚠️</div>
					<div>
						<h2 class="text-lg font-bold text-slate-100">License not valid</h2>
						<p class="text-sm text-slate-400 mt-2 leading-relaxed">
							{invalidReason}
						</p>
					</div>
					<div class="flex items-center justify-between text-sm">
						<button type="button" on:click={retry} disabled={busy} class="text-cyan-400 hover:text-cyan-300 font-medium">
							Refresh
						</button>
						<button type="button" on:click={signOutNow} disabled={busy} class="text-slate-500 hover:text-slate-300">
							Sign out
						</button>
					</div>
				</div>

			{:else if phase === 'error'}
				<div class="space-y-5">
					<div class="w-12 h-12 rounded-2xl bg-rose-500/10 border border-rose-500/20 flex items-center justify-center text-2xl">📡</div>
					<div>
						<h2 class="text-lg font-bold text-slate-100">Could not verify your license</h2>
						<p class="text-sm text-slate-400 mt-2 leading-relaxed">
							{errorText}
						</p>
					</div>
					<button
						type="button"
						on:click={retry}
						disabled={busy}
						class="w-full py-3 rounded-xl font-bold bg-cyan-500 text-slate-950 hover:bg-cyan-400 disabled:opacity-50 transition-all"
					>
						{busy ? 'Checking...' : 'Try again'}
					</button>
					<div class="text-center">
						<button type="button" on:click={signOutNow} disabled={busy} class="text-sm text-slate-500 hover:text-slate-300">
							Sign out
						</button>
					</div>
				</div>
			{/if}
		</div>

		<p class="text-center text-[10px] text-slate-600 mt-6">
			OTM Gaming Optimizer · Hardware-locked license
		</p>
	</div>
</div>
