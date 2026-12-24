# Photographie la fenêtre du banc d'essai, HUD compris (les captures BANC_CAPTURES
# ne contiennent ni le HUD, ni le chat, ni les menus egui : ils sont dessinés après).
# Avant : les variables BANC_... et SIM_... voulues. Exemple :
#   photo_fenetre.ps1 -Nom hud -Instants 8,14     -> target/banc/captures/hud_8s.png...
# (instants en secondes depuis le lancement ; le programme est arrêté après la dernière)
param([string]$Nom = 'fenetre', [double[]]$Instants = @(8))
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Fenetre {
  public struct R { public int l, t, r, b; }
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][Fenetre]::SetProcessDPIAware()
$racine = (Get-Location).Path
$env:BANC_FENETRE = '1'
$env:BANC_DUREE = '60'
$jeu = Start-Process "$racine\target\debug\ring_racers.exe" -PassThru -WindowStyle Normal -RedirectStandardOutput "$racine\target\banc\$Nom.txt" -RedirectStandardError "$racine\target\banc\$Nom.err.txt"
$debut = Get-Date
try {
  foreach ($s in $Instants) {
    $reste = $s - ((Get-Date) - $debut).TotalSeconds
    if ($reste -gt 0) { Start-Sleep -Milliseconds ([int]($reste * 1000)) }
    $jeu.Refresh()
    $r = New-Object Fenetre+R
    [void][Fenetre]::GetClientRect($jeu.MainWindowHandle, [ref]$r)
    if ($r.r -le 0) { Write-Output "pas de fenêtre à $s s"; continue }
    $image = New-Object System.Drawing.Bitmap $r.r, $r.b
    $g = [System.Drawing.Graphics]::FromImage($image)
    $dc = $g.GetHdc()
    # (3 : l'intérieur de la fenêtre seulement, avec le contenu de la carte graphique)
    [void][Fenetre]::PrintWindow($jeu.MainWindowHandle, $dc, 3)
    $g.ReleaseHdc($dc); $g.Dispose()
    $image.Save("$racine\target\banc\captures\${Nom}_${s}s.png"); $image.Dispose()
    Write-Output "${Nom}_${s}s.png $($r.r) x $($r.b)"
  }
} finally { if (-not $jeu.HasExited) { $jeu.Kill() } }
