<#
.SYNOPSIS
    Compila o job e registra (ou remove) a tarefa no Agendador de Tarefas do Windows.
    Padrao: 08:00, 13:00 e 18:00; resumos em %USERPROFILE%\Documents\Notas Tecnicas NF-e.

.EXAMPLE
    .\agendar.ps1
    .\agendar.ps1 -Horarios '07:30','12:30','17:30' -Saida 'D:\Fiscal\NTs'
    .\agendar.ps1 -Provedor cowork
    .\agendar.ps1 -Provedor cowork -PastaCowork 'C:\Users\eu\OneDrive - Empresa\Documents\Cowork'
    .\agendar.ps1 -Remover
#>
param(
    [string[]] $Horarios = @('08:00', '13:00', '18:00'),
    [string] $Saida,
    [string] $Modelo,
    [ValidateSet('copilot', 'cowork')]
    [string] $Provedor = 'copilot',
    [string] $PastaCowork,
    [switch] $Remover
)

$ErrorActionPreference = 'Stop'
$nomeTarefa = 'Resumo da Nota Tecnica NF-e'
$pastaTarefa = '\TaskFlow\'

if ($Remover) {
    Unregister-ScheduledTask -TaskName $nomeTarefa -TaskPath $pastaTarefa -Confirm:$false
    Write-Host "Tarefa '$pastaTarefa$nomeTarefa' removida."
    return
}

# Instala fora de target\ para um cargo clean nao quebrar o agendamento.
Push-Location $PSScriptRoot
try {
    cargo build --release
    if ($LASTEXITCODE -ne 0) { throw 'cargo build --release falhou.' }
} finally {
    Pop-Location
}
$instalacao = Join-Path $env:LOCALAPPDATA 'nfe-nota-tecnica-resumo'
New-Item -ItemType Directory -Force $instalacao | Out-Null
$exe = Join-Path $instalacao 'nfe-nota-tecnica-resumo.exe'
Copy-Item (Join-Path $PSScriptRoot 'target\release\nfe-nota-tecnica-resumo.exe') $exe -Force

$argumentos = @("--provedor $Provedor")
if ($Saida) { $argumentos += "--saida `"$Saida`"" }
if ($Modelo) { $argumentos += "--modelo $Modelo" }

if ($Provedor -eq 'cowork') {
    # Caminho explicito: a variavel OneDriveCommercial pode nao chegar a tarefa ate um novo logon.
    if (-not $PastaCowork) {
        $oneDrive = [Environment]::GetEnvironmentVariable('OneDriveCommercial', 'User')
        if (-not $oneDrive) { throw 'OneDrive de trabalho nao sincronizado: informe -PastaCowork.' }
        $PastaCowork = Join-Path $oneDrive 'Documents\Cowork'
    }
    if (-not (Test-Path $PastaCowork -PathType Container)) { throw "Pasta do Cowork nao encontrada: $PastaCowork" }
    $argumentos += "--pasta-cowork `"$PastaCowork`""

    # O Cowork descobre sozinho as skills em Documents/Cowork/skills/<nome>/SKILL.md.
    $pastaSkill = Join-Path $PastaCowork 'skills\nfe-nota-tecnica-resumo'
    New-Item -ItemType Directory -Force $pastaSkill | Out-Null
    Copy-Item (Join-Path $PSScriptRoot 'cowork\SKILL.md') (Join-Path $pastaSkill 'SKILL.md') -Force
    Write-Host "Skill copiada para $pastaSkill"
}

$acao = New-ScheduledTaskAction -Execute $exe -Argument ($argumentos -join ' ') -WorkingDirectory $instalacao
$gatilhos = $Horarios | ForEach-Object { New-ScheduledTaskTrigger -Daily -At $_ }
# StartWhenAvailable: se o PC estava desligado no horario, roda assim que possivel.
$config = New-ScheduledTaskSettingsSet -StartWhenAvailable -RunOnlyIfNetworkAvailable `
    -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries `
    -MultipleInstances IgnoreNew -ExecutionTimeLimit (New-TimeSpan -Hours 1)
# Logon interativo: o job usa o login do Copilot CLI do seu usuario.
$principal = New-ScheduledTaskPrincipal -UserId "$env:USERDOMAIN\$env:USERNAME" -LogonType Interactive -RunLevel Limited

Register-ScheduledTask -TaskName $nomeTarefa -TaskPath $pastaTarefa -Action $acao -Trigger $gatilhos `
    -Settings $config -Principal $principal -Force `
    -Description "Baixa a nota tecnica mais recente do Portal da NF-e e gera o resumo (provedor: $Provedor)." | Out-Null

Write-Host "Tarefa '$pastaTarefa$nomeTarefa' registrada para $($Horarios -join ', ') com o provedor $Provedor."
Write-Host "Executável: $exe"
