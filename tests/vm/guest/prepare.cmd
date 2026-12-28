@echo off
rem Dans la VM jetable seulement : son coupe, et Smart App Control desactive car les builds de test ne sont pas signes.
net stop Audiosrv /y
sc config Audiosrv start= disabled
sc query Audiosrv
reg add HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy /v VerifiedAndReputablePolicyState /t REG_DWORD /d 0 /f
echo.| citool -r
rem rgnupdt ouvre une console 33 s apres le demarrage et prend le premier plan : un glisser en cours est alors lache.
reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\rgnupdt.exe" /v Debugger /d "%SystemRoot%\System32\systray.exe" /f
