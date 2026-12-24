param(
    [string]$Filter = "",
    [string]$Status = "Running",
    [int]$Limit = 25
)

$services = Get-Service -ErrorAction SilentlyContinue

if ($Status -and $Status.ToLower() -ne "all") {
    $services = $services | Where-Object { $_.Status.ToString().ToLower() -eq $Status.ToLower() }
}

if ($Filter) {
    $services = $services | Where-Object {
        $_.Name -like "*$Filter*" -or $_.DisplayName -like "*$Filter*"
    }
}

$selected = $services | Sort-Object Name | Select-Object -First $Limit
if (-not $selected) {
    Write-Output "Eşleşen Windows servisi bulunamadı."
    exit 0
}

Write-Output ("Windows Servisleri (Durum: {0}, Filtre: '{1}', Gösterilen: {2})`n" -f $Status, $Filter, @($selected).Count)
$selected | Format-Table -AutoSize Status, Name, DisplayName | Out-String -Width 120 | Write-Output
