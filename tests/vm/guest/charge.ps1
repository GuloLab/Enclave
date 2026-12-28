# Contrôle du plafond : charge volontaire de tous les processeurs pendant 15 s.
Say "charge volontaire sur $([Environment]::ProcessorCount) processeurs"
$p = 1..[Environment]::ProcessorCount | ForEach-Object { Start-Process powershell -ArgumentList '-NoProfile -Command "$e=(Get-Date).AddSeconds(15); while((Get-Date) -lt $e){}"' -WindowStyle Hidden -PassThru }
$p | Wait-Process -Timeout 60
Say "charge finie"
