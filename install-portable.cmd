@echo off
setlocal EnableExtensions DisableDelayedExpansion

set "SOURCE_DIR=%~1"
set "TARGET_DIR=%~2"
set "PAUSE_AT_END=1"
if not "%~1"=="" set "PAUSE_AT_END=0"
if not "%~2"=="" set "PAUSE_AT_END=0"
if not "%~3"=="" (
    echo Usage: install-portable.cmd [source-dir [target-dir]]
    endlocal & exit /b 2
)
if not defined SOURCE_DIR set "SOURCE_DIR=D:\AI\herdr\sheprd\dist\sheprd-portable"
if not defined TARGET_DIR set "TARGET_DIR=D:\app\ai\sheprd-portable"
for %%I in ("%SOURCE_DIR%") do set "SOURCE_DIR=%%~fI"
for %%I in ("%TARGET_DIR%") do set "TARGET_DIR=%%~fI"

if not exist "%SOURCE_DIR%\." (
    echo Error: portable source directory not found: "%SOURCE_DIR%"
    if "%PAUSE_AT_END%"=="1" pause
    endlocal & exit /b 2
)
if not exist "%TARGET_DIR%\." mkdir "%TARGET_DIR%" >nul 2>&1
if not exist "%TARGET_DIR%\." (
    echo Error: could not create target directory: "%TARGET_DIR%"
    if "%PAUSE_AT_END%"=="1" pause
    endlocal & exit /b 2
)

set "FAIL_LIST=%TEMP%\sheprd-portable-copy-failures-%RANDOM%-%RANDOM%.tmp"
type nul >"%FAIL_LIST%"
echo Copying portable bundle:
echo   From: "%SOURCE_DIR%"
echo   To:   "%TARGET_DIR%"
for /r "%SOURCE_DIR%" %%F in (*) do call :copy_one "%%~fF"

for %%S in ("%FAIL_LIST%") do set "FAIL_SIZE=%%~zS"
if "%FAIL_SIZE%"=="0" goto :success

echo.
echo Copy completed with failures. Failed files (relative to source):
type "%FAIL_LIST%"
del "%FAIL_LIST%" >nul 2>&1
if "%PAUSE_AT_END%"=="1" pause
endlocal & exit /b 1

:success
echo.
echo Copy completed successfully; no failed files.
del "%FAIL_LIST%" >nul 2>&1
if "%PAUSE_AT_END%"=="1" pause
endlocal & exit /b 0

:copy_one
set "SOURCE_FILE=%~1"
setlocal EnableDelayedExpansion
set "RELATIVE=!SOURCE_FILE:%SOURCE_DIR%\=!"
set "DEST_FILE=%TARGET_DIR%\!RELATIVE!"
for %%D in ("!DEST_FILE!") do if not exist "%%~dpD" mkdir "%%~dpD" >nul 2>&1
copy /y "!SOURCE_FILE!" "!DEST_FILE!" >nul 2>&1
if errorlevel 1 >>"%FAIL_LIST%" echo !RELATIVE!
endlocal
exit /b 0
