# Installs, reinstalls over a running copy, and uninstalls Blink Assist the way a person
# would (SPEC.md 9, M9), checking what Windows shows and what is left at each step.
# Run from the repository root on a Windows machine with nothing of Blink Assist on it:
#   pwsh scripts/install_check.ps1 path\to\Blink.Assist_x.y.z_x64-setup.exe
param([Parameter(Mandatory)][string]$Setup)
$ErrorActionPreference = 'Stop'

$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$summary = $env:GITHUB_STEP_SUMMARY
$data = Join-Path $env:LOCALAPPDATA 'BlinkAssist'
$dir = Join-Path $env:LOCALAPPDATA 'Blink Assist'
$startMenu = Join-Path ([Environment]::GetFolderPath('Programs')) 'Blink Assist.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Blink Assist.lnk'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstallKeys = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'

function Say([string]$line) {
  Write-Host $line
  if ($summary) { $line | Out-File -Append $summary }
}
function Check([bool]$ok, [string]$what) {
  if (-not $ok) { throw "Failed: $what" }
  Say "- $what"
}
function Entry {
  @(Get-ChildItem $uninstallKeys -ErrorAction SilentlyContinue | Get-ItemProperty |
    Where-Object { $_.DisplayName -eq 'Blink Assist' })
}
# Waits up to a minute for a condition: the installers hand over to helpers and return early.
function WaitFor([scriptblock]$cond) {
  foreach ($i in 1..60) { if (& $cond) { return $true }; Start-Sleep -Seconds 1 }
  return $false
}
function Show($what, $info) {
  Say "$what`: product '$($info.ProductName)', description '$($info.FileDescription)', version $($info.ProductVersion) / $($info.FileVersion), company '$($info.CompanyName)', copyright '$($info.LegalCopyright)'"
}

Say "### Install check on $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)"
Check (-not (Test-Path $dir) -and -not (Test-Path $data) -and @(Entry).Count -eq 0) 'starts with nothing of Blink Assist on the machine'

# The installer's own details, as Windows shows them in its Properties.
$setupInfo = (Get-Item $Setup).VersionInfo
Show 'Installer' $setupInfo
Check ($setupInfo.ProductName -eq 'Blink Assist' -and $setupInfo.ProductVersion -like "$version*") "installer is Blink Assist $version"
Check ($setupInfo.LegalCopyright -like '*Blink Assist*') 'installer carries the copyright'

# 1. Install.
Start-Process $Setup -ArgumentList '/S' -Wait
$exe = Get-ChildItem $dir -Filter *.exe | Where-Object { $_.Name -notmatch 'uninstall' } | Select-Object -First 1
Check ($null -ne $exe) "installs to $dir, for this user only"
$app = $exe.VersionInfo
Show 'Program' $app
Check ($app.ProductName -eq 'Blink Assist' -and $app.FileVersion -like "$version*") "program is Blink Assist $version"
Check ($app.LegalCopyright -like '*Blink Assist*') 'program carries the copyright'
$entry = @(Entry)
Check ($entry.Count -eq 1) 'one entry in Installed apps'
Check ($entry[0].DisplayVersion -eq $version -and $entry[0].Publisher -eq 'Blink Assist') "Installed apps shows version $version by Blink Assist"
$icon = ($entry[0].DisplayIcon -replace '"', '') -replace ',-?\d+$', ''
Check ($icon -and (Test-Path $icon)) 'Installed apps shows the app icon'
Check (Test-Path $startMenu) 'Start menu shortcut'

# 2. First run: history and Start with Windows.
$proc = $exe.BaseName
Start-Process $exe.FullName
Check (WaitFor { Test-Path (Join-Path $data 'blink.db') }) 'first run creates the history file'
Check (WaitFor { (Get-ItemProperty $run -ErrorAction SilentlyContinue).'Blink Assist' }) 'first run turns on Start with Windows'

# 3. Install again while it runs, as an update would: it is closed, replaced, history kept.
Check (WaitFor { Get-Process $proc -ErrorAction SilentlyContinue }) 'the app is running'
Start-Sleep -Seconds 3
Start-Process $Setup -ArgumentList '/S' -Wait
Check (WaitFor { -not (Get-Process $proc -ErrorAction SilentlyContinue) }) 'installing over a running copy closes it'
Check ((Test-Path $exe.FullName) -and @(Entry).Count -eq 1) 'still one installed copy'
Check (Test-Path (Join-Path $data 'blink.db')) 'history is kept across the reinstall'

# 4. Uninstall while it runs, leaving "Delete the application data" unticked.
Start-Process $exe.FullName
Check (WaitFor { Get-Process $proc -ErrorAction SilentlyContinue }) 'the app is running again'
Start-Sleep -Seconds 3
$un = Get-ChildItem $dir -Filter 'uninstall*.exe' | Select-Object -First 1
Check ($null -ne $un) 'uninstaller is installed'
Start-Process $un.FullName -ArgumentList '/S' -Wait
$gone = WaitFor {
  -not (Get-Process $proc -ErrorAction SilentlyContinue) -and
  -not (Test-Path $exe.FullName) -and -not (Test-Path $startMenu) -and -not (Test-Path $desktop) -and
  @(Entry).Count -eq 0 -and -not (Get-ItemProperty $run -ErrorAction SilentlyContinue).'Blink Assist'
}
if (-not $gone) {
  Say "Left: process $([bool](Get-Process $proc -ErrorAction SilentlyContinue)), program $(Test-Path $exe.FullName), Start menu $(Test-Path $startMenu), desktop $(Test-Path $desktop), entry $(@(Entry).Count), Run $([bool](Get-ItemProperty $run -ErrorAction SilentlyContinue).'Blink Assist')"
}
Check $gone 'uninstalling a running copy closes it and removes the program, shortcuts, Installed apps entry and Start with Windows'
Check (Test-Path (Join-Path $data 'blink.db')) 'history is kept unless you ask to delete it'

Remove-Item -Recurse -Force $data
Say 'Install, reinstall and uninstall: all checks passed.'
