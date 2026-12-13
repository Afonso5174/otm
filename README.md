# OTM Gaming Optimizer

![OTM Logo](https://img.shields.io/badge/OTM-Gaming%20Optimizer-blue?style=for-the-badge)

Um otimizador de performance para jogos inspirado em hone.gg e Razer Cortex, reescrito em Tauri para uma experiência mais leve e moderna.

## Tecnologias

- **Frontend:** Svelte + SvelteKit + Tailwind CSS
- **Backend:** Rust + Tauri
- **Sistema:** Windows API (Service Control, Registry, Process Management)

## Recursos

- **Game Booster** - Suspensão de processos em segundo plano
- **Auto-Purge RAM** - Limpa working sets quando a RAM livre cai abaixo do limite (cooldown de 60 s)
- **Timer Resolution 0.5 ms** - Ativado com o Game Boost e restaurado ao desligar
- **System Booster** - Otimizações de registro TCP e prioridade CPU
- **Game Profiles** - Presets para FPS, Battle Royale, MOBA, RPG, com CPU affinity (all / physical / custom)
- **Power Management** - Ultimate Performance e desativação do USB Selective Suspend, com restauro
- **Network Monitor** - Latência e jitter TCP para Cloudflare, Google, Valve e Riot
- **DNS Switcher** - Cloudflare, Google, Quad9 ou DHCP automático + flush de DNS
- **Custom Whitelist** - Executáveis que nunca são suspensos nem limpos
- **Safety** - Create Restore Point e exportação/importação do perfil de tweaks
- **System Cleaner** - Limpeza de cache do Windows, Chrome, Firefox, Discord
- **Game Detection** - Detecta jogos em execução

## Login e licenças

A app exige login com email/password e uma licença vitalícia ligada ao **HWID** do PC.

1. Configura o Firebase seguindo [docs/firebase-license-setup.md](docs/firebase-license-setup.md).
2. Define `VITE_FIREBASE_*` e `VITE_FIREBASE_DATABASE_URL` no `.env` da raiz.
3. Cria as keys manualmente na Realtime Database, em `ChavesRegisto` (valor boolean `true`).

Sem internet, a última licença validada é aceite durante 24 horas.

## Atualizações

O updater usa GitHub Releases e GitHub Actions (sem servidor próprio). Configuração da chave e publicação: [docs/updates.md](docs/updates.md).

## Desenvolvimento

```bash
# Instalar dependências Rust
cargo build

# Instalar dependências Node.js
npm install

# Desenvolvimento
cargo tauri dev

# Build de produção
cargo tauri build
```

## Estrutura do Projeto

```
otm/
├── src/                    # Frontend Svelte
│   ├── lib/
│   │   ├── components/     # Componentes reutilizáveis
│   │   ├── stores/        # Stores de estado (Svelte)
│   │   └── types.ts       # Tipos TypeScript
│   ├── routes/             # Páginas do SvelteKit
│   ├── app.html           # Template HTML
│   └── app.scss           # Estilos globais
├── src-tauri/              # Backend Rust
│   ├── src/
│   │   ├── commands.rs    # Comandos Tauri
│   │   ├── lib.rs         # Entry point
│   │   └── services/      # Serviços de sistema
│   ├── Cargo.toml
│   └── tauri.conf.json
├── vite.config.js
├── tailwind.config.js
├── svelte.config.js
└── package.json
```

## Inspirações

- [hone.gg](https://hone.gg) - Interface moderna e otimizações de rede
- [Razer Cortex](https://www.razer.com/cortex) - Game Booster com limpeza de sistema