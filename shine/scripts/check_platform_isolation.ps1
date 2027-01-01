# Fails if OS/windowing code appears outside src/platform
$pattern = 'winit|softbuffer|target_os|cfg\((windows|unix|target_family)|windows::|winapi|objc2|android_activity'
$hits = Get-ChildItem -Path src -Recurse -Filter *.rs |
    Where-Object { $_.FullName -notmatch '[\\/]src[\\/]platform[\\/]' } |
    Select-String -Pattern $pattern |
    Where-Object { $_.Line.TrimStart() -notlike '//*' }
if ($hits) {
    $hits | ForEach-Object { Write-Error "$($_.Path):$($_.LineNumber): $($_.Line.Trim())" }
    exit 1
}
Write-Host 'platform isolation: ok'
