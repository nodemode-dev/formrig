@echo off
setlocal EnableExtensions
cd /d "%~dp0"
set "OPEN=0"
set "CFG="
:args
if "%~1"=="" goto :argsdone
if /i "%~1"=="--open" ( set "OPEN=1" & shift & goto :args )
if /i "%~1"=="--no-install" ( shift & goto :args )
if /i "%~1"=="--config" ( if "%~2"=="" ( call :usage & exit /b 2 ) & set "CFG=--config %~2" & shift & shift & goto :args )
if /i "%~1"=="--help" goto :usage
if /i "%~1"=="-h" goto :usage
call :usage
exit /b 2
:argsdone

echo.
echo [formrig] == checking the tools
where python >nul 2>nul || ( echo [formrig] Python 3.12 or newer is needed: https://www.python.org/downloads/ & exit /b 1 )
where node >nul 2>nul || ( echo [formrig] Node 22 or newer is needed: https://nodejs.org & exit /b 1 )
where cargo >nul 2>nul || ( echo [formrig] Rust is needed: https://rustup.rs & exit /b 1 )
for /f "tokens=1 delims=." %%V in ('node -p "process.versions.node"') do if %%V LSS 22 ( echo [formrig] Node 22 or newer is needed, this is Node %%V: https://nodejs.org & exit /b 1 )

echo.
echo [formrig] == installing the service and the window
call backend\oc_install.bat || goto :failed
pushd frontend
call npm install --no-audit --no-fund || ( popd & goto :failed )
popd

echo.
if not exist frontend\node_modules\.bin\tauri.cmd ( pushd frontend & call npm install --no-save --no-audit --no-fund @tauri-apps/cli@2.12.3 & popd )
echo [formrig] == installing the desktop packages
call setup\install_desktop.bat || goto :failed

echo.
echo [formrig] == building the Rust engine and its Python module
call setup\engine_build.bat || goto :failed

echo.
echo [formrig] == building the window
call setup\build_frontend.bat || goto :failed

echo.
echo [formrig] == freezing the service and engine into the app's sidecar
call setup\freeze_backend.bat || goto :failed

echo.
echo [formrig] == building the desktop app (the first build compiles several hundred Rust crates)
if not exist src-tauri\icons\icon.ico call frontend\node_modules\.bin\tauri.cmd icon assets\formrig_icon.png -o src-tauri\icons
call frontend\node_modules\.bin\tauri.cmd build %CFG% || goto :failed

echo.
echo [formrig] done. The installers are in src-tauri\target\release\bundle (msi and nsis)
if "%OPEN%"=="1" start "" "src-tauri\target\release\bundle"
exit /b 0

:failed
echo.
echo [formrig] the build stopped at the step above; fix what it says and run build_app.bat again
exit /b 1

:usage
echo build_app.bat           build the FormRig desktop app on Windows, start to finish
echo   --open                open the folder with the installers when the build is done
echo   --no-install          accepted for parity with build_app; Windows never installs
echo   --config FILE         a Tauri config merged over src-tauri\tauri.conf.json
exit /b 0
