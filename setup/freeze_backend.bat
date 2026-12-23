@echo off
setlocal
cd /d "%~dp0.."
set "ROOT=%CD%"
if not exist backend\venv\Scripts\activate.bat ( echo [formrig] backend venv missing, run formrig.bat install & exit /b 1 )
call backend\venv\Scripts\activate.bat
python -c "import PyInstaller" >nul 2>nul || ( echo [formrig] PyInstaller missing, run formrig.bat install-desktop & exit /b 1 )
for /f "tokens=2" %%T in ('rustc -vV ^| findstr /b "host:"') do set "TRIPLE=%%T"
if defined FRG_TARGET set "TRIPLE=%FRG_TARGET%"
if not defined TRIPLE ( echo [formrig] rustc not found, install Rust or set FRG_TARGET & exit /b 1 )
if not exist frontend\dist\index.html call setup\build_frontend.bat || exit /b 1
pushd backend
python -c "import frg_engine, app; assert frg_engine.version() == app.__version__" >nul 2>nul || ( popd & call setup\engine_build.bat || exit /b 1 & pushd backend )
if exist build\pyinstaller rmdir /s /q build\pyinstaller
if exist dist-engine rmdir /s /q dist-engine
pyinstaller --noconfirm --clean --onedir --contents-directory formrig-engine-files --console --name formrig-engine --distpath dist-engine --workpath build\pyinstaller --specpath build\pyinstaller --add-data "%ROOT%\frontend\dist;frontend_dist" --add-data "%ROOT%\assets\clips;clips" --add-data "%ROOT%\backend\app\usd;app\usd" --add-data "%ROOT%\backend\adapters;adapters" --add-data "%ROOT%\THIRD-PARTY-NOTICES.txt;." --collect-submodules app --collect-submodules uvicorn --collect-all frg_engine --collect-submodules keyring --copy-metadata keyring --hidden-import keyring.backends.Windows --hidden-import keyring.backends.chainer --hidden-import win32ctypes.core --hidden-import win32ctypes.pywin32 "%ROOT%\backend\formrig_engine.py" || ( popd & exit /b 1 )
popd
backend\dist-engine\formrig-engine\formrig-engine.exe --selfcheck || exit /b 1
if not exist src-tauri\binaries mkdir src-tauri\binaries
copy /y backend\dist-engine\formrig-engine\formrig-engine.exe "src-tauri\binaries\formrig-engine-%TRIPLE%.exe" >nul || exit /b 1
if exist src-tauri\binaries\formrig-engine-files rmdir /s /q src-tauri\binaries\formrig-engine-files
xcopy /e /i /q /y backend\dist-engine\formrig-engine\formrig-engine-files src-tauri\binaries\formrig-engine-files >nul || exit /b 1
echo [formrig] sidecar ready: src-tauri\binaries\formrig-engine-%TRIPLE%.exe, its files in src-tauri\binaries\formrig-engine-files
