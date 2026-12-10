# The PowerShell scripts' lint (tools/lint.py pwsh). Left out: the scripts speak to a terminal
# (Write-Host), and play.ps1's Start-Game starts the game, with nothing to confirm.
@{
    ExcludeRules = @(
        'PSAvoidUsingWriteHost',
        'PSUseShouldProcessForStateChangingFunctions'
    )
}
