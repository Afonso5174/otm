# OTM — Login e licenças (Firebase Auth + Realtime Database)

Login obrigatório com **email/password**. Cada conta fica ligada ao **UUID da motherboard** (HWID) do PC através de uma key criada por ti na Realtime Database.

## 1. Firebase Console

1. Abre o projeto em https://console.firebase.google.com
2. **Authentication → Sign-in method → Email/Password → Enable**
3. **Realtime Database** já existe em:
   `https://appotm-82292-default-rtdb.europe-west1.firebasedatabase.app`
4. **Project settings → General → Your apps → Web app** e copia:
   - `apiKey`
   - `authDomain`
   - `projectId`
   - `appId`
   - `messagingSenderId`
   - `storageBucket`
   - `databaseURL`

O `.env` na raiz do projeto já está preenchido com estes valores. O `apiKey` é público por design; não coloques aqui service account keys.

> As variáveis `VITE_*` são incorporadas no build. Depois de alterares o `.env`, reinicia `npm run dev` e volta a compilar para release.

## 2. Verificação de email

O login exige **email verificado**. Ao criar conta, a app envia o email de verificação; o utilizador tem de abrir o link antes de poder ativar a key. A app mostra **Resend email** e **I've verified — continue**.

## 3. Regras da Realtime Database

O ficheiro `database.rules.json` na raiz já contém as regras.

Opção A — Firebase Console:

1. **Realtime Database → Rules**
2. Cola o conteúdo de `database.rules.json`
3. **Publish**

Opção B — Firebase CLI:

```powershell
firebase use --add
firebase deploy --only database
```

Regras principais:

- `Usuarios/{uid}`: só o próprio utilizador autenticado e com email verificado lê/escreve. O nó só pode ser **criado uma vez**, apenas com `HWID` (GUID em maiúsculas).
- `ChavesRegisto/{key}`: leitura exige autenticação + email verificado. Um cliente só pode mudar uma key de `true` para `false` (consumi-la). Não pode criar keys nem reativá-las.
- `AppInfo`: leitura pública, escrita apenas pelo admin no Console.

> A base estava pública (qualquer pessoa conseguia ler `Usuarios` e `ChavesRegisto`). Depois de publicares estas regras, qualquer outro cliente antigo que aceda à base sem login deixa de funcionar.

## 4. Estrutura

```text
Usuarios/{uid}
  HWID: "074615C0-7340-11EB-80EC-8C8CAAE6D1C1"

ChavesRegisto/{KEY}
  true   -> key válida, ainda não usada
  false  -> key usada, revogada, ou nó de enchimento para o ramo não desaparecer

AppInfo
  Link: "..."
  Versao: 1.1
```

A app **não guarda a key** em `Usuarios/{uid}`. A key só é validada na ativação; depois disso a licença é o par `uid + HWID`.

## 5. Criar keys (manual)

Gera keys com:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\generate-keys.ps1 -Count 10
```

Para cada key:

1. Realtime Database → **ChavesRegisto** → **+**
2. Nome = a key (ex.: `OTM-7K9M-PQRS-TUVW-XYZ2-3456`)
3. Valor = **true** (boolean)

Podes manter uma key falsa com valor `false` para impedir que o ramo `ChavesRegisto` desapareça quando fica vazio.

Na ativação, a app muda a key de `true` para `false` e cria `Usuarios/{uid}/HWID` na mesma atualização.

## 6. Reset de HWID / troca de PC

Quando um utilizador muda de PC ou reinstala o Windows:

1. Realtime Database → **Usuarios** → apaga o nó `{uid}`
2. Se quiseres que ele reutilize a mesma key: **ChavesRegisto** → nó da key → volta a `true`
3. O utilizador entra na app no PC novo e ativa a key outra vez.

## 7. Revogar uma licença

- Realtime Database → **Usuarios** → apaga o nó `{uid}`

A app bloqueia no próximo arranque online. Se estiver offline, a cache local pode durar até 24 horas.

## 8. Notas

- HWID = `Win32_ComputerSystemProduct.UUID` em maiúsculas (não muda com a reinstalação do Windows).
- A sessão offline é aceite durante **24 horas** após a última validação online.
- Como a key não fica guardada na conta, as regras não conseguem provar que um `Usuarios/{uid}` foi criado através de uma key. Um utilizador autenticado que fale diretamente com a base poderia criar o seu próprio nó. Para enforcement forte seria necessário um backend/Cloud Function que valide e consuma a key.
- A verificação no cliente protege contra partilha casual de contas, mas não impede alterações ao binário.
