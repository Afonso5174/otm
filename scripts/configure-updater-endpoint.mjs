import { readFile, writeFile } from 'node:fs/promises';

const repository = process.env.GITHUB_REPOSITORY;
if (!repository || !/^[\w.-]+\/[\w.-]+$/.test(repository)) {
	throw new Error('GITHUB_REPOSITORY must be set as OWNER/REPOSITORY.');
}

const configPath = new URL('../src-tauri/tauri.conf.json', import.meta.url);
const config = JSON.parse(await readFile(configPath, 'utf8'));
const endpoint = `https://github.com/${repository}/releases/latest/download/latest.json`;

if (!config.plugins?.updater) {
	throw new Error('Updater configuration is missing from tauri.conf.json.');
}

config.plugins.updater.endpoints = [endpoint];
await writeFile(configPath, `${JSON.stringify(config, null, 2)}\n`);
console.log(`Updater endpoint configured for ${repository}.`);
