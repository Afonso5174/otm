# Arranca o `tauri dev` num terminal elevado (UAC).
# Necessário para testar otimizações que escrevem em HKLM/serviços.
$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot

# Com -Verb RunAs, o -WorkingDirectory é ignorado (arranca em System32),
# por isso mudamos de pasta explicitamente dentro do comando.
$command = '/k cd /d "' + $root + '" && npm run tauri dev'

Start-Process -FilePath 'cmd.exe' -Verb RunAs -ArgumentList $command
