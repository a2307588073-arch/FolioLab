@echo off
setlocal
if not exist "%~dp0local-paper-vault.exe" (
  echo Put start-demo.cmd next to local-paper-vault.exe and pdfium.dll.
  exit /b 1
)
if "%LOCALAPPDATA%"=="" exit /b 1
set "LPV_DATA_DIR=%LOCALAPPDATA%\LocalPaperVaultDemo\Host"
start "" /D "%~dp0." "%~dp0local-paper-vault.exe"
set "LPV_DATA_DIR=%LOCALAPPDATA%\LocalPaperVaultDemo\Peer"
start "" /D "%~dp0." "%~dp0local-paper-vault.exe"
endlocal
