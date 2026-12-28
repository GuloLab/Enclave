@echo off
rem Dans la VM jetable seulement : son coupe, et Smart App Control desactive car les builds de test ne sont pas signes.
net stop Audiosrv /y
sc config Audiosrv start= disabled
sc query Audiosrv
reg add HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy /v VerifiedAndReputablePolicyState /t REG_DWORD /d 0 /f
echo.| citool -r
