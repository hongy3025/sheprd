@echo off
setlocal EnableExtensions

set "ROOT=%~dp0"
set "BUNDLE_DIR=%ROOT%dist\sheprd-portable"
set "DATA_DIR=%ROOT%dist\sheprd-portable-data"
set "SHEPRD=%BUNDLE_DIR%\sheprd-launcher.exe"

if "%~1"=="" goto :start
if /I "%~1"=="--help" if "%~2"=="" goto :help
if /I "%~1"=="-h" if "%~2"=="" goto :help
echo Error: launch-portable.cmd starts the isolated GUI and does not accept CLI commands.
echo Usage: launch-portable.cmd
exit /b 2

:help
echo Usage: launch-portable.cmd
echo Starts the portable Sheprd GUI with isolated application data and auto-starts bundled herdr.exe.
exit /b 0

:start
if not exist "%SHEPRD%" (
    echo Error: portable Sheprd executable not found: "%SHEPRD%"
    exit /b 1
)
if not exist "%BUNDLE_DIR%\herdr.exe" (
    echo Error: bundled Herdr executable not found: "%BUNDLE_DIR%\herdr.exe"
    exit /b 1
)

if not exist "%DATA_DIR%\state" (
    mkdir "%DATA_DIR%\state"
    if errorlevel 1 goto :failed
)
if not exist "%DATA_DIR%\config" (
    mkdir "%DATA_DIR%\config"
    if errorlevel 1 goto :failed
)
if not exist "%DATA_DIR%\data" (
    mkdir "%DATA_DIR%\data"
    if errorlevel 1 goto :failed
)
if not exist "%DATA_DIR%\cache" (
    mkdir "%DATA_DIR%\cache"
    if errorlevel 1 goto :failed
)
if not exist "%DATA_DIR%\roaming" (
    mkdir "%DATA_DIR%\roaming"
    if errorlevel 1 goto :failed
)
if not exist "%DATA_DIR%\local" (
    mkdir "%DATA_DIR%\local"
    if errorlevel 1 goto :failed
)

set "WIN_APPS="
if defined LOCALAPPDATA set "WIN_APPS=%LOCALAPPDATA%\Microsoft\WindowsApps;"
set "XDG_STATE_HOME=%DATA_DIR%\state"
set "XDG_CONFIG_HOME=%DATA_DIR%\config"
set "XDG_DATA_HOME=%DATA_DIR%\data"
set "XDG_CACHE_HOME=%DATA_DIR%\cache"
set "APPDATA=%DATA_DIR%\roaming"
set "LOCALAPPDATA=%DATA_DIR%\local"
set "PATH=%BUNDLE_DIR%;%WIN_APPS%%PATH%"

"%BUNDLE_DIR%\herdr.exe" status server 2>nul | findstr /C:"status: running" >nul
if errorlevel 1 (
    powershell -NoProfile -WindowStyle Hidden -Command "Start-Process -FilePath '%BUNDLE_DIR%\herdr.exe' -ArgumentList 'server' -WindowStyle Hidden" >nul 2>&1
    ping -n 2 127.0.0.1 >nul
)

"%SHEPRD%"
set "EXIT_CODE=%ERRORLEVEL%"
endlocal & exit /b %EXIT_CODE%

:failed
echo Error: could not create portable data directories under "%DATA_DIR%"
exit /b 1
