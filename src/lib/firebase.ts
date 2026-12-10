import { getApp, getApps, initializeApp, type FirebaseApp } from 'firebase/app';
import { getAuth, type Auth } from 'firebase/auth';
import { getDatabase, type Database } from 'firebase/database';

const env = import.meta.env as Record<string, string | undefined>;

const firebaseConfig = {
	apiKey: env.VITE_FIREBASE_API_KEY ?? '',
	authDomain: env.VITE_FIREBASE_AUTH_DOMAIN ?? '',
	projectId: env.VITE_FIREBASE_PROJECT_ID ?? '',
	appId: env.VITE_FIREBASE_APP_ID ?? '',
	messagingSenderId: env.VITE_FIREBASE_MESSAGING_SENDER_ID ?? '',
	storageBucket: env.VITE_FIREBASE_STORAGE_BUCKET ?? '',
	databaseURL: env.VITE_FIREBASE_DATABASE_URL ?? ''
};

export const firebaseConfigured = Boolean(
	firebaseConfig.apiKey &&
		firebaseConfig.authDomain &&
		firebaseConfig.projectId &&
		firebaseConfig.appId &&
		firebaseConfig.databaseURL
);

let app: FirebaseApp | null = null;
let auth: Auth | null = null;
let db: Database | null = null;

// Inicialização preguiçosa: só cria a app quando a UI realmente precisa,
// para nunca tocar nas APIs do browser durante o prerender do SvelteKit.
function ensureApp(): FirebaseApp {
	if (!firebaseConfigured) throw new Error('FIREBASE_NOT_CONFIGURED');
	if (!app) {
		app = getApps().length > 0 ? getApp() : initializeApp(firebaseConfig);
	}
	return app;
}

export function requireAuth(): Auth {
	if (!firebaseConfigured) throw new Error('FIREBASE_NOT_CONFIGURED');
	if (!auth) auth = getAuth(ensureApp());
	return auth;
}

export function requireDatabase(): Database {
	if (!firebaseConfigured) throw new Error('FIREBASE_NOT_CONFIGURED');
	if (!db) db = getDatabase(ensureApp());
	return db;
}
