import {
	createUserWithEmailAndPassword,
	onAuthStateChanged,
	sendEmailVerification,
	signInWithEmailAndPassword,
	signOut,
	type User
} from 'firebase/auth';
import { get, ref, update } from 'firebase/database';
import { invoke } from '@tauri-apps/api/core';
import { firebaseConfigured, requireAuth, requireDatabase } from './firebase';
import { getHwid } from './hwid';

const CACHE_MAX_AGE_MS = 24 * 60 * 60 * 1000;
const NETWORK_TIMEOUT_MS = 10_000;

export type SessionState =
	| { status: 'loading' }
	| { status: 'not_configured' }
	| { status: 'signed_out' }
	| { status: 'verify_email'; email: string }
	| { status: 'activate'; email: string; hwid: string }
	| { status: 'hwid_mismatch'; email: string; hwid: string }
	| { status: 'invalid'; email: string; reason: string }
	| { status: 'error'; email?: string; message: string }
	| { status: 'ready'; email: string; hwid: string; offline: boolean };

type LicenseCache = {
	v: 2;
	uid: string;
	email: string;
	hwid: string;
	validatedAt: number;
};

export { firebaseConfigured };

/** Registo: cria a conta e envia o email de verificação. */
export async function register(email: string, password: string): Promise<void> {
	const auth = requireAuth();
	const normalized = email.trim().toLowerCase();

	const cred = await createUserWithEmailAndPassword(auth, normalized, password);
	await sendEmailVerification(cred.user);
}

/** Login com email/password. */
export async function signIn(email: string, password: string): Promise<void> {
	const auth = requireAuth();
	await signInWithEmailAndPassword(auth, email.trim().toLowerCase(), password);
}

/** Termina a sessão e limpa a cache offline. */
export async function logOut(): Promise<void> {
	try {
		await signOut(requireAuth());
	} finally {
		await clearCache();
	}
}

/** Reenvia o email de verificação. */
export async function resendVerification(): Promise<void> {
	const user = requireAuth().currentUser;
	if (!user) throw new Error('Not signed in.');
	await sendEmailVerification(user);
}

/** Recarrega o utilizador e força um novo ID token (email_verified atualizado). */
export async function reloadUser(): Promise<User | null> {
	const auth = requireAuth();
	const user = auth.currentUser;
	if (!user) return null;
	await user.reload();
	await user.getIdToken(true);
	return auth.currentUser;
}

/** Subscreve alterações de autenticação (login/logout). */
export function watchAuth(callback: (user: User | null) => void): () => void {
	if (!firebaseConfigured) return () => {};
	return onAuthStateChanged(requireAuth(), callback);
}

/** Utilizador autenticado atual (ou null). */
export function currentUser(): User | null {
	if (!firebaseConfigured) return null;
	return requireAuth().currentUser;
}

/**
 * Lê a licença da Realtime Database.
 *
 * - Sem `Usuarios/{uid}` -> precisa de ativar uma key.
 * - Com HWID diferente -> bloqueado (reset manual pelo admin).
 * - HWID igual -> autorizado.
 */
export async function resolveSession(user: User): Promise<SessionState> {
	const email = user.email ?? '';
	if (!user.emailVerified) {
		return { status: 'verify_email', email };
	}

	let hwid: string;
	try {
		hwid = await getHwid();
	} catch (error) {
		return { status: 'error', email, message: `Could not read this PC's hardware ID: ${String(error)}` };
	}

	try {
		const db = requireDatabase();
		const snapshot = await withTimeout(
			get(ref(db, `Usuarios/${user.uid}`)),
			NETWORK_TIMEOUT_MS
		);

		if (!snapshot.exists()) {
			return { status: 'activate', email, hwid };
		}

		const stored = snapshot.child('HWID').val();
		if (typeof stored !== 'string' || stored.trim().toUpperCase() !== hwid) {
			return { status: 'hwid_mismatch', email, hwid };
		}

		await writeCache({
			v: 2,
			uid: user.uid,
			email,
			hwid,
			validatedAt: Date.now()
		});

		return { status: 'ready', email, hwid, offline: false };
	} catch (error) {
		if (isOfflineError(error)) {
			return offlineFallback(user, email, hwid);
		}
		return {
			status: 'error',
			email,
			message: `Could not validate your license: ${errorMessage(error)}`
		};
	}
}

/**
 * Ativa uma key neste PC.
 *
 * A key em `ChavesRegisto/{key}` tem de estar a `true`. A ativação consome-a
 * (`false`, mantendo o nó para o ramo não desaparecer) e cria
 * `Usuarios/{uid}/HWID` na mesma atualização atómica.
 */
