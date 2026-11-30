@echo off
setlocal EnableExtensions

set "ROOT=%~dp0"
set "BUNDLE_DIR=%ROOT%dist\sheprd-portable"
set "DATA_DIR=%ROOT%dist\sheprd-portable-data"
set "SHEPRD=%ROOT%target\debug\sheprd.exe"

if not exist "%SHEPRD%" (
    echo Error: debug Sheprd executable not found: "%SHEPRD%"
    exit /b 1
)

for %%D in (state config data cache roaming local) do (
    if not exist "%DATA_DIR%\%%D" (
        mkdir "%DATA_DIR%\%%D"
        if errorlevel 1 goto :failed
    )
)

set "WIN_APPS="
if defined LOCALAPPDATA set "WIN_APPS=%LOCALAPPDATA%\Microsoft\WindowsApps;"
set "XDG_STATE_HOME=%DATA_DIR%\state"
set "XDG_CONFIG_HOME=%DATA_DIR%\config"
set "XDG_DATA_HOME=%DATA_DIR%\data"
set "XDG_CACHE_HOME=%DATA_DIR%\cache"
set "APPDATA=%DATA_DIR%\roaming"
set "LOCALAPPDATA=%DATA_DIR%\local"
set "PATH=%BUNDLE_DIR%;%WIN_APPS%D:\AI\herdr\dist\windows;%PATH%"

if exist "%BUNDLE_DIR%\herdr.exe" (
    "%BUNDLE_DIR%\herdr.exe" status server 2>nul | findstr /C:"status: running" >nul
    if errorlevel 1 (
        powershell -NoProfile -WindowStyle Hidden -Command "Start-Process -FilePath '%BUNDLE_DIR%\herdr.exe' -ArgumentList 'server' -WindowStyle Hidden" >nul 2>&1
        ping -n 2 127.0.0.1 >nul
    )
)

start "" "%SHEPRD%" %*
endlocal
exit /b 0

:failed
echo Error: could not create portable data directories under "%DATA_DIR%"
exit /b 1
