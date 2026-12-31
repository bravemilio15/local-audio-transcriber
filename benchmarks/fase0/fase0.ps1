# Prepara un entorno aislado y ejecuta la fase 0. No instala nada fuera de esta carpeta.
# Uso:  .\fase0.ps1 --solo-equipo
#       .\fase0.ps1
#       .\fase0.ps1 --modelos cohere nano qwen
#       .\fase0.ps1 --motor cuda
#       .\fase0.ps1 vivo --app msedge
$ErrorActionPreference = 'Stop'
$carpeta = $PSScriptRoot
$python = Join-Path $carpeta '.venv\Scripts\python.exe'

if (-not (Test-Path $python)) {
    if (-not (Get-Command py -ErrorAction SilentlyContinue)) {
        Write-Host 'Falta Python. Instala con:  winget install Python.Python.3.12'
        Write-Host 'Luego abre otra ventana de PowerShell y repite.'
        exit 1
    }
    Write-Host 'Creando el entorno...'
    & py -3 -m venv (Join-Path $carpeta '.venv')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

$paquetes = @('-r', (Join-Path $carpeta 'requirements.txt'))
if ($args -contains 'cuda') { $paquetes += 'transcribe-cpp[cu12]==0.6.0' }
& $python -m pip install --quiet --disable-pip-version-check @paquetes
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$programa = 'fase0.py'
$opciones = @($args)
if ($args.Count -gt 0 -and $args[0] -eq 'vivo') {
    $programa = 'vivo.py'
    $opciones = @($args | Select-Object -Skip 1)
}
& $python (Join-Path $carpeta $programa) @opciones
exit $LASTEXITCODE
