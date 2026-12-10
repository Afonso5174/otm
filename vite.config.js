import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';

const host = process.env.TAURI_DEV_HOST || '127.0.0.1';

export default defineConfig({
	plugins: [sveltekit()],
	// Vite options tailored for Tauri development and Hot Module Reload
	clearScreen: false,
	server: {
		port: 5173,
		strictPort: true,
		host,
		hmr: host === '127.0.0.1' ? true : { protocol: 'ws', host, port: 5174 },
		watch: {
			// 3. tell vite to ignore watching `src-tauri`
			ignored: ['**/src-tauri/**']
		}
	}
});
