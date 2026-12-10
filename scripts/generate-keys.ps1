# Gera keys no formato OTM-XXXX-XXXX-XXXX-XXXX-XXXX.
# Uso:
#   powershell -ExecutionPolicy Bypass -File scripts\generate-keys.ps1
#   powershell -ExecutionPolicy Bypass -File scripts\generate-keys.ps1 -Count 25
#
# Depois cria um nó na Realtime Database, em "ChavesRegisto":
#   Nome do nó = a key
#   Valor     = true   (boolean)
#
# A app muda o valor para false quando a key é usada.

param(
    [int]$Count = 10
)

$alphabet = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789'.ToCharArray()

for ($i = 0; $i -lt $Count; $i++) {
    $chars = for ($j = 0; $j -lt 20; $j++) {
        $alphabet | Get-Random
    }
    $raw = -join $chars
    $groups = for ($g = 0; $g -lt 5; $g++) {
        $raw.Substring($g * 4, 4)
    }
    'OTM-' + ($groups -join '-')
}