export async function activateKey(rawKey: string): Promise<SessionState> {
	const user = requireAuth().currentUser;
	if (!user) throw new Error('Not signed in.');

	const key = normalizeKey(rawKey);
	if (!key) throw new Error('Enter a license key.');
	if (!user.emailVerified) return { status: 'verify_email', email: user.email ?? '' };

	const db = requireDatabase();
	const hwid = await getHwid();

	const keySnapshot = await withTimeout(
		get(ref(db, `ChavesRegisto/${key}`)),
		NETWORK_TIMEOUT_MS
	);

	if (!keySnapshot.exists() || keySnapshot.val() !== true) {
		throw new Error('Invalid or already used key.');
	}

	try {
		await withTimeout(
			update(ref(db), {
				[`ChavesRegisto/${key}`]: false,
				[`Usuarios/${user.uid}/HWID`]: hwid
			}),
			NETWORK_TIMEOUT_MS
		);
	} catch (error) {
		if (isOfflineError(error)) {
			throw new Error('No connection. Connect to the internet to activate.');
		}
		if (isPermissionDenied(error)) {
			// Outro cliente pode ter consumido a key entretanto.
			throw new Error('This key is no longer available. Ask for a new one.');
		}
		throw error;
	}

	return resolveSession(user);
}

/** Lê a cache offline (desencriptada pelo backend com DPAPI). */
export async function readCache(): Promise<LicenseCache | null> {
	try {
		const raw = await invoke<string | null>('load_license_cache');
		if (!raw) return null;
		const parsed = JSON.parse(raw) as Partial<LicenseCache>;
		if (parsed.v !== 2 || !parsed.uid || !parsed.hwid || !parsed.validatedAt) {
			return null;
		}
		return parsed as LicenseCache;
	} catch (error) {
		console.error('Failed to read license cache:', error);
		return null;
	}
}

export async function clearCache(): Promise<void> {
	try {
		await invoke('clear_license_cache');
	} catch (error) {
		console.error('Failed to clear license cache:', error);
	}
}

/** Mensagem de erro legível para a UI (em inglês). */
export function errorMessage(error: unknown): string {
	const code = (error as { code?: string })?.code ?? '';

	switch (code) {
		case 'auth/invalid-credential':
		case 'auth/wrong-password':
		case 'auth/user-not-found':
		case 'auth/invalid-login-credentials':
			return 'Incorrect email or password.';
		case 'auth/invalid-email':
			return 'Enter a valid email address.';
		case 'auth/email-already-in-use':
			return 'This email is already registered. Sign in instead.';
		case 'auth/invalid-api-key':
			return 'The Firebase API key is invalid. Check the .env configuration.';
		case 'auth/weak-password':
			return 'Password must be at least 6 characters.';
		case 'auth/too-many-requests':
			return 'Too many attempts. Wait a moment and try again.';
		case 'auth/network-request-failed':
			return 'Network error. Check your connection.';
		case 'PERMISSION_DENIED':
		case 'permission_denied':
		case 'database/permission-denied':
			return 'Permission denied by the database rules.';
		case 'UNAVAILABLE':
		case 'otm/timeout':
			return 'No connection to the database.';
		case 'FIREBASE_NOT_CONFIGURED':
			return 'Firebase is not configured. Fill in the VITE_FIREBASE_* values in .env.';
		default:
			return (error as Error)?.message || String(error);
	}
}

export { onAuthStateChanged };

// ---------------------------------------------------------------------------

function normalizeKey(rawKey: string): string {
	return rawKey.trim().toUpperCase().replace(/\s+/g, '-');
}

async function writeCache(cache: LicenseCache): Promise<void> {
	try {
		await invoke('save_license_cache', { payload: JSON.stringify(cache) });
	} catch (error) {
		console.error('Failed to save license cache:', error);
	}
}

async function offlineFallback(user: User, email: string, hwid: string): Promise<SessionState> {
	const cache = await readCache();
	if (!cache) {
		return {
			status: 'error',
			email,
			message: 'No internet connection and no offline license cache. Connect to the internet once to activate.'
		};
	}

	if (cache.uid !== user.uid || cache.hwid !== hwid) {
		return {
			status: 'error',
			email,
			message: 'The offline cache does not match this PC. Connect to the internet to validate the license.'
		};
	}

	if (Date.now() - cache.validatedAt > CACHE_MAX_AGE_MS) {
		return {
			status: 'error',
			email,
			message: 'The offline license expired (24h). Connect to the internet to validate again.'
		};
	}

	return { status: 'ready', email, hwid, offline: true };
}

function withTimeout<T>(promise: Promise<T>, ms: number): Promise<T> {
	return new Promise<T>((resolve, reject) => {
		const timer = setTimeout(() => {
			const error = new Error('Database request timed out.');
			(error as Error & { code?: string }).code = 'otm/timeout';
			reject(error);
		}, ms);

		promise.then(
			(value) => {
				clearTimeout(timer);
				resolve(value);
			},
			(error) => {
				clearTimeout(timer);
				reject(error);
			}
		);
	});
}

function isOfflineError(error: unknown): boolean {
	const code = (error as { code?: string })?.code ?? '';
	const message = String((error as { message?: string })?.message ?? error);
	return (
		code === 'otm/timeout' ||
		code === 'UNAVAILABLE' ||
		code === 'unavailable' ||
		code === 'auth/network-request-failed' ||
		message.toLowerCase().includes('offline') ||
		message.toLowerCase().includes('network')
	);
}

function isPermissionDenied(error: unknown): boolean {
	const code = (error as { code?: string })?.code ?? '';
	return code === 'PERMISSION_DENIED' || code === 'permission_denied';
}
