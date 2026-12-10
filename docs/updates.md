# Publicar atualizações do OTM pelo GitHub (grátis)

O updater usa **GitHub Releases** para alojar o instalador e o manifesto `latest.json`. Não precisas de servidor. O workflow `.github/workflows/release.yml` compila e publica uma release Windows quando é enviada uma tag `v*`.

## 1. Repositório GitHub

O repositório configurado é [github.com/Afonso5174/otm](https://github.com/Afonso5174/otm). Tem de ser público para que todos os utilizadores possam descarregar as releases sem login. Está criado, mas ainda vazio; o diretório local também não está ligado a um repositório Git.

O endpoint do updater já está definido para este repositório. O workflow também o configura automaticamente a partir de `OWNER/REPOSITORY`, para manter o build alinhado com o repositório.

## 2. Guardar a chave privada como Secret

A chave privada do updater foi gerada e guardada fora do projeto em:

```text
%USERPROFILE%\.tauri\otm-updater.key
```

A chave pública está em `%USERPROFILE%\.tauri\otm-updater.key.pub` e já está configurada em `src-tauri/tauri.conf.json`.

**Nunca** publiques, envies ou coloques `otm-updater.key` no repositório. No PowerShell, com GitHub CLI instalado e autenticado (`gh auth login`), envia o conteúdo diretamente para o secret do repositório, sem o imprimir no terminal:

```powershell
Get-Content -Raw "$env:USERPROFILE\.tauri\otm-updater.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY --repo Afonso5174/otm
```

A chave foi criada **sem password**. Não é necessário criar o secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Guarda também uma cópia segura da chave privada: se a perderes, as versões já instaladas não aceitarão atualizações assinadas por uma chave diferente.

## 3. Configurar Firebase no GitHub Actions

O `.env` local está ignorado pelo Git, por isso o build do GitHub Actions não o recebe. Em **GitHub → Settings → Secrets and variables → Actions → Variables**, cria estas variáveis usando os mesmos valores do `.env` local:

- `VITE_FIREBASE_API_KEY`
- `VITE_FIREBASE_AUTH_DOMAIN`
- `VITE_FIREBASE_PROJECT_ID`
- `VITE_FIREBASE_APP_ID`
- `VITE_FIREBASE_MESSAGING_SENDER_ID`
- `VITE_FIREBASE_STORAGE_BUCKET`
- `VITE_FIREBASE_DATABASE_URL`

A configuração Firebase do cliente é pública; usa **Variables**, não precisa de ser um Secret. O workflow valida que todas estão definidas antes de compilar.

## 4. Fazer a primeira release

As versões têm de coincidir em `src-tauri/tauri.conf.json` e `src-tauri/Cargo.toml` (agora `0.1.0`). O repositório remoto está vazio e `D:\otm` ainda não está inicializado como Git. Depois de confirmar que esta é a pasta certa para publicar, podes ligá-la assim:

```powershell
cd D:\otm
git init -b main
git remote add origin https://github.com/Afonso5174/otm.git
git add .
git commit -m "Initial OTM release"
git push -u origin main
```

Confirma antes que o `.env` local não foi adicionado (está no `.gitignore`). Depois:

1. Em **GitHub → Settings → Actions → General**, confirma que o workflow tem permissão para criar releases. O workflow declara `contents: write`.
2. Cria e envia a tag que corresponde à versão atual:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

3. Em **GitHub → Actions**, confirma que `Publish OTM release` terminou sem erros.
4. Em **Releases**, descarrega o instalador Windows e instala-o. Os utilizadores têm de instalar uma vez esta versão preparada para receber updates; instalações antigas sem o updater não se atualizam sozinhas.

O workflow publica o instalador, os ficheiros de assinatura e `latest.json`. O OTM verifica atualizações ao arrancar e depois a cada 12 horas; se houver uma, mostra **Install and restart**.

## 5. Publicar versões seguintes

Antes de cada release, aumenta a versão em `src-tauri/tauri.conf.json` e `src-tauri/Cargo.toml` para o mesmo SemVer. Atualiza também `package.json` e `package-lock.json` para manter a versão do projeto alinhada. Depois envia o código e a tag correspondente. Exemplo para `0.1.1`:

```powershell
git add .
git commit -m "Prepare OTM 0.1.1"
git push origin main
git tag v0.1.1
git push origin v0.1.1
```

A versão nova tem de ser superior à instalada, senão o updater não oferece a atualização.

## 6. Segurança e limitações

- A assinatura Tauri protege o updater contra instaladores não assinados com a chave privada.
- A chave privada só deve existir neste computador e nos **GitHub Actions Secrets**; nunca em `.env`, no código ou num asset da release.
- A assinatura Tauri não é um certificado de assinatura de código Microsoft. O SmartScreen pode continuar a mostrar um aviso, sobretudo nas primeiras instalações.
- O workflow atual publica **Windows x64**. Outros sistemas operativos/arquiteturas exigem runners e builds próprios.
- GitHub Releases é gratuito para este uso em repositório público; as releases ficam acessíveis publicamente.
