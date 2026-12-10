import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import type { User } from 'firebase/auth';
import * as license from '../license';
import type { SessionState } from '../license';

export type { SessionState };

export const session = writable<SessionState>({ status: 'loading' });

let started = false;

/** Arranca a verificação de sessão/licença. Chamar uma vez no layout. */
export function initLicense(): void {
	if (started) return;
	started = true;

	if (!license.firebaseConfigured) {
		session.set({ status: 'not_configured' });
		return;
	}

	license.watchAuth(async (user) => {
		if (!user) {
			session.set({ status: 'signed_out' });
			await setAuthorized(false);
			return;
		}
		await refresh(user);
	});
}

async function refresh(user: User): Promise<void> {
	session.set({ status: 'loading' });
	let next: SessionState;
	try {
		next = await license.resolveSession(user);
	} catch (error) {
		next = {
			status: 'error',
			email: user.email ?? '',
			message: license.errorMessage(error)
		};
	}

	await setAuthorized(next.status === 'ready');
	session.set(next);
}

async function setAuthorized(value: boolean): Promise<void> {
	try {
		await invoke('set_session_authorized', { authorized: value });
	} catch (error) {
		console.error('Failed to set session authorization:', error);
	}
}

export const authActions = {
	async signUp(email: string, password: string): Promise<void> {
		await license.register(email, password);
		// O listener de autenticação atualiza o estado para verify_email.
	},

	async signIn(email: string, password: string): Promise<void> {
		await license.signIn(email, password);
	},

	async signOut(): Promise<void> {
		await setAuthorized(false);
		await license.logOut();
		session.set({ status: 'signed_out' });
	},

	async resendVerification(): Promise<void> {
		await license.resendVerification();
	},

	async continueAfterVerify(): Promise<void> {
		const user = await license.reloadUser();
		if (user) await refresh(user);
		else session.set({ status: 'signed_out' });
	},

	async activate(rawKey: string): Promise<void> {
		session.set({ status: 'loading' });
		try {
			const next = await license.activateKey(rawKey);
			await setAuthorized(next.status === 'ready');
			session.set(next);
		} catch (error) {
			const user = license.currentUser();
			if (user) await refresh(user);
			throw error;
		}
	},

	async retry(): Promise<void> {
		const user = license.currentUser();
		if (user) await refresh(user);
		else session.set({ status: 'signed_out' });
	}
};
